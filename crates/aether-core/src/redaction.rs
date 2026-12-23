use crate::models::{
    AppState, ConnectionFlow, ExternalSource, GlobalSettings, ListenerConfig, LogEntry,
    ProxyGroup, ProxyNode, RevisionEntry,
};
use serde_json::{json, Map, Value};

const GENERIC_SECRET_KEYS: &[&str] = &[
    "password", "passwd", "secret", "token", "private-key", "private_key",
    "preshared-key", "pre-shared-key", "preshared_key", "psk", "auth-str",
    "auth_str", "auth", "obfs-password", "obfs_password", "api-key", "api_key",
    "authorization", "cookie", "credential", "uuid", "short-id", "short_id",
];

fn is_secret_key(k: &str) -> bool {
    let kl = k.trim().to_ascii_lowercase();
    GENERIC_SECRET_KEYS
        .iter()
        .any(|s| kl == *s || kl.ends_with(&format!("-{}", s)) || kl.ends_with(&format!("_{}", s)))
}

pub fn mask_server_endpoint(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return String::new();
    }
    if let Ok(ip) = s.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V4(v4) if v4.is_loopback() => v4.to_string(),
            std::net::IpAddr::V4(v4) => {
                let o = v4.octets();
                format!("{}.{}.{}.***", o[0], o[1], o[2])
            }
            std::net::IpAddr::V6(v6) if v6.is_loopback() => v6.to_string(),
            std::net::IpAddr::V6(v6) => {
                let g = v6.segments();
                format!("{:x}:{:x}::***", g[0], g[1])
            }
        };
    }
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() >= 3 {
        format!("***.{}.{}", parts[parts.len() - 2], parts[parts.len() - 1])
    } else if parts.len() == 2 {
        let head: String = parts[0].chars().take(1).collect();
        format!("{}***.{}", head, parts[1])
    } else {
        "***".into()
    }
}

pub fn mask_keep_tail(raw: &str, tail: usize) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return String::new();
    }
    let count = t.chars().count();
    if count <= tail {
        return "••••".into();
    }
    let suffix: String = t.chars().skip(count - tail).collect();
    format!("••••{}", suffix)
}

pub fn mask_public_fingerprint(raw: &str) -> String {
    let t = raw.trim();
    let chars: Vec<char> = t.chars().collect();
    if chars.len() <= 12 {
        return "••••".into();
    }
    let head: String = chars[..6].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{}…{}", head, tail)
}

pub fn redact_url(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return String::new();
    }
    let (scheme, rest) = match t.split_once("://") {
        Some((s, r)) => (Some(s), r),
        None => (None, t),
    };
    let host_port = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let clean_host = host_port.rsplit_once('@').map(|(_, h)| h).unwrap_or(host_port);
    let has_extra = rest.len() > host_port.len();
    match (scheme, has_extra) {
        (Some(s), true) => format!("{}://{}/*** [redacted]", s, clean_host),
        (Some(s), false) => format!("{}://{}", s, clean_host),
        (None, true) => format!("{}/*** [redacted]", clean_host),
        (None, false) => clean_host.to_string(),
    }
}

pub fn redact_listener_auth(auth: &str) -> String {
    let t = auth.trim();
    if t.is_empty() {
        return String::new();
    }
    if let Some((u, _)) = t.split_once(':') {
        let user = u.trim();
        if user.is_empty() { "••••".into() } else { format!("{}:••••", user) }
    } else {
        "••••".into()
    }
}

pub fn normalize_node_protocol(proto: &str) -> &'static str {
    match proto.trim().to_ascii_lowercase().as_str() {
        "ss" | "shadowsocks" | "ssr" => "shadowsocks",
        "vmess" | "vless" => "v2ray",
        "trojan" => "trojan",
        "wireguard" | "wg" => "wireguard",
        "hysteria" | "hysteria2" | "hy2" | "tuic" => "quic_tunnel",
        "http" | "https" | "socks" | "socks5" | "socks4" => "http_socks",
        _ => "generic",
    }
}

pub fn redact_proxy_object(raw: &Map<String, Value>) -> Value {
    let proto_raw = raw
        .get("type")
        .or_else(|| raw.get("proto"))
        .and_then(|v| v.as_str())
        .unwrap_or("generic");
    let family = normalize_node_protocol(proto_raw);

    let mut out = Map::new();
    for (k, v) in raw {
        let kl = k.trim().to_ascii_lowercase();
        let next = match (family, kl.as_str()) {
            (_, "server") => Value::String(v.as_str().map(mask_server_endpoint).unwrap_or_else(|| "[REDACTED]".into())),
            ("wireguard", "private-key" | "private_key" | "preshared-key" | "pre-shared-key" | "preshared_key" | "psk") => {
                Value::String("[REDACTED:WG_KEY]".into())
            }
            ("wireguard", "public-key" | "public_key") => {
                Value::String(v.as_str().map(mask_public_fingerprint).unwrap_or_else(|| "[REDACTED]".into()))
            }
            ("shadowsocks", "password" | "passwd") => Value::String("[REDACTED:SS_PASSWORD]".into()),
            ("v2ray", "uuid") => Value::String(v.as_str().map(|s| mask_keep_tail(s, 4)).unwrap_or_else(|| "[REDACTED:UUID]".into())),
            ("trojan", "password" | "passwd") => Value::String("[REDACTED:TROJAN_PASSWORD]".into()),
            ("quic_tunnel", "password" | "obfs-password" | "obfs_password" | "auth-str" | "auth_str" | "token") => {
                Value::String("[REDACTED:QUIC_AUTH]".into())
            }
            ("quic_tunnel", "uuid") => Value::String(v.as_str().map(|s| mask_keep_tail(s, 4)).unwrap_or_else(|| "[REDACTED:UUID]".into())),
            ("http_socks", "username" | "user") => Value::String(v.as_str().map(|s| mask_keep_tail(s, 2)).unwrap_or_else(|| "[REDACTED]".into())),
            ("http_socks", "password" | "passwd") => Value::String("[REDACTED:PROXY_PASSWORD]".into()),
            (_, _) if is_secret_key(&kl) => Value::String("[REDACTED]".into()),
            (_, _) => redact_nested(v, family),
        };
        out.insert(k.clone(), next);
    }
    out.insert("_redactionPolicy".into(), Value::String(family.into()));
    Value::Object(out)
}

fn redact_nested(v: &Value, family: &str) -> Value {
    match v {
        Value::Object(map) => {
            let mut m = Map::new();
            for (k, val) in map {
                let kl = k.trim().to_ascii_lowercase();
                let next = match (family, kl.as_str()) {
                    ("v2ray", "public-key" | "public_key") => {
                        Value::String(val.as_str().map(mask_public_fingerprint).unwrap_or_else(|| "[REDACTED]".into()))
                    }
                    ("v2ray", "short-id" | "short_id") => Value::String("[REDACTED:SHORT_ID]".into()),
                    (_, "headers") => match val {
                        Value::Object(hdrs) => {
                            let mut hm = Map::new();
                            for (hk, hv) in hdrs {
                                let hkl = hk.to_ascii_lowercase();
                                if hkl == "authorization" || hkl == "cookie" || hkl.contains("token") || hkl.contains("key") {
                                    hm.insert(hk.clone(), Value::String("[REDACTED:HEADER]".into()));
                                } else {
                                    hm.insert(hk.clone(), hv.clone());
                                }
                            }
                            Value::Object(hm)
                        }
                        other => redact_nested(other, family),
                    },
                    (_, _) if is_secret_key(&kl) => Value::String("[REDACTED]".into()),
                    _ => redact_nested(val, family),
                };
                m.insert(k.clone(), next);
            }
            Value::Object(m)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(|i| redact_nested(i, family)).collect()),
        other => other.clone(),
    }
}

pub fn redact_inline_secrets(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    for marker in ["password=", "token=", "secret=", "uuid=", "private-key=", "api_key=", "authorization:"] {
        if let Some(pos) = lower.find(marker) {
            let prefix = &text[..pos + marker.len()];
            let after = &text[pos + marker.len()..];
            let end_rel = after
                .find(|c: char| c.is_whitespace() || c == '&' || c == ',' || c == ';' || c == '"' || c == '\'')
                .unwrap_or(after.len());
            let suffix = &after[end_rel..];
            return format!("{}[REDACTED]{}", prefix, redact_inline_secrets(suffix));
        }
    }
    text.to_string()
}

pub fn redact_proxy_node(n: &ProxyNode) -> Value {
    json!({
        "name": n.name,
        "proto": n.proto,
        "policyFamily": normalize_node_protocol(&n.proto),
        "ms": n.ms,
        "udp": n.udp
    })
}

pub fn redact_proxy_group(g: &ProxyGroup) -> Value {
    json!({
        "name": g.name,
        "type": g.group_type,
        "selected": g.selected,
        "nodes": g.nodes.iter().map(redact_proxy_node).collect::<Vec<_>>()
    })
}

pub fn redact_listener(ln: &ListenerConfig) -> Value {
    json!({
        "id": ln.id,
        "name": ln.name,
        "type": ln.listener_type,
        "listen": ln.listen,
        "port": ln.port,
        "proxy": ln.proxy,
        "note": ln.note,
        "udp": ln.udp,
        "hasAuth": !ln.auth.trim().is_empty(),
        "auth": redact_listener_auth(&ln.auth),
        "enabled": ln.enabled
    })
}

pub fn redact_source(src: &ExternalSource) -> Value {
    json!({
        "id": src.id,
        "name": src.name,
        "url": redact_url(&src.url),
        "policy": src.policy,
        "nodes": src.nodes,
        "updated": src.updated,
        "ok": src.ok
    })
}

pub fn redact_flow(f: &ConnectionFlow) -> Value {
    json!({
        "id": f.id,
        "app": f.app,
        "host": f.host.split(['?', '#']).next().unwrap_or(&f.host),
        "proto": f.proto,
        "dstIp": mask_server_endpoint(f.dst_ip.split(':').next().unwrap_or(&f.dst_ip)),
        "exit": f.exit,
        "exitIp": mask_server_endpoint(&f.exit_ip),
        "rule": f.rule,
        "latencyMs": f.latency_ms
    })
}

pub fn redact_log(l: &LogEntry) -> Value {
    json!({
        "time": l.time,
        "level": l.level,
        "msg": redact_inline_secrets(&l.msg)
    })
}

pub fn redact_revision(r: &RevisionEntry) -> Value {
    json!({
        "rev": r.rev,
        "time": r.time,
        "actor": r.actor,
        "msg": redact_inline_secrets(&r.msg),
        "diff": redact_inline_secrets(&r.diff),
        "canUndo": r.before_merge_yaml.is_some() || r.before_listeners.is_some()
    })
}

pub fn redact_settings(s: &GlobalSettings) -> Value {
    json!({
        "sysProxy": s.sys_proxy,
        "tun": s.tun,
        "bindAddress": s.bind_address,
        "mixedPort": s.mixed_port,
        "allowLan": s.allow_lan,
        "externalController": s.external_controller,
        "secret": if s.secret.is_empty() { "" } else { "[REDACTED]" },
        "logLevel": s.log_level,
        "ipv6": s.ipv6,
        "dnsEnhancedMode": s.dns_enhanced_mode,
        "mcpEnabled": s.mcp_enabled,
        "mcpToken": if s.mcp_token.is_empty() { "" } else { "[REDACTED]" },
        "subscriptionToken": if s.subscription_token.is_empty() { "" } else { "[REDACTED]" }
    })
}

pub fn redact_profile_yaml(raw_yaml: &str) -> Value {
    if raw_yaml.trim().is_empty() {
        return json!({});
    }
    let Ok(parsed) = serde_yaml::from_str::<serde_yaml::Value>(raw_yaml) else {
        return Value::String("[INVALID_YAML]".into());
    };
    let Ok(val) = serde_json::to_value(&parsed) else {
        return Value::String("[UNSERIALIZABLE_YAML]".into());
    };
    let Value::Object(map) = val else {
        return val;
    };
    let mut out = Map::new();
    for (k, v) in map {
        let kl = k.trim().to_ascii_lowercase();
        let next = match kl.as_str() {
            "secret" | "authentication" => Value::String("[REDACTED]".into()),
            "proxies" => match v {
                Value::Array(items) => Value::Array(
                    items
                        .into_iter()
                        .map(|i| match i {
                            Value::Object(m) => redact_proxy_object(&m),
                            other => other,
                        })
                        .collect(),
                ),
                other => other,
            },
            "proxy-providers" => match v {
                Value::Object(providers) => {
                    let mut pm = Map::new();
                    for (pn, pv) in providers {
                        if let Value::Object(mut obj) = pv {
                            if let Some(Value::String(u)) = obj.get("url") {
                                obj.insert("url".into(), Value::String(redact_url(u)));
                            }
                            pm.insert(pn, Value::Object(obj));
                        } else {
                            pm.insert(pn, pv);
                        }
                    }
                    Value::Object(pm)
                }
                other => other,
            },
            _ if is_secret_key(&kl) => Value::String("[REDACTED]".into()),
            _ => v,
        };
        out.insert(k, next);
    }
    Value::Object(out)
}

pub fn redact_system_overview(state: &AppState) -> Value {
    let active = state.profiles.iter().find(|p| p.id == state.active_profile_id);
    json!({
        "running": state.running,
        "mode": state.mode,
        "rev": state.rev,
        "activeProfileId": state.active_profile_id,
        "activeProfileName": active.map(|p| p.name.as_str()).unwrap_or(""),
        "counts": {
            "listeners": state.listeners.len(),
            "sources": state.sources.len(),
            "profiles": state.profiles.len(),
            "proxyGroups": state.proxy_groups.len(),
            "flows": state.flows.len(),
            "logs": state.logs.len()
        },
        "settings": redact_settings(&state.settings)
    })
}

pub fn policy_summary() -> Value {
    json!({
        "version": "2.0.0",
        "nodePolicies": {
            "wireguard": {
                "protocols": ["wireguard", "wg"],
                "redactFull": ["private-key", "preshared-key", "psk"],
                "maskPartial": ["public-key (fingerprint)", "server"],
                "keep": ["name", "type", "udp", "mtu", "ms"]
            },
            "v2ray": {
                "protocols": ["vmess", "vless"],
                "redactFull": ["reality-opts.short-id", "ws-opts.headers.Authorization/Cookie"],
                "maskPartial": ["uuid (tail 4)", "reality-opts.public-key (fingerprint)", "server"],
                "keep": ["name", "type", "network", "tls", "udp", "ms"]
            },
            "shadowsocks": {
                "protocols": ["ss", "shadowsocks", "ssr"],
                "redactFull": ["password", "plugin-opts secrets"],
                "maskPartial": ["server"],
                "keep": ["name", "type", "cipher", "udp", "ms"]
            },
            "trojan": {
                "protocols": ["trojan"],
                "redactFull": ["password", "ws-opts.headers.Authorization/Cookie"],
                "maskPartial": ["server"],
                "keep": ["name", "type", "sni", "udp", "ms"]
            },
            "quic_tunnel": {
                "protocols": ["hysteria", "hysteria2", "hy2", "tuic"],
                "redactFull": ["password", "obfs-password", "auth-str", "token"],
                "maskPartial": ["uuid (tail 4)", "server"],
                "keep": ["name", "type", "alpn", "sni", "udp", "ms"]
            },
            "http_socks": {
                "protocols": ["http", "https", "socks", "socks5"],
                "redactFull": ["password"],
                "maskPartial": ["username (tail 2)", "server"],
                "keep": ["name", "type", "tls", "udp", "ms"]
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn per_node_redaction_never_leaks_secrets() {
        let wg: Map<String, Value> = serde_json::from_value(json!({
            "name": "hq-wg",
            "type": "wireguard",
            "server": "198.51.100.42",
            "private-key": "TOP_SECRET_PRIV_KEY",
            "public-key": "PUBKEY1234567890ABCD"
        }))
        .unwrap();
        let rw = redact_proxy_object(&wg);
        assert!(!rw.to_string().contains("TOP_SECRET_PRIV_KEY"));
        assert_eq!(rw["private-key"], "[REDACTED:WG_KEY]");
        assert_eq!(rw["public-key"], "PUBKEY…ABCD");
        assert_eq!(rw["server"], "198.51.100.***");

        let vless: Map<String, Value> = serde_json::from_value(json!({
            "name": "vpc-vless",
            "type": "vless",
            "server": "edge.us.corp.internal",
            "uuid": "11111111-2222-3333-4444-55556666abcd",
            "reality-opts": { "short-id": "cafebabe" }
        }))
        .unwrap();
        let rv = redact_proxy_object(&vless);
        assert!(!rv.to_string().contains("cafebabe"));
        assert_eq!(rv["uuid"], "••••abcd");
        assert_eq!(rv["server"], "***.corp.internal");
    }
}
