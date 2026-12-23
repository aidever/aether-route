use crate::models::{AppState, ListenerConfig, Profile};
use crate::platform::current_capabilities;
use anyhow::{bail, Result};

fn parse_port(raw: &str) -> Option<u16> {
    let trimmed = raw.trim().trim_start_matches("http://").trim_start_matches("https://");
    trimmed.split('/').next().unwrap_or(trimmed).rsplit_once(':').and_then(|(_, p)| p.parse::<u16>().ok())
}

pub fn check_port_conflict(state: &AppState, port: u16, ignore_id: Option<&str>, daemon_port: u16) -> Option<String> {
    if port == 0 {
        return Some("端口必须介于 1 到 65535 之间".into());
    }
    let s = &state.settings;
    let mut reserved = vec![
        (s.mixed_port, "Mixed 默认端口"),
        (daemon_port, "Daemon 控制端口"),
    ];
    if let Some(ctrl) = parse_port(&s.external_controller) {
        reserved.push((ctrl, "外部控制器端口"));
    }
    if let Some(dns) = parse_port(&s.dns_listen) {
        reserved.push((dns, "DNS 监听端口"));
    }
    for (p, label) in reserved {
        if p == port {
            return Some(format!("端口 {} 与「{}」冲突", port, label));
        }
    }
    for ln in &state.listeners {
        if ln.port == port && Some(ln.id.as_str()) != ignore_id {
            return Some(format!("端口 {} 已被「{}」占用", port, ln.name));
        }
    }
    None
}

pub fn validate_listener(state: &AppState, ln: &ListenerConfig, daemon_port: u16) -> Result<(), String> {
    let name = ln.name.trim();
    if name.is_empty() || name.len() > 64 || name.chars().any(|c| c.is_control()) {
        return Err("入口名称无效（需 1–64 个可见字符）".into());
    }
    if state.listeners.iter().any(|x| x.id != ln.id && x.name.eq_ignore_ascii_case(name)) {
        return Err(format!("入口名称「{}」已存在", name));
    }
    let ip = ln
        .listen
        .trim()
        .parse::<std::net::IpAddr>()
        .map_err(|_| format!("监听地址「{}」不是有效的 IP", ln.listen))?;
    if ip.is_unspecified() && !state.settings.allow_lan && ln.auth.trim().is_empty() {
        return Err("绑定 0.0.0.0 / :: 时必须开启局域网共享或设置认证凭据".into());
    }
    if let Some(err) = check_port_conflict(state, ln.port, Some(&ln.id), daemon_port) {
        return Err(err);
    }
    Ok(())
}

pub fn compose_published_sub_yaml(profile: &Profile) -> Result<String> {
    if !current_capabilities().supports_outbound_subscription {
        bail!("Mobile platforms do not support outbound subscription publishing");
    }
    if !profile.publish_enabled {
        bail!("Profile '{}' has not enabled subscription publishing", profile.slug);
    }
    let mut doc = serde_yaml::Mapping::new();
    doc.insert("mode".into(), "rule".into());
    if let Ok(serde_yaml::Value::Mapping(m)) = serde_yaml::from_str::<serde_yaml::Value>(&profile.merge_yaml) {
        let blocked = ["external-controller", "secret", "authentication", "listeners", "bind-address", "tun", "hosts"];
        for (k, v) in m {
            if let Some(ks) = k.as_str() {
                if blocked.contains(&ks) {
                    continue;
                }
            }
            doc.insert(k, v);
        }
    }
    Ok(serde_yaml::to_string(&serde_yaml::Value::Mapping(doc))?)
}
