use aether_core::agent::{run_local_turn, AgentTurnResult};
use aether_core::controller;
use aether_core::kernel::{KernelManager, KernelStatus};
use aether_core::models::AppState;
use aether_core::platform::{apply_system_proxy, current_capabilities, PlatformCapabilities};
use aether_core::redaction;
use aether_core::storage::StateStore;
use aether_core::subscription::{apply_parsed_subscription, fetch_and_parse_subscription};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Manager, RunEvent, State};
use tokio::sync::RwLock;

struct TauriShared {
    data_dir: PathBuf,
    store: StateStore,
    state: RwLock<AppState>,
    kernel: KernelManager,
}

#[tauri::command]
fn get_platform_capabilities() -> PlatformCapabilities {
    current_capabilities()
}

#[tauri::command]
async fn get_app_state(sh: State<'_, Arc<TauriShared>>) -> Result<AppState, String> {
    let ks = sh.kernel.status();
    let mut g = sh.state.write().await;
    g.running = ks.running;
    Ok(g.clone())
}

#[tauri::command]
async fn save_app_state(sh: State<'_, Arc<TauriShared>>, new_state: AppState) -> Result<(), String> {
    let was_running = sh.kernel.status().running;
    let mut g = sh.state.write().await;
    *g = new_state;
    g.running = was_running;
    sh.store.save(&g).map_err(|e| e.to_string())?;
    if was_running {
        if let Ok(cfg_path) = KernelManager::write_runtime_config(&sh.data_dir, &g) {
            let _ = controller::reload_config(&g.settings, &cfg_path.display().to_string()).await;
        }
    }
    Ok(())
}

#[tauri::command]
async fn get_kernel_status(sh: State<'_, Arc<TauriShared>>) -> Result<KernelStatus, String> {
    let mut ks = sh.kernel.status();
    if ks.running {
        let settings = sh.state.read().await.settings.clone();
        if let Ok(v) = controller::get_version(&settings).await {
            ks.version = Some(v);
        }
    }
    Ok(ks)
}

#[tauri::command]
async fn start_kernel(sh: State<'_, Arc<TauriShared>>) -> Result<(KernelStatus, AppState), String> {
    let mut g = sh.state.write().await;
    let mut ks = sh.kernel.start(&sh.data_dir, &mut g).map_err(|e| e.to_string())?;
    let settings = g.settings.clone();
    let _ = sh.store.save(&g);
    let snapshot = g.clone();
    drop(g);
    if let Ok(v) = controller::get_version(&settings).await {
        ks.version = Some(v);
    }
    Ok((ks, snapshot))
}

#[tauri::command]
async fn stop_kernel(sh: State<'_, Arc<TauriShared>>) -> Result<(KernelStatus, AppState), String> {
    let mut g = sh.state.write().await;
    let ks = sh.kernel.stop(&mut g).map_err(|e| e.to_string())?;
    let _ = sh.store.save(&g);
    Ok((ks, g.clone()))
}

#[tauri::command]
async fn set_mode(sh: State<'_, Arc<TauriShared>>, mode: String) -> Result<AppState, String> {
    if !matches!(mode.as_str(), "rule" | "global" | "direct") {
        return Err("无效的分流模式".into());
    }
    let (settings, running) = {
        let mut g = sh.state.write().await;
        g.mode = mode.clone();
        g.rev += 1;
        let _ = sh.store.save(&g);
        (g.settings.clone(), sh.kernel.status().running)
    };
    if running {
        let _ = controller::patch_mode(&settings, &mode).await;
    }
    Ok(sh.state.read().await.clone())
}

#[tauri::command]
async fn import_subscription(
    sh: State<'_, Arc<TauriShared>>,
    url: String,
    name: Option<String>,
) -> Result<Value, String> {
    let parsed = fetch_and_parse_subscription(&url, name.as_deref())
        .await
        .map_err(|e| e.to_string())?;
    let mut g = sh.state.write().await;
    let src = apply_parsed_subscription(&mut g, parsed);
    let _ = sh.store.save(&g);
    let running = sh.kernel.status().running;
    let settings = g.settings.clone();
    let cfg_path = if running {
        KernelManager::write_runtime_config(&sh.data_dir, &g).ok()
    } else {
        None
    };
    let snapshot = g.clone();
    drop(g);
    if let Some(p) = cfg_path {
        let _ = controller::reload_config(&settings, &p.display().to_string()).await;
    }
    Ok(json!({ "nodes": src.nodes, "state": snapshot }))
}

#[tauri::command]
async fn select_proxy(
    sh: State<'_, Arc<TauriShared>>,
    group: String,
    node: String,
) -> Result<AppState, String> {
    let (settings, running) = {
        let mut g = sh.state.write().await;
        if let Some(grp) = g.proxy_groups.iter_mut().find(|x| x.name == group) {
            grp.selected = node.clone();
            g.rev += 1;
        }
        let _ = sh.store.save(&g);
        (g.settings.clone(), sh.kernel.status().running)
    };
    if running {
        controller::select_proxy(&settings, &group, &node)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(sh.state.read().await.clone())
}

#[tauri::command]
async fn test_proxy_delay(
    sh: State<'_, Arc<TauriShared>>,
    node: String,
) -> Result<Value, String> {
    if !sh.kernel.status().running {
        return Err("请先启动 Mihomo 内核再测速".into());
    }
    let settings = sh.state.read().await.settings.clone();
    let ms = controller::test_proxy_delay(&settings, &node, 5000)
        .await
        .map_err(|e| e.to_string())?;
    let mut g = sh.state.write().await;
    for grp in &mut g.proxy_groups {
        for n in &mut grp.nodes {
            if n.name == node {
                n.ms = ms;
            }
        }
    }
    let _ = sh.store.save(&g);
    Ok(json!({ "ms": ms, "state": g.clone() }))
}

#[tauri::command]
async fn toggle_system_proxy(
    sh: State<'_, Arc<TauriShared>>,
    enable: bool,
    host: String,
    port: u16,
) -> Result<AppState, String> {
    let _ = apply_system_proxy(enable, &host, port).map_err(|e| e.to_string())?;
    let mut g = sh.state.write().await;
    g.settings.sys_proxy = enable;
    let _ = sh.store.save(&g);
    Ok(g.clone())
}

#[tauri::command]
async fn agent_chat(
    sh: State<'_, Arc<TauriShared>>,
    prompt: String,
) -> Result<(AgentTurnResult, AppState), String> {
    let mut g = sh.state.write().await;
    let turn = run_local_turn(&mut g, &prompt);
    let _ = sh.store.save(&g);
    Ok((turn, g.clone()))
}

#[tauri::command]
fn get_redaction_policy() -> Value {
    redaction::policy_summary()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("aether-route"));
            let store = StateStore::new(&dir)?;
            let mut initial = store.load_or_default();
            initial.running = false;
            app.manage(Arc::new(TauriShared {
                data_dir: dir,
                store,
                state: RwLock::new(initial),
                kernel: KernelManager::new(),
            }));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_platform_capabilities,
            get_app_state,
            save_app_state,
            get_kernel_status,
            start_kernel,
            stop_kernel,
            set_mode,
            import_subscription,
            select_proxy,
            test_proxy_delay,
            toggle_system_proxy,
            agent_chat,
            get_redaction_policy
        ])
        .build(tauri::generate_context!())
        .expect("error while building AetherRoute");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            if let Some(sh) = handle.try_state::<Arc<TauriShared>>() {
                let (sys_proxy, host, port) = sh
                    .state
                    .try_read()
                    .map(|g| (g.settings.sys_proxy, g.settings.bind_address.clone(), g.settings.mixed_port))
                    .unwrap_or((false, "127.0.0.1".into(), 7890));
                sh.kernel.shutdown_silently(sys_proxy, &host, port);
            }
        }
    });
}
