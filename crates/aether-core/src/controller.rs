use crate::models::GlobalSettings;
use anyhow::{bail, Result};
use serde_json::{json, Value};
use std::time::Duration;

fn base_url(settings: &GlobalSettings) -> String {
    let raw = settings.external_controller.trim();
    if raw.starts_with("http://") || raw.starts_with("https://") {
        raw.trim_end_matches('/').to_string()
    } else {
        format!("http://{}", raw.trim_end_matches('/'))
    }
}

fn client_with_timeout(secs: u64) -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .timeout(Duration::from_secs(secs))
        .no_proxy()
        .build()?)
}

fn apply_auth(req: reqwest::RequestBuilder, secret: &str) -> reqwest::RequestBuilder {
    if secret.trim().is_empty() {
        req
    } else {
        req.bearer_auth(secret.trim())
    }
}

pub async fn get_version(settings: &GlobalSettings) -> Result<String> {
    let client = client_with_timeout(3)?;
    let url = format!("{}/version", base_url(settings));
    let resp = apply_auth(client.get(&url), &settings.secret).send().await?;
    if !resp.status().is_success() {
        bail!("Mihomo controller error: HTTP {}", resp.status().as_u16());
    }
    let v: Value = resp.json().await?;
    Ok(v.get("version").and_then(|x| x.as_str()).unwrap_or("mihomo").to_string())
}

pub async fn reload_config(settings: &GlobalSettings, config_path: &str) -> Result<()> {
    let client = client_with_timeout(5)?;
    let url = format!("{}/configs?force=true", base_url(settings));
    let resp = apply_auth(client.put(&url), &settings.secret)
        .json(&json!({ "path": config_path }))
        .send()
        .await?;
    if !resp.status().is_success() {
        bail!("Mihomo reload failed: HTTP {}", resp.status().as_u16());
    }
    Ok(())
}

pub async fn patch_mode(settings: &GlobalSettings, mode: &str) -> Result<()> {
    let client = client_with_timeout(3)?;
    let url = format!("{}/configs", base_url(settings));
    let resp = apply_auth(client.patch(&url), &settings.secret)
        .json(&json!({ "mode": mode }))
        .send()
        .await?;
    if !resp.status().is_success() {
        bail!("Mihomo mode switch failed: HTTP {}", resp.status().as_u16());
    }
    Ok(())
}

pub async fn select_proxy(settings: &GlobalSettings, group: &str, node: &str) -> Result<()> {
    let client = client_with_timeout(3)?;
    let url = format!("{}/proxies/{}", base_url(settings), encode_segment(group));
    let resp = apply_auth(client.put(&url), &settings.secret)
        .json(&json!({ "name": node }))
        .send()
        .await?;
    if !resp.status().is_success() {
        bail!("Mihomo proxy select failed: HTTP {}", resp.status().as_u16());
    }
    Ok(())
}

pub async fn test_proxy_delay(settings: &GlobalSettings, node: &str, timeout_ms: u32) -> Result<u32> {
    let client = client_with_timeout((timeout_ms as u64 / 1000).max(4) + 2)?;
    let test_url = "http://www.gstatic.com/generate_204";
    let url = format!(
        "{}/proxies/{}/delay?timeout={}&url={}",
        base_url(settings),
        encode_segment(node),
        timeout_ms,
        encode_segment(test_url)
    );
    let resp = apply_auth(client.get(&url), &settings.secret).send().await?;
    if !resp.status().is_success() {
        bail!("延迟测试超时或节点不可达 (HTTP {})", resp.status().as_u16());
    }
    let v: Value = resp.json().await?;
    let delay = v.get("delay").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
    Ok(delay)
}

fn encode_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}
