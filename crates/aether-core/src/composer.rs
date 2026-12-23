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

/// Composes a complete, valid Mihomo (Clash.Meta) runtime YAML configuration.
pub fn compose_runtime_yaml(state: &AppState) -> Result<String> {
    let mut doc = serde_yaml::Mapping::new();
    let s = &state.settings;

    doc.insert("mixed-port".into(), serde_yaml::Value::Number(s.mixed_port.into()));
    doc.insert("allow-lan".into(), serde_yaml::Value::Bool(s.allow_lan));
    doc.insert("bind-address".into(), serde_yaml::Value::String(s.bind_address.clone()));
    doc.insert("mode".into(), serde_yaml::Value::String(state.mode.clone()));
    doc.insert("log-level".into(), serde_yaml::Value::String(s.log_level.clone()));
    doc.insert("ipv6".into(), serde_yaml::Value::Bool(s.ipv6));
    doc.insert("geodata-mode".into(), serde_yaml::Value::Bool(false));
    doc.insert("external-controller".into(), serde_yaml::Value::String(s.external_controller.clone()));
    if !s.secret.trim().is_empty() {
        doc.insert("secret".into(), serde_yaml::Value::String(s.secret.clone()));
    }

    // DNS block (always valid without requiring external geoip files)
    let mut dns = serde_yaml::Mapping::new();
    dns.insert("enable".into(), serde_yaml::Value::Bool(true));
    dns.insert("listen".into(), serde_yaml::Value::String(s.dns_listen.clone()));
    dns.insert("enhanced-mode".into(), serde_yaml::Value::String(s.dns_enhanced_mode.clone()));
    dns.insert(
        "nameserver".into(),
        serde_yaml::Value::Sequence(vec![
            serde_yaml::Value::String("223.5.5.5".into()),
            serde_yaml::Value::String("1.1.1.1".into()),
        ]),
    );
    doc.insert("dns".into(), serde_yaml::Value::Mapping(dns));

    // TUN block (desktop TUN or Android VPN)
    if s.tun {
        let mut tun = serde_yaml::Mapping::new();
        tun.insert("enable".into(), serde_yaml::Value::Bool(true));
        tun.insert("stack".into(), serde_yaml::Value::String("system".into()));
        tun.insert("auto-route".into(), serde_yaml::Value::Bool(true));
        tun.insert("auto-detect-interface".into(), serde_yaml::Value::Bool(true));
        doc.insert("tun".into(), serde_yaml::Value::Mapping(tun));
    }

    // Local listeners (dedicated per-app/per-region inbound ports)
    let enabled_listeners: Vec<serde_yaml::Value> = state
        .listeners
        .iter()
        .filter(|l| l.enabled)
        .map(|l| {
            let mut m = serde_yaml::Mapping::new();
            m.insert("name".into(), serde_yaml::Value::String(l.name.clone()));
            m.insert("type".into(), serde_yaml::Value::String(l.listener_type.clone()));
            m.insert("listen".into(), serde_yaml::Value::String(l.listen.clone()));
            m.insert("port".into(), serde_yaml::Value::Number(l.port.into()));
            m.insert("udp".into(), serde_yaml::Value::Bool(l.udp));
            if !l.proxy.trim().is_empty() {
                m.insert("proxy".into(), serde_yaml::Value::String(l.proxy.clone()));
            }
            if !l.auth.trim().is_empty() {
                let parts: Vec<&str> = l.auth.splitn(2, ':').collect();
                if parts.len() == 2 {
                    let mut u = serde_yaml::Mapping::new();
                    u.insert("username".into(), serde_yaml::Value::String(parts[0].into()));
                    u.insert("password".into(), serde_yaml::Value::String(parts[1].into()));
                    m.insert("users".into(), serde_yaml::Value::Sequence(vec![serde_yaml::Value::Mapping(u)]));
                }
            }
            serde_yaml::Value::Mapping(m)
        })
        .collect();
    if !enabled_listeners.is_empty() {
        doc.insert("listeners".into(), serde_yaml::Value::Sequence(enabled_listeners));
    }

    // Proxies from imported subscriptions (deduplicated by name)
    let mut proxies_seq: Vec<serde_yaml::Value> = Vec::new();
    let mut seen_names = std::collections::HashSet::new();
    let mut all_proxy_names: Vec<String> = Vec::new();
    for src in &state.sources {
        for p in &src.raw_proxies {
            if let Ok(yv) = serde_yaml::to_value(p) {
                if let Some(name) = yv.get("name").and_then(|v| v.as_str()) {
                    if seen_names.insert(name.to_string()) {
                        all_proxy_names.push(name.to_string());
                        proxies_seq.push(yv);
                    }
                }
            }
        }
    }
    doc.insert("proxies".into(), serde_yaml::Value::Sequence(proxies_seq));

    // Proxy groups
    let mut groups_seq: Vec<serde_yaml::Value> = Vec::new();
    if !state.proxy_groups.is_empty() {
        for g in &state.proxy_groups {
            let mut gm = serde_yaml::Mapping::new();
            gm.insert("name".into(), serde_yaml::Value::String(g.name.clone()));
            let gtype = if g.group_type.is_empty() { "select" } else { g.group_type.as_str() };
            gm.insert("type".into(), serde_yaml::Value::String(gtype.into()));
            let mut members: Vec<serde_yaml::Value> = g
                .nodes
                .iter()
                .filter(|n| seen_names.contains(&n.name) || matches!(n.name.as_str(), "DIRECT" | "REJECT"))
                .map(|n| serde_yaml::Value::String(n.name.clone()))
                .collect();
            if members.is_empty() {
                members.push(serde_yaml::Value::String("DIRECT".into()));
            }
            gm.insert("proxies".into(), serde_yaml::Value::Sequence(members));
            groups_seq.push(serde_yaml::Value::Mapping(gm));
        }
    } else if !all_proxy_names.is_empty() {
        let mut gm = serde_yaml::Mapping::new();
        gm.insert("name".into(), serde_yaml::Value::String("PROXY".into()));
        gm.insert("type".into(), serde_yaml::Value::String("select".into()));
        let mut members: Vec<serde_yaml::Value> = all_proxy_names
            .iter()
            .map(|n| serde_yaml::Value::String(n.clone()))
            .collect();
        members.push(serde_yaml::Value::String("DIRECT".into()));
        gm.insert("proxies".into(), serde_yaml::Value::Sequence(members));
        groups_seq.push(serde_yaml::Value::Mapping(gm));
    }
    doc.insert("proxy-groups".into(), serde_yaml::Value::Sequence(groups_seq));

    // Rules from active profile
    let mut rules_seq: Vec<serde_yaml::Value> = Vec::new();
    if let Some(prof) = state
        .profiles
        .iter()
        .find(|p| p.id == state.active_profile_id)
        .or_else(|| state.profiles.first())
    {
        if let Ok(serde_yaml::Value::Mapping(m)) = serde_yaml::from_str::<serde_yaml::Value>(&prof.merge_yaml) {
            if let Some(serde_yaml::Value::Sequence(rs)) = m.get(&serde_yaml::Value::String("rules".into())) {
                rules_seq = rs.clone();
            }
        }
    }
    if rules_seq.is_empty() {
        let fallback = if all_proxy_names.is_empty() { "MATCH,DIRECT" } else { "MATCH,PROXY" };
        rules_seq.push(serde_yaml::Value::String(fallback.into()));
    }
    doc.insert("rules".into(), serde_yaml::Value::Sequence(rules_seq));

    Ok(serde_yaml::to_string(&serde_yaml::Value::Mapping(doc))?)
}
