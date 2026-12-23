use aether_core::agent::run_local_turn;
use aether_core::composer::compose_published_sub_yaml;
use aether_core::mcp::{handle_mcp_request, McpRequest};
use aether_core::models::AppState;
use aether_core::platform::{apply_system_proxy, current_capabilities};
use aether_core::redaction;
use aether_core::storage::{constant_time_eq_secret, StateStore};
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rust_embed::Embed;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Embed)]
#[folder = "../../dist"]
struct WebAssets;

struct Shared {
    store: StateStore,
    state: RwLock<AppState>,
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

async fn health() -> impl IntoResponse {
    Json(json!({
        "ok": true,
        "version": env!("CARGO_PKG_VERSION"),
        "capabilities": current_capabilities()
    }))
}

async fn get_capabilities() -> impl IntoResponse {
    Json(current_capabilities())
}

async fn get_state(State(sh): State<Arc<Shared>>, headers: HeaderMap) -> Response {
    if !check_bearer(&headers, &sh.api_token) {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "unauthorized" }))).into_response();
    }
    let g = sh.state.read().await;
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
    let mut g = sh.state.write().await;
    *g = next;
    let _ = sh.store.save(&g);
    Json(json!({ "ok": true, "rev": g.rev })).into_response()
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
            Json(json!({ "ok": true, "message": msg })).into_response()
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
    let data_dir = std::env::var("AETHER_DATA_DIR").unwrap_or_else(|_| "./data".into());
    let bind = std::env::var("AETHER_BIND").unwrap_or_else(|_| "127.0.0.1:17890".into());

    let store = StateStore::new(&data_dir)?;
    let api_token = store.load_or_init_token()?;
    let initial = store.load_or_default();

    let shared = Arc::new(Shared {
        store,
        state: RwLock::new(initial),
        api_token,
    });

    let app = Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/capabilities", get(get_capabilities))
        .route("/api/v1/state", get(get_state).put(put_state))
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
