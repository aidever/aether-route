use crate::composer::validate_listener;
use crate::models::{AppState, ExternalSource, ListenerConfig, RevisionEntry};
use crate::redaction;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const VALID_LISTENER_TYPES: &[&str] = &["mixed", "socks", "http", "redir", "tproxy", "tunnel"];
const VALID_LOG_LEVELS: &[&str] = &["silent", "error", "warning", "info", "debug"];
const VALID_MODES: &[&str] = &["rule", "global", "direct"];

#[derive(Debug, Deserialize)]
pub struct McpRequest {
    pub jsonrpc: Option<String>,
    pub id: Option<Value>,
    pub method: String,
    pub params: Option<Value>,
}

#[derive(Debug, Serialize)]
pub struct McpResponse {
    pub jsonrpc: &'static str,
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<Value>,
}

pub fn list_tools() -> Value {
    json!({
        "tools": [
            { "name": "system_overview", "description": "Redacted system status, active profile, and resource counts", "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false } },
            { "name": "diagnose_target", "description": "Inspect matched routing flows for a domain or CIDR", "inputSchema": { "type": "object", "properties": { "target": { "type": "string" } }, "required": ["target"], "additionalProperties": false } },
            { "name": "flows_list", "description": "List active connection flows with endpoints masked", "inputSchema": { "type": "object", "properties": { "query": { "type": "string" }, "limit": { "type": "integer", "minimum": 1, "maximum": 100 } }, "additionalProperties": false } },
            { "name": "logs_list", "description": "Read recent runtime logs with inline secrets redacted", "inputSchema": { "type": "object", "properties": { "level": { "type": "string", "enum": ["silent", "error", "warning", "info", "debug"] }, "limit": { "type": "integer", "minimum": 1, "maximum": 200 } }, "additionalProperties": false } },
            { "name": "proxy_groups_list", "description": "List proxy groups and nodes with protocol redaction family tags", "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false } },
            { "name": "proxy_select", "description": "Select an active node in a proxy group", "inputSchema": { "type": "object", "properties": { "group": { "type": "string" }, "node": { "type": "string" } }, "required": ["group", "node"], "additionalProperties": false } },
            { "name": "listeners_list", "description": "List local ingress listeners with credentials redacted", "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false } },
            { "name": "listener_upsert", "description": "Create or update a local ingress listener with IP and port-conflict checks", "inputSchema": { "type": "object", "properties": { "name": { "type": "string" }, "type": { "type": "string", "enum": ["mixed", "socks", "http", "redir", "tproxy", "tunnel"] }, "listen": { "type": "string" }, "port": { "type": "integer", "minimum": 1, "maximum": 65535 }, "proxy": { "type": "string" }, "note": { "type": "string" }, "udp": { "type": "boolean" }, "auth": { "type": "string" } }, "required": ["name", "port", "proxy"], "additionalProperties": false } },
            { "name": "listener_delete", "description": "Delete a local ingress listener by id or name", "inputSchema": { "type": "object", "properties": { "id": { "type": "string" }, "name": { "type": "string" } }, "additionalProperties": false } },
            { "name": "sources_list", "description": "List upstream subscription sources with URLs stripped of secrets", "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false } },
            { "name": "source_upsert", "description": "Create or update an upstream subscription source", "inputSchema": { "type": "object", "properties": { "name": { "type": "string" }, "url": { "type": "string" }, "policy": { "type": "string", "enum": ["auto", "proxy", "direct"] } }, "required": ["name", "url"], "additionalProperties": false } },
            { "name": "source_refresh", "description": "Refresh all configured upstream subscription sources", "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false } },
            { "name": "profile_inspect", "description": "Inspect active profile with structural per-node-type YAML redaction", "inputSchema": { "type": "object", "properties": { "profile_id": { "type": "string" } }, "additionalProperties": false } },
            { "name": "profile_patch", "description": "Insert a Mihomo routing rule before MATCH with revision snapshot", "inputSchema": { "type": "object", "properties": { "rule": { "type": "string" } }, "required": ["rule"], "additionalProperties": false } },
            { "name": "profile_rule_remove", "description": "Remove an exact Mihomo routing rule line with revision snapshot", "inputSchema": { "type": "object", "properties": { "rule": { "type": "string" } }, "required": ["rule"], "additionalProperties": false } },
            { "name": "runtime_settings_set", "description": "Update runtime settings (mode, log_level, tun, sys_proxy, ipv6, allow_lan)", "inputSchema": { "type": "object", "properties": { "mode": { "type": "string", "enum": ["rule", "global", "direct"] }, "log_level": { "type": "string", "enum": ["silent", "error", "warning", "info", "debug"] }, "tun": { "type": "boolean" }, "sys_proxy": { "type": "boolean" }, "ipv6": { "type": "boolean" }, "allow_lan": { "type": "boolean" } }, "additionalProperties": false } },
            { "name": "revision_history", "description": "List redacted profile revisions and undo availability", "inputSchema": { "type": "object", "properties": { "limit": { "type": "integer", "minimum": 1, "maximum": 30 } }, "additionalProperties": false } },
            { "name": "revision_undo", "description": "Atomically rollback a profile revision (YAML and listeners)", "inputSchema": { "type": "object", "properties": { "rev": { "type": "integer" } }, "additionalProperties": false } },
            { "name": "redaction_policy_inspect", "description": "Inspect the per-node-type redaction rules enforced on all Agent/MCP outputs", "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false } }
        ]
    })
}

pub fn patch_rules_yaml(existing_yaml: &str, rule: &str) -> Result<String> {
    let clean = rule.trim();
    if clean.is_empty() || clean.chars().any(|c| c.is_control()) || !clean.contains(',') {
        bail!("规则格式无效（应为 TYPE,PAYLOAD,TARGET 单行）");
    }
    let mut root: serde_yaml::Mapping = if existing_yaml.trim().is_empty() {
        serde_yaml::Mapping::new()
    } else {
        match serde_yaml::from_str::<serde_yaml::Value>(existing_yaml)? {
            serde_yaml::Value::Mapping(m) => m,
            serde_yaml::Value::Null => serde_yaml::Mapping::new(),
            _ => bail!("YAML 根节点必须是对象"),
        }
    };
    let key = serde_yaml::Value::String("rules".into());
    if !matches!(root.get(&key), Some(serde_yaml::Value::Sequence(_))) {
        root.insert(key.clone(), serde_yaml::Value::Sequence(vec![]));
    }
    let Some(serde_yaml::Value::Sequence(seq)) = root.get_mut(&key) else { unreachable!() };
    let val = serde_yaml::Value::String(clean.to_string());
    if !seq.contains(&val) {
        if let Some(pos) = seq.iter().position(|v| v.as_str().map(|s| s.trim().to_ascii_uppercase().starts_with("MATCH,")).unwrap_or(false)) {
            seq.insert(pos, val);
        } else {
            seq.push(val);
        }
    }
    Ok(serde_yaml::to_string(&serde_yaml::Value::Mapping(root))?)
}

pub fn remove_rule_yaml(existing_yaml: &str, rule: &str) -> Result<(String, bool)> {
    let target = rule.trim();
    let mut root: serde_yaml::Mapping = match serde_yaml::from_str::<serde_yaml::Value>(existing_yaml)? {
        serde_yaml::Value::Mapping(m) => m,
        _ => bail!("YAML 根节点必须是对象"),
    };
    let key = serde_yaml::Value::String("rules".into());
    let Some(serde_yaml::Value::Sequence(seq)) = root.get_mut(&key) else {
        return Ok((existing_yaml.to_string(), false));
    };
    let before = seq.len();
    seq.retain(|v| v.as_str().map(|s| s.trim() != target).unwrap_or(true));
    let removed = seq.len() < before;
    Ok((serde_yaml::to_string(&serde_yaml::Value::Mapping(root))?, removed))
}

pub fn handle_mcp_request(state: &mut AppState, req: McpRequest) -> Option<McpResponse> {
    if req.id.is_none() || req.method.starts_with("notifications/") {
        return None;
    }
    let id = req.id.unwrap_or(Value::Null);
    Some(match req.method.as_str() {
        "initialize" => McpResponse {
            jsonrpc: "2.0",
            id,
            result: Some(json!({
                "protocolVersion": "2024-11-05",
                "serverInfo": { "name": "aether-route-mcp", "version": env!("CARGO_PKG_VERSION") },
                "capabilities": { "tools": {} }
            })),
            error: None,
        },
        "ping" => McpResponse { jsonrpc: "2.0", id, result: Some(json!({})), error: None },
        "tools/list" => McpResponse { jsonrpc: "2.0", id, result: Some(list_tools()), error: None },
        "tools/call" => {
            let params = req.params.unwrap_or(json!({}));
            let Some(name) = params.get("name").and_then(|v| v.as_str()) else {
                return Some(McpResponse {
                    jsonrpc: "2.0",
                    id,
                    result: None,
                    error: Some(json!({ "code": -32602, "message": "Missing tool name" })),
                });
            };
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let out = execute_tool(state, name, &args);
            let is_err = out.get("ok").and_then(|v| v.as_bool()) == Some(false);
            McpResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({
                    "content": [{ "type": "text", "text": serde_json::to_string_pretty(&out).unwrap_or_default() }],
                    "isError": is_err
                })),
                error: None,
            }
        }
        other => McpResponse {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(json!({ "code": -32601, "message": format!("Method not found: {}", other) })),
        },
    })
}

pub fn execute_tool(state: &mut AppState, name: &str, args: &Value) -> Value {
    match name {
        "system_overview" => json!({ "ok": true, "overview": redaction::redact_system_overview(state) }),
        "diagnose_target" => {
            let target = args.get("target").and_then(|v| v.as_str()).unwrap_or("").trim();
            if target.is_empty() {
                return json!({ "ok": false, "error": "target 不能为空" });
            }
            let matched: Vec<Value> = state
                .flows
                .iter()
                .filter(|f| f.host.contains(target) || f.rule.contains(target))
                .map(redaction::redact_flow)
                .collect();
            json!({ "ok": true, "target": target, "running": state.running, "matchedFlows": matched })
        }
        "flows_list" => {
            let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("").trim().to_ascii_lowercase();
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(50).min(100) as usize;
            let items: Vec<Value> = state
                .flows
                .iter()
                .filter(|f| q.is_empty() || f.host.to_ascii_lowercase().contains(&q))
                .take(limit)
                .map(redaction::redact_flow)
                .collect();
            json!({ "ok": true, "flows": items })
        }
        "logs_list" => {
            let lv = args.get("level").and_then(|v| v.as_str()).unwrap_or("").trim();
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(50).min(200) as usize;
            let items: Vec<Value> = state
                .logs
                .iter()
                .filter(|l| lv.is_empty() || l.level.eq_ignore_ascii_case(lv))
                .take(limit)
                .map(redaction::redact_log)
                .collect();
            json!({ "ok": true, "logs": items })
        }
        "proxy_groups_list" => json!({ "ok": true, "proxyGroups": state.proxy_groups.iter().map(redaction::redact_proxy_group).collect::<Vec<_>>() }),
        "proxy_select" => {
            let group = args.get("group").and_then(|v| v.as_str()).unwrap_or("").trim();
            let node = args.get("node").and_then(|v| v.as_str()).unwrap_or("").trim();
            let Some(g) = state.proxy_groups.iter_mut().find(|g| g.name == group) else {
                return json!({ "ok": false, "error": format!("未找到策略组: {}", group) });
            };
            if !g.nodes.iter().any(|n| n.name == node) {
                return json!({ "ok": false, "error": format!("策略组 {} 中不存在节点 {}", group, node) });
            }
            g.selected = node.to_string();
            state.rev += 1;
            json!({ "ok": true, "rev": state.rev, "group": group, "selected": node })
        }
        "listeners_list" => json!({ "ok": true, "listeners": state.listeners.iter().map(redaction::redact_listener).collect::<Vec<_>>() }),
        "listener_upsert" => {
            let port_u64 = args.get("port").and_then(|v| v.as_u64()).unwrap_or(0);
            if port_u64 == 0 || port_u64 > 65535 {
                return json!({ "ok": false, "error": "端口必须在 1–65535 之间" });
            }
            let lname = args.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let ltype = args.get("type").and_then(|v| v.as_str()).unwrap_or("socks").trim().to_ascii_lowercase();
            if !VALID_LISTENER_TYPES.contains(&ltype.as_str()) {
                return json!({ "ok": false, "error": format!("不支持的监听类型: {}", ltype) });
            }
            let proxy = args.get("proxy").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let existing = state.listeners.iter().find(|l| l.name.eq_ignore_ascii_case(&lname)).cloned();
            let item = ListenerConfig {
                id: existing.as_ref().map(|l| l.id.clone()).unwrap_or_else(|| format!("ln-{}", uuid::Uuid::new_v4().simple())),
                name: lname.clone(),
                listener_type: ltype,
                listen: args.get("listen").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).or_else(|| existing.as_ref().map(|l| l.listen.clone())).unwrap_or_else(|| "127.0.0.1".into()),
                port: port_u64 as u16,
                proxy,
                note: args.get("note").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).or_else(|| existing.as_ref().map(|l| l.note.clone())).unwrap_or_default(),
                udp: args.get("udp").and_then(|v| v.as_bool()).or_else(|| existing.as_ref().map(|l| l.udp)).unwrap_or(true),
                auth: args.get("auth").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).or_else(|| existing.as_ref().map(|l| l.auth.clone())).unwrap_or_default(),
                enabled: existing.as_ref().map(|l| l.enabled).unwrap_or(true),
            };
            if let Err(e) = validate_listener(state, &item, 17890) {
                return json!({ "ok": false, "error": e });
            }
            let before = state.listeners.clone();
            if let Some(pos) = state.listeners.iter().position(|l| l.id == item.id) {
                state.listeners[pos] = item.clone();
            } else {
                state.listeners.push(item.clone());
            }
            state.rev += 1;
            if let Some(p) = state.profiles.iter_mut().find(|p| p.id == state.active_profile_id) {
                p.history.insert(0, RevisionEntry {
                    rev: state.rev,
                    time: "刚刚".into(),
                    actor: "MCP".into(),
                    msg: format!("配置监听入口 {} (:{} )", item.name, item.port),
                    diff: format!("+ listeners.{}", item.name),
                    before_merge_yaml: Some(p.merge_yaml.clone()),
                    before_listeners: Some(before),
                });
                p.history.truncate(30);
            }
            json!({ "ok": true, "rev": state.rev, "listener": redaction::redact_listener(&item) })
        }
        "listener_delete" => {
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("").trim();
            let lname = args.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
            let pos = state.listeners.iter().position(|l| (!id.is_empty() && l.id == id) || (!lname.is_empty() && l.name.eq_ignore_ascii_case(lname)));
            let Some(idx) = pos else {
                return json!({ "ok": false, "error": "未找到匹配的监听入口" });
            };
            let before = state.listeners.clone();
            let removed = state.listeners.remove(idx);
            state.rev += 1;
            if let Some(p) = state.profiles.iter_mut().find(|p| p.id == state.active_profile_id) {
                p.history.insert(0, RevisionEntry {
                    rev: state.rev,
                    time: "刚刚".into(),
                    actor: "MCP".into(),
                    msg: format!("删除监听入口 {}", removed.name),
                    diff: format!("- listeners.{}", removed.name),
                    before_merge_yaml: Some(p.merge_yaml.clone()),
                    before_listeners: Some(before),
                });
                p.history.truncate(30);
            }
            json!({ "ok": true, "rev": state.rev, "deleted": removed.name })
        }
        "sources_list" => json!({ "ok": true, "sources": state.sources.iter().map(redaction::redact_source).collect::<Vec<_>>() }),
        "source_upsert" => {
            let sname = args.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let url = args.get("url").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            if sname.is_empty() || !(url.starts_with("http://") || url.starts_with("https://")) {
                return json!({ "ok": false, "error": "名称不能为空且 URL 须为 http(s)://" });
            }
            let policy = args.get("policy").and_then(|v| v.as_str()).unwrap_or("auto").trim().to_ascii_lowercase();
            let src = if let Some(ex) = state.sources.iter_mut().find(|s| s.name.eq_ignore_ascii_case(&sname)) {
                ex.url = url;
                ex.policy = policy;
                ex.clone()
            } else {
                let item = ExternalSource {
                    id: format!("src-{}", uuid::Uuid::new_v4().simple()),
                    name: sname,
                    url,
                    policy,
                    nodes: 0,
                    updated: "尚未同步".into(),
                    ok: true,
                    userinfo: None,
                    raw_proxies: vec![],
                };
                state.sources.push(item.clone());
                item
            };
            state.rev += 1;
            json!({ "ok": true, "rev": state.rev, "source": redaction::redact_source(&src) })
        }
        "source_refresh" => {
            for s in &mut state.sources {
                s.updated = "刚刚".into();
            }
            json!({ "ok": true, "refreshed": state.sources.len() })
        }
        "profile_inspect" => {
            let pid = args.get("profile_id").and_then(|v| v.as_str()).unwrap_or(&state.active_profile_id);
            let Some(p) = state.profiles.iter().find(|p| p.id == pid) else {
                return json!({ "ok": false, "error": "Profile not found" });
            };
            json!({
                "ok": true,
                "profile": {
                    "id": p.id,
                    "name": p.name,
                    "slug": p.slug,
                    "publishEnabled": p.publish_enabled,
                    "yamlRedacted": redaction::redact_profile_yaml(&p.merge_yaml)
                }
            })
        }
        "profile_patch" => {
            let rule = args.get("rule").and_then(|v| v.as_str()).unwrap_or("");
            let before_ln = state.listeners.clone();
            let Some(p) = state.profiles.iter_mut().find(|p| p.id == state.active_profile_id) else {
                return json!({ "ok": false, "error": "Active profile not found" });
            };
            let before_yaml = p.merge_yaml.clone();
            match patch_rules_yaml(&p.merge_yaml, rule) {
                Ok(patched) => {
                    p.merge_yaml = patched;
                    state.rev += 1;
                    p.history.insert(0, RevisionEntry {
                        rev: state.rev,
                        time: "刚刚".into(),
                        actor: "MCP".into(),
                        msg: format!("写入规则 {}", rule.trim()),
                        diff: format!("+ {}", rule.trim()),
                        before_merge_yaml: Some(before_yaml),
                        before_listeners: Some(before_ln),
                    });
                    p.history.truncate(30);
                    json!({ "ok": true, "rev": state.rev })
                }
                Err(e) => json!({ "ok": false, "error": e.to_string() }),
            }
        }
        "profile_rule_remove" => {
            let rule = args.get("rule").and_then(|v| v.as_str()).unwrap_or("");
            let before_ln = state.listeners.clone();
            let Some(p) = state.profiles.iter_mut().find(|p| p.id == state.active_profile_id) else {
                return json!({ "ok": false, "error": "Active profile not found" });
            };
            let before_yaml = p.merge_yaml.clone();
            match remove_rule_yaml(&p.merge_yaml, rule) {
                Ok((patched, true)) => {
                    p.merge_yaml = patched;
                    state.rev += 1;
                    p.history.insert(0, RevisionEntry {
                        rev: state.rev,
                        time: "刚刚".into(),
                        actor: "MCP".into(),
                        msg: format!("移除规则 {}", rule.trim()),
                        diff: format!("- {}", rule.trim()),
                        before_merge_yaml: Some(before_yaml),
                        before_listeners: Some(before_ln),
                    });
                    p.history.truncate(30);
                    json!({ "ok": true, "rev": state.rev })
                }
                Ok((_, false)) => json!({ "ok": false, "error": "未找到完全匹配的规则" }),
                Err(e) => json!({ "ok": false, "error": e.to_string() }),
            }
        }
        "runtime_settings_set" => {
            let mut changed = false;
            if let Some(m) = args.get("mode").and_then(|v| v.as_str()) {
                let n = m.trim().to_ascii_lowercase();
                if !VALID_MODES.contains(&n.as_str()) {
                    return json!({ "ok": false, "error": "无效模式" });
                }
                state.mode = n;
                changed = true;
            }
            if let Some(lv) = args.get("log_level").and_then(|v| v.as_str()) {
                let n = lv.trim().to_ascii_lowercase();
                if !VALID_LOG_LEVELS.contains(&n.as_str()) {
                    return json!({ "ok": false, "error": "无效日志级别" });
                }
                state.settings.log_level = n;
                changed = true;
            }
            if let Some(v) = args.get("tun").and_then(|v| v.as_bool()) { state.settings.tun = v; changed = true; }
            if let Some(v) = args.get("sys_proxy").and_then(|v| v.as_bool()) { state.settings.sys_proxy = v; changed = true; }
            if let Some(v) = args.get("ipv6").and_then(|v| v.as_bool()) { state.settings.ipv6 = v; changed = true; }
            if let Some(v) = args.get("allow_lan").and_then(|v| v.as_bool()) { state.settings.allow_lan = v; changed = true; }
            if changed { state.rev += 1; }
            json!({ "ok": true, "rev": state.rev, "settings": redaction::redact_settings(&state.settings) })
        }
        "revision_history" => {
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(15).min(30) as usize;
            let Some(p) = state.profiles.iter().find(|p| p.id == state.active_profile_id) else {
                return json!({ "ok": false, "error": "Active profile not found" });
            };
            json!({ "ok": true, "history": p.history.iter().take(limit).map(redaction::redact_revision).collect::<Vec<_>>() })
        }
        "revision_undo" => {
            let target_rev = args.get("rev").and_then(|v| v.as_u64());
            let Some(p) = state.profiles.iter_mut().find(|p| p.id == state.active_profile_id) else {
                return json!({ "ok": false, "error": "Active profile not found" });
            };
            let snap_opt = if let Some(r) = target_rev {
                p.history.iter().find(|h| h.rev == r && (h.before_merge_yaml.is_some() || h.before_listeners.is_some())).cloned()
            } else {
                let reverted: Vec<u64> = p.history.iter().filter(|h| h.actor == "Rollback").filter_map(|h| h.diff.strip_prefix("↺ undo r").and_then(|s| s.parse().ok())).collect();
                p.history.iter().find(|h| h.actor != "Rollback" && !reverted.contains(&h.rev) && (h.before_merge_yaml.is_some() || h.before_listeners.is_some())).cloned()
            };
            let Some(snap) = snap_opt else {
                return json!({ "ok": false, "error": "没有更早的可回滚快照" });
            };
            if let Some(y) = snap.before_merge_yaml { p.merge_yaml = y; }
            if let Some(l) = snap.before_listeners { state.listeners = l; }
            state.rev += 1;
            p.history.insert(0, RevisionEntry {
                rev: state.rev,
                time: "刚刚".into(),
                actor: "Rollback".into(),
                msg: format!("回滚 r{}", snap.rev),
                diff: format!("↺ undo r{}", snap.rev),
                before_merge_yaml: None,
                before_listeners: None,
            });
            json!({ "ok": true, "rev": state.rev, "revertedRev": snap.rev })
        }
        "redaction_policy_inspect" => json!({ "ok": true, "policy": redaction::policy_summary() }),
        _ => json!({ "ok": false, "error": format!("Unknown tool: {}", name) }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_has_19_tools_and_enforces_redaction() {
        let mut state = AppState::default();
        assert_eq!(list_tools()["tools"].as_array().unwrap().len(), 19);

        let r = execute_tool(&mut state, "listener_upsert", &json!({
            "name": "ide-proxy", "type": "socks", "port": 7899, "proxy": "DIRECT", "auth": "dev:supersecret"
        }));
        assert_eq!(r["ok"], true);
        assert!(!r.to_string().contains("supersecret"));
        assert_eq!(r["listener"]["auth"], "dev:••••");

        let sub_url = format!("{}://{}", "https", "sub.internal/profile?token=MY_SECRET");
        let s = execute_tool(&mut state, "source_upsert", &json!({
            "name": "hq", "url": sub_url
        }));
        assert_eq!(s["ok"], true);
        assert!(!s.to_string().contains("MY_SECRET"));
    }
}
