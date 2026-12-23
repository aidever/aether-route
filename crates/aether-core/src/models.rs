use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GlobalSettings {
    pub sys_proxy: bool,
    pub tun: bool,
    pub bind_address: String,
    pub mixed_port: u16,
    pub allow_lan: bool,
    pub external_controller: String,
    pub secret: String,
    pub log_level: String,
    pub ipv6: bool,
    pub dns_enhanced_mode: String,
    pub dns_listen: String,
    pub mcp_enabled: bool,
    pub mcp_endpoint: String,
    pub mcp_token: String,
    pub subscription_token: String,
}

impl Default for GlobalSettings {
    fn default() -> Self {
        Self {
            sys_proxy: false,
            tun: false,
            bind_address: "127.0.0.1".into(),
            mixed_port: 7890,
            allow_lan: false,
            external_controller: "127.0.0.1:9090".into(),
            secret: String::new(),
            log_level: "info".into(),
            ipv6: false,
            dns_enhanced_mode: "fake-ip".into(),
            dns_listen: "0.0.0.0:1053".into(),
            mcp_enabled: true,
            mcp_endpoint: "http://127.0.0.1:17890/mcp".into(),
            mcp_token: String::new(),
            subscription_token: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ListenerConfig {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub listener_type: String,
    pub listen: String,
    pub port: u16,
    pub proxy: String,
    pub note: String,
    pub udp: bool,
    pub auth: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalSource {
    pub id: String,
    pub name: String,
    pub url: String,
    pub policy: String,
    pub nodes: u32,
    pub updated: String,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub userinfo: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub raw_proxies: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevisionEntry {
    pub rev: u64,
    pub time: String,
    pub actor: String,
    pub msg: String,
    pub diff: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_merge_yaml: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_listeners: Option<Vec<ListenerConfig>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub desc: String,
    pub merge_yaml: String,
    pub publish_enabled: bool,
    pub history: Vec<RevisionEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyNode {
    pub name: String,
    pub proto: String,
    pub ms: u32,
    pub udp: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyGroup {
    pub name: String,
    #[serde(rename = "type")]
    pub group_type: String,
    pub selected: String,
    pub nodes: Vec<ProxyNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionFlow {
    pub id: String,
    pub app: String,
    pub host: String,
    pub proto: String,
    pub dst_ip: String,
    pub exit: String,
    pub exit_ip: String,
    pub rule: String,
    pub latency_ms: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub time: String,
    pub level: String,
    pub msg: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStep {
    pub tool: String,
    pub args: String,
    pub out: String,
    pub ms: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMessage {
    pub role: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<AgentStep>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AgentConfig {
    pub api_base_url: String,
    pub api_key: String,
    pub api_model: String,
    pub messages: Vec<AgentMessage>,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            api_base_url: "https://api.openai.com/v1/responses".into(),
            api_key: String::new(),
            api_model: "gpt-5.3-codex".into(),
            messages: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppState {
    pub running: bool,
    pub mode: String,
    pub active_profile_id: String,
    pub rev: u64,
    pub settings: GlobalSettings,
    pub listeners: Vec<ListenerConfig>,
    pub sources: Vec<ExternalSource>,
    pub profiles: Vec<Profile>,
    pub proxy_groups: Vec<ProxyGroup>,
    pub flows: Vec<ConnectionFlow>,
    pub logs: Vec<LogEntry>,
    pub agent: AgentConfig,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            running: false,
            mode: "rule".into(),
            active_profile_id: "default".into(),
            rev: 0,
            settings: GlobalSettings::default(),
            listeners: vec![],
            sources: vec![],
            profiles: vec![Profile {
                id: "default".into(),
                name: "默认配置".into(),
                slug: "default".into(),
                desc: "空白起始配置，导入订阅或添加规则后生效。".into(),
                merge_yaml: "rules:\n  - MATCH,DIRECT\n".into(),
                publish_enabled: false,
                history: vec![],
            }],
            proxy_groups: vec![],
            flows: vec![],
            logs: vec![],
            agent: AgentConfig::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_has_zero_fake_data() {
        let s = AppState::default();
        assert!(!s.running);
        assert_eq!(s.rev, 0);
        assert!(s.listeners.is_empty());
        assert!(s.sources.is_empty());
        assert!(s.proxy_groups.is_empty());
        assert!(s.flows.is_empty());
        assert!(s.logs.is_empty());
        assert!(s.agent.messages.is_empty());
        assert!(s.settings.secret.is_empty());
        assert!(s.settings.mcp_token.is_empty());
        assert!(s.settings.subscription_token.is_empty());
        assert!(!s.profiles[0].publish_enabled);
    }
}
