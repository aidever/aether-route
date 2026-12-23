use aether_core::agent::{run_local_turn, AgentTurnResult};
use aether_core::models::AppState;
use aether_core::platform::{apply_system_proxy, current_capabilities, PlatformCapabilities};
use aether_core::redaction;
use aether_core::storage::StateStore;
use serde_json::Value;
use std::sync::Arc;
use tauri::{Manager, State};
use tokio::sync::RwLock;

struct TauriShared {
    store: StateStore,
    state: RwLock<AppState>,
}

#[tauri::command]
fn get_platform_capabilities() -> PlatformCapabilities {
    current_capabilities()
}

#[tauri::command]
async fn get_app_state(sh: State<'_, Arc<TauriShared>>) -> Result<AppState, String> {
    Ok(sh.state.read().await.clone())
}

#[tauri::command]
async fn save_app_state(sh: State<'_, Arc<TauriShared>>, new_state: AppState) -> Result<(), String> {
    let mut g = sh.state.write().await;
    *g = new_state;
    sh.store.save(&g).map_err(|e| e.to_string())
}

#[tauri::command]
async fn toggle_system_proxy(
    sh: State<'_, Arc<TauriShared>>,
    enable: bool,
    host: String,
    port: u16,
) -> Result<String, String> {
    let msg = apply_system_proxy(enable, &host, port).map_err(|e| e.to_string())?;
    let mut g = sh.state.write().await;
    g.settings.sys_proxy = enable;
    let _ = sh.store.save(&g);
    Ok(msg)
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
    tauri::Builder::default()
        .setup(|app| {
            let dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("aether-route"));
            let store = StateStore::new(&dir)?;
            let initial = store.load_or_default();
            app.manage(Arc::new(TauriShared {
                store,
                state: RwLock::new(initial),
            }));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_platform_capabilities,
            get_app_state,
            save_app_state,
            toggle_system_proxy,
            agent_chat,
            get_redaction_policy
        ])
        .run(tauri::generate_context!())
        .expect("error while running AetherRoute");
}
