use crate::models::{AppState, ExternalSource, ProxyGroup, ProxyNode};
use anyhow::{anyhow, bail, Result};
use base64::Engine;
use serde_json::{json, Value};
use std::time::Duration;
use url::Url;

#[derive(Debug, Clone)]
pub struct ParsedSubscription {
    pub name: String,
    pub url: String,
    pub userinfo: Option<String>,
    pub raw_proxies: Vec<Value>,
    pub groups: Vec<ProxyGroup>,
    pub rules: Vec<String>,
}

pub async fn fetch_and_parse_subscription(raw_url: &str, name_hint: Option<&str>) -> Result<ParsedSubscription> {
    let trimmed = raw_url.trim();
    let parsed_url = Url::parse(trimmed).map_err(|_| anyhow!("无效的订阅 URL"))?;
    if !matches!(parsed_url.scheme(), "http" | "https") {
        bail!("仅支持 http:// 或 https:// 订阅链接");
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent("clash.meta/v1.19.35")
        .build()?;

    let resp = client.get(trimmed).send().await?;
    if !resp.status().is_success() {
        bail!("订阅拉取失败: HTTP {}", resp.status().as_u16());
    }

    let userinfo = resp
        .headers()
        .get("subscription-userinfo")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    let body = resp.text().await?;
    let default_name = name_hint
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .or_else(|| parsed_url.host_str().map(|h| h.to_string()))
        .unwrap_or_else(|| "主订阅".into());

    parse_subscription_payload(&body, &default_name, trimmed, userinfo)
}

pub fn parse_subscription_payload(
    body: &str,
    name: &str,
    url: &str,
    userinfo: Option<String>,
) -> Result<ParsedSubscription> {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        bail!("订阅内容为空");
    }

    // 1. Try Clash/Mihomo YAML directly
    if let Ok(serde_yaml::Value::Mapping(map)) = serde_yaml::from_str::<serde_yaml::Value>(trimmed) {
        if let Some(serde_yaml::Value::Sequence(proxies_yaml)) =
            map.get(&serde_yaml::Value::String("proxies".into()))
        {
            let mut raw_proxies = Vec::new();
            let mut node_list = Vec::new();
            for p in proxies_yaml {
                if let Ok(jv) = serde_json::to_value(p) {
                    if let Some(pname) = jv.get("name").and_then(|v| v.as_str()) {
                        let proto = jv
                            .get("type")
                            .and_then(|v| v.as_str())
                            .unwrap_or("unknown")
                            .to_string();
                        let udp = jv.get("udp").and_then(|v| v.as_bool()).unwrap_or(true);
                        node_list.push(ProxyNode {
                            name: pname.to_string(),
                            proto,
                            ms: 0,
                            udp,
                        });
                        raw_proxies.push(jv);
                    }
                }
            }
            if !raw_proxies.is_empty() {
                let mut groups = Vec::new();
                if let Some(serde_yaml::Value::Sequence(gs)) =
                    map.get(&serde_yaml::Value::String("proxy-groups".into()))
                {
                    for g in gs {
                        if let Some(gm) = g.as_mapping() {
                            let gname = gm
                                .get(&serde_yaml::Value::String("name".into()))
                                .and_then(|v| v.as_str())
                                .unwrap_or("PROXY")
                                .to_string();
                            let gtype = gm
                                .get(&serde_yaml::Value::String("type".into()))
                                .and_then(|v| v.as_str())
                                .unwrap_or("select")
                                .to_string();
                            let mut members = Vec::new();
                            if let Some(serde_yaml::Value::Sequence(pnames)) =
                                gm.get(&serde_yaml::Value::String("proxies".into()))
                            {
                                for pn in pnames {
                                    if let Some(s) = pn.as_str() {
                                        if let Some(found) = node_list.iter().find(|n| n.name == s) {
                                            members.push(found.clone());
                                        }
                                    }
                                }
                            }
                            if !members.is_empty() {
                                let selected = members[0].name.clone();
                                groups.push(ProxyGroup {
                                    name: gname,
                                    group_type: gtype,
                                    selected,
                                    nodes: members,
                                });
                            }
                        }
                    }
                }
                if groups.is_empty() {
                    let selected = node_list[0].name.clone();
                    groups.push(ProxyGroup {
                        name: "PROXY".into(),
                        group_type: "select".into(),
                        selected,
                        nodes: node_list,
                    });
                }

                let mut rules = Vec::new();
                if let Some(serde_yaml::Value::Sequence(rs)) =
                    map.get(&serde_yaml::Value::String("rules".into()))
                {
                    for r in rs {
                        if let Some(s) = r.as_str() {
                            rules.push(s.to_string());
                        }
                    }
                }

                return Ok(ParsedSubscription {
                    name: name.to_string(),
                    url: url.to_string(),
                    userinfo,
                    raw_proxies,
                    groups,
                    rules,
                });
            }
        }
    }

    // 2. Fallback: Base64 or plain-text URI list (ss://, vmess://, vless://, trojan://, hysteria2://, tuic://)
    let decoded = decode_base64_loose(trimmed).unwrap_or_else(|| trimmed.to_string());
    let mut raw_proxies = Vec::new();
    let mut nodes = Vec::new();
    for (idx, line) in decoded.lines().enumerate() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if let Some((jv, node)) = parse_proxy_uri(l, idx + 1) {
            raw_proxies.push(jv);
            nodes.push(node);
        }
    }

    if raw_proxies.is_empty() {
        bail!("未能从订阅内容中解析出有效节点（支持 Clash YAML 及 Base64 节点链接）");
    }

    let selected = nodes[0].name.clone();
    let groups = vec![ProxyGroup {
        name: "PROXY".into(),
        group_type: "select".into(),
        selected,
        nodes,
    }];

    Ok(ParsedSubscription {
        name: name.to_string(),
        url: url.to_string(),
        userinfo,
        raw_proxies,
        groups,
        rules: vec![],
    })
}

fn decode_base64_loose(s: &str) -> Option<String> {
    let compact: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    for engine in [
        base64::engine::general_purpose::STANDARD,
        base64::engine::general_purpose::STANDARD_NO_PAD,
        base64::engine::general_purpose::URL_SAFE,
        base64::engine::general_purpose::URL_SAFE_NO_PAD,
    ] {
        if let Ok(bytes) = engine.decode(&compact) {
            if let Ok(text) = String::from_utf8(bytes) {
                if text.contains("://") {
                    return Some(text);
                }
            }
        }
    }
    None
}

fn parse_proxy_uri(uri: &str, idx: usize) -> Option<(Value, ProxyNode)> {
    if let Some(rest) = uri.strip_prefix("vmess://") {
        let raw = decode_base64_loose(rest)?;
        let v: Value = serde_json::from_str(&raw).ok()?;
        let name = v.get("ps").and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_string()).unwrap_or_else(|| format!("VMess-{}", idx));
        let server = v.get("add").and_then(|x| x.as_str())?;
        let port = v.get("port").and_then(|x| x.as_u64().or_else(|| x.as_str().and_then(|s| s.parse().ok())))?;
        let uuid = v.get("id").and_then(|x| x.as_str())?;
        let alter_id = v.get("aid").and_then(|x| x.as_u64().or_else(|| x.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0);
        let tls = v.get("tls").and_then(|x| x.as_str()).unwrap_or("") == "tls";
        let jv = json!({
            "name": name,
            "type": "vmess",
            "server": server,
            "port": port,
            "uuid": uuid,
            "alterId": alter_id,
            "cipher": "auto",
            "tls": tls,
            "udp": true
        });
        return Some((jv, ProxyNode { name, proto: "vmess".into(), ms: 0, udp: true }));
    }

    let u = Url::parse(uri).ok()?;
    let scheme = u.scheme().to_ascii_lowercase();
    let server = u.host_str()?.to_string();
    let port = u.port().unwrap_or(443);
    let frag = u.fragment().map(|f| percent_decode(f)).filter(|s| !s.is_empty());
    let name = frag.unwrap_or_else(|| format!("{}-{}", scheme.to_uppercase(), idx));

    match scheme.as_str() {
        "vless" => {
            let uuid = u.username().to_string();
            let jv = json!({
                "name": name,
                "type": "vless",
                "server": server,
                "port": port,
                "uuid": uuid,
                "tls": true,
                "udp": true
            });
            Some((jv, ProxyNode { name, proto: "vless".into(), ms: 0, udp: true }))
        }
        "trojan" => {
            let password = u.username().to_string();
            let jv = json!({
                "name": name,
                "type": "trojan",
                "server": server,
                "port": port,
                "password": password,
                "udp": true
            });
            Some((jv, ProxyNode { name, proto: "trojan".into(), ms: 0, udp: true }))
        }
        "hysteria2" | "hy2" => {
            let password = u.username().to_string();
            let jv = json!({
                "name": name,
                "type": "hysteria2",
                "server": server,
                "port": port,
                "password": password,
                "udp": true
            });
            Some((jv, ProxyNode { name, proto: "hysteria2".into(), ms: 0, udp: true }))
        }
        "ss" => {
            let user_raw = percent_decode(u.username());
            let decoded_user = decode_base64_loose(&user_raw).unwrap_or(user_raw);
            let (cipher, password) = decoded_user.split_once(':').unwrap_or(("aes-256-gcm", ""));
            let jv = json!({
                "name": name,
                "type": "ss",
                "server": server,
                "port": port,
                "cipher": cipher,
                "password": password,
                "udp": true
            });
            Some((jv, ProxyNode { name, proto: "ss".into(), ms: 0, udp: true }))
        }
        _ => None,
    }
}

fn percent_decode(s: &str) -> String {
    let mut out = Vec::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex_str, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn apply_parsed_subscription(state: &mut AppState, parsed: ParsedSubscription) -> ExternalSource {
    let count = parsed.raw_proxies.len() as u32;
    let src = ExternalSource {
        id: format!("src-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)),
        name: parsed.name,
        url: parsed.url,
        policy: "auto".into(),
        nodes: count,
        updated: "刚刚同步".into(),
        ok: true,
        userinfo: parsed.userinfo,
        raw_proxies: parsed.raw_proxies,
    };

    if let Some(existing) = state.sources.iter_mut().find(|s| s.url == src.url) {
        *existing = src.clone();
    } else {
        state.sources.push(src.clone());
    }

    // Merge proxy groups cleanly
    for g in parsed.groups {
        if let Some(ex) = state.proxy_groups.iter_mut().find(|x| x.name == g.name) {
            *ex = g;
        } else {
            state.proxy_groups.push(g);
        }
    }

    state.rev += 1;
    src
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_clash_yaml_and_base64_uris() {
        let yaml = r#"
proxies:
  - name: JP-Edge
    type: trojan
    server: 198.51.100.10
    port: 443
    password: secret-password
    udp: true
proxy-groups:
  - name: PROXY
    type: select
    proxies:
      - JP-Edge
"#;
        let parsed = parse_subscription_payload(yaml, "test", "https://sub.invalid/yaml", None).unwrap();
        assert_eq!(parsed.raw_proxies.len(), 1);
        assert_eq!(parsed.groups.len(), 1);
        assert_eq!(parsed.groups[0].nodes[0].name, "JP-Edge");

        let uri_list = "trojan://pass123@198.51.100.11:443#SG-Node\n";
        let b64 = base64::engine::general_purpose::STANDARD.encode(uri_list);
        let parsed2 = parse_subscription_payload(&b64, "b64", "https://sub.invalid/b64", None).unwrap();
        assert_eq!(parsed2.raw_proxies.len(), 1);
        assert_eq!(parsed2.groups[0].nodes[0].name, "SG-Node");
    }
}
