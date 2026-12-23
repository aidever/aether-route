use aether_core::agent::run_local_turn;
use aether_core::composer::compose_published_sub_yaml;
use aether_core::controller;
use aether_core::kernel::KernelManager;
use aether_core::mcp::{handle_mcp_request, McpRequest};
use aether_core::models::AppState;
use aether_core::platform::{apply_system_proxy, current_capabilities};
use aether_core::redaction;
use aether_core::storage::{constant_time_eq_secret, StateStore};
use aether_core::subscription::{apply_parsed_subscription, fetch_and_parse_subscription};
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rust_embed::Embed;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Embed)]
#[folder = "../../dist"]
struct WebAssets;

struct Shared {
    data_dir: PathBuf,
    store: StateStore,
    state: RwLock<AppState>,
    kernel: KernelManager,
    api_token: String,
}

fn check_bearer(headers: &HeaderMap, expected: &str) -> bool {
    let Some(val) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let Some(tok) = val.strip_prefix("Bearer ") else {
        return false;
    };
    constant_time_eq_secret(tok.trim(), expected)
}

async fn health(State(sh): State<Arc<Shared>>) -> impl IntoResponse {
    let ks = sh.kernel.status();
    Json(json!({
        "ok": true,
        "version": env!("CARGO_PKG_VERSION"),
        "capabilities": current_capabilities(),
        "kernel": ks
    }))
}

async fn get_capabilities() -> impl IntoResponse {
    Json(current_capabilities())
}

async fn get_state(State(sh): State<Arc<Shared>>, headers: HeaderMap) -> Response {
    if !check_bearer(&headers, &sh.api_token) {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "unauthorized" }))).into_response();
    }
    let ks = sh.kernel.status();
    let mut g = sh.state.write().await;
    g.running = ks.running;
    Json(g.clone()).into_response()
}

async fn put_state(
    State(sh): State<Arc<Shared>>,
    headers: HeaderMap,
    Json(next): Json<AppState>,
) -> Response {
    if !check_bearer(&headers, &sh.api_token) {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "unauthorized" }))).into_response();
    }
    let was_running = sh.kernel.status().running;
    let mut g = sh.state.write().await;
    *g = next;
    g.running = was_running;
    let _ = sh.store.save(&g);
    if was_running {
        if let Ok(cfg_path) = KernelManager::write_runtime_config(&sh.data_dir, &g) {
            let _ = controller::reload_config(&g.settings, &cfg_path.display().to_string()).await;
        }
    }
    Json(json!({ "ok": true, "rev": g.rev })).into_response()
}

async fn get_kernel_status(State(sh): State<Arc<Shared>>, headers: HeaderMap) -> Response {
    if !check_bearer(&headers, &sh.api_token) {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "unauthorized" }))).into_response();
    }
    let mut ks = sh.kernel.status();
    if ks.running {
        let settings = sh.state.read().await.settings.clone();
        if let Ok(v) = controller::get_version(&settings).await {
            ks.version = Some(v);
        }
    }
    Json(ks).into_response()
}

async fn post_kernel_start(State(sh): State<Arc<Shared>>, headers: HeaderMap) -> Response {
    if !check_bearer(&headers, &sh.api_token) {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "unauthorized" }))).into_response();
    }
    let mut g = sh.state.write().await;
    match sh.kernel.start(&sh.data_dir, &mut g) {
        Ok(mut ks) => {
            let settings = g.settings.clone();
            let _ = sh.store.save(&g);
            let snapshot = g.clone();
            drop(g);
            if let Ok(v) = controller::get_version(&settings).await {
                ks.version = Some(v);
            }
            Json(json!({ "ok": true, "kernel": ks, "state": snapshot })).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

async fn post_kernel_stop(State(sh): State<Arc<Shared>>, headers: HeaderMap) -> Response {
    if !check_bearer(&headers, &sh.api_token) {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "unauthorized" }))).into_response();
    }
    let mut g = sh.state.write().await;
    match sh.kernel.stop(&mut g) {
        Ok(ks) => {
            let _ = sh.store.save(&g);
            Json(json!({ "ok": true, "kernel": ks, "state": g.clone() })).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

#[derive(Deserialize)]
struct ModeReq {
    mode: String,
}

async fn post_mode(
    State(sh): State<Arc<Shared>>,
    headers: HeaderMap,
    Json(req): Json<ModeReq>,
) -> Response {
    if !check_bearer(&headers, &sh.api_token) {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "unauthorized" }))).into_response();
    }
    let mode = match req.mode.as_str() {
        "rule" | "global" | "direct" => req.mode,
        _ => return (StatusCode::BAD_REQUEST, Json(json!({ "error": "invalid mode" }))).into_response(),
    };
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
    let g = sh.state.read().await;
    Json(json!({ "ok": true, "state": g.clone() })).into_response()
}

#[derive(Deserialize)]
struct ImportSubReq {
    url: String,
    name: Option<String>,
}

async fn post_import_subscription(
    State(sh): State<Arc<Shared>>,
    headers: HeaderMap,
    Json(req): Json<ImportSubReq>,
) -> Response {
    if !check_bearer(&headers, &sh.api_token) {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "unauthorized" }))).into_response();
    }
    match fetch_and_parse_subscription(&req.url, req.name.as_deref()).await {
        Ok(parsed) => {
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
            Json(json!({ "ok": true, "source": redaction::redact_source(&src), "nodes": src.nodes, "state": snapshot })).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

#[derive(Deserialize)]
struct SelectProxyReq {
    group: String,
    node: String,
}

async fn post_select_proxy(
    State(sh): State<Arc<Shared>>,
    headers: HeaderMap,
    Json(req): Json<SelectProxyReq>,
) -> Response {
    if !check_bearer(&headers, &sh.api_token) {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "unauthorized" }))).into_response();
    }
    let (settings, running) = {
        let mut g = sh.state.write().await;
        if let Some(grp) = g.proxy_groups.iter_mut().find(|x| x.name == req.group) {
            grp.selected = req.node.clone();
            g.rev += 1;
        }
        let _ = sh.store.save(&g);
        (g.settings.clone(), sh.kernel.status().running)
    };
    if running {
        if let Err(e) = controller::select_proxy(&settings, &req.group, &req.node).await {
            return (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))).into_response();
        }
    }
    let g = sh.state.read().await;
    Json(json!({ "ok": true, "state": g.clone() })).into_response()
}

#[derive(Deserialize)]
struct DelayReq {
    node: String,
    timeout_ms: Option<u32>,
}

async fn post_proxy_delay(
    State(sh): State<Arc<Shared>>,
    headers: HeaderMap,
    Json(req): Json<DelayReq>,
) -> Response {
    if !check_bearer(&headers, &sh.api_token) {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "unauthorized" }))).into_response();
    }
    if !sh.kernel.status().running {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "请先启动 Mihomo 内核再测速" }))).into_response();
    }
    let settings = sh.state.read().await.settings.clone();
    match controller::test_proxy_delay(&settings, &req.node, req.timeout_ms.unwrap_or(5000)).await {
        Ok(ms) => {
            let mut g = sh.state.write().await;
            for grp in &mut g.proxy_groups {
                for n in &mut grp.nodes {
                    if n.name == req.node {
                        n.ms = ms;
                    }
                }
            }
            let _ = sh.store.save(&g);
            Json(json!({ "ok": true, "node": req.node, "ms": ms, "state": g.clone() })).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

#[derive(Deserialize)]
struct SysProxyReq {
    enable: bool,
    host: String,
    port: u16,
}

async fn post_sys_proxy(
    State(sh): State<Arc<Shared>>,
    headers: HeaderMap,
    Json(req): Json<SysProxyReq>,
) -> Response {
    if !check_bearer(&headers, &sh.api_token) {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "unauthorized" }))).into_response();
    }
    match apply_system_proxy(req.enable, &req.host, req.port) {
        Ok(msg) => {
            let mut g = sh.state.write().await;
            g.settings.sys_proxy = req.enable;
            let _ = sh.store.save(&g);
            Json(json!({ "ok": true, "message": msg, "state": g.clone() })).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e.to_string() }))).into_response(),
    }
}

#[derive(Deserialize)]
struct ChatReq {
    prompt: String,
}

async fn post_agent_chat(
    State(sh): State<Arc<Shared>>,
    headers: HeaderMap,
    Json(req): Json<ChatReq>,
) -> Response {
    if !check_bearer(&headers, &sh.api_token) {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "unauthorized" }))).into_response();
    }
    let mut g = sh.state.write().await;
    let turn = run_local_turn(&mut g, &req.prompt);
    let _ = sh.store.save(&g);
    Json(json!({ "turn": turn, "state": g.clone() })).into_response()
}

async fn get_redaction_policy() -> impl IntoResponse {
    Json(redaction::policy_summary())
}

async fn post_mcp(
    State(sh): State<Arc<Shared>>,
    headers: HeaderMap,
    Json(req): Json<McpRequest>,
) -> Response {
    let expected = {
        let g = sh.state.read().await;
        g.settings.mcp_token.clone()
    };
    if !check_bearer(&headers, &expected) && !check_bearer(&headers, &sh.api_token) {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "unauthorized" }))).into_response();
    }
    let mut g = sh.state.write().await;
    match handle_mcp_request(&mut g, req) {
        Some(resp) => {
            let _ = sh.store.save(&g);
            Json(resp).into_response()
        }
        None => StatusCode::ACCEPTED.into_response(),
    }
}

async fn get_subscription(
    State(sh): State<Arc<Shared>>,
    Path(slug): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    if !current_capabilities().supports_outbound_subscription {
        return (StatusCode::FORBIDDEN, "Outbound subscription is disabled on mobile").into_response();
    }
    let g = sh.state.read().await;
    let provided = q.get("token").map(|s| s.as_str()).unwrap_or("");
    if !constant_time_eq_secret(provided, &g.settings.subscription_token) {
        return (StatusCode::UNAUTHORIZED, "Invalid subscription token").into_response();
    }
    let Some(prof) = g.profiles.iter().find(|p| p.slug == slug) else {
        return (StatusCode::NOT_FOUND, "Profile not found").into_response();
    };
    match compose_published_sub_yaml(prof) {
        Ok(yaml) => ([(header::CONTENT_TYPE, "text/yaml; charset=utf-8")], yaml).into_response(),
        Err(e) => (StatusCode::FORBIDDEN, e.to_string()).into_response(),
    }
}

async fn static_handler(Path(path): Path<String>) -> Response {
    let target = if path.is_empty() { "index.html" } else { path.trim_start_matches('/') };
    match WebAssets::get(target).or_else(|| WebAssets::get("index.html")) {
        Some(file) => {
            let mime = mime_guess::from_path(target).first_or_octet_stream();
            ([(header::CONTENT_TYPE, mime.as_ref().to_string())], file.data).into_response()
        }
        None => (StatusCode::NOT_FOUND, "Not Found").into_response(),
    }
}

async fn index_handler() -> Response {
    static_handler(Path("index.html".into())).await
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let data_dir = PathBuf::from(std::env::var("AETHER_DATA_DIR").unwrap_or_else(|_| "./data".into()));
    let bind = std::env::var("AETHER_BIND").unwrap_or_else(|_| "127.0.0.1:17890".into());

    let store = StateStore::new(&data_dir)?;
    let api_token = store.load_or_init_token()?;
    let mut initial = store.load_or_default();
    initial.running = false;

    let shared = Arc::new(Shared {
        data_dir,
        store,
        state: RwLock::new(initial),
        kernel: KernelManager::new(),
        api_token,
    });

    let app = Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/capabilities", get(get_capabilities))
        .route("/api/v1/state", get(get_state).put(put_state))
        .route("/api/v1/kernel/status", get(get_kernel_status))
        .route("/api/v1/kernel/start", post(post_kernel_start))
        .route("/api/v1/kernel/stop", post(post_kernel_stop))
        .route("/api/v1/mode", post(post_mode))
        .route("/api/v1/subscriptions/import", post(post_import_subscription))
        .route("/api/v1/proxies/select", post(post_select_proxy))
        .route("/api/v1/proxies/delay", post(post_proxy_delay))
        .route("/api/v1/system-proxy", post(post_sys_proxy))
        .route("/api/v1/agent/chat", post(post_agent_chat))
        .route("/api/v1/redaction-policy", get(get_redaction_policy))
        .route("/mcp", post(post_mcp))
        .route("/sub/{slug}", get(get_subscription))
        .route("/", get(index_handler))
        .route("/{*path}", get(static_handler))
        .with_state(shared);

    tracing::info!("AetherRoute daemon listening on {}", bind);
    let listener = tokio::net::TcpListener::bind(&bind).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
