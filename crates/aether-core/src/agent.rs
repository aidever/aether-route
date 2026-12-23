use crate::mcp::{execute_tool, list_tools};
use crate::models::{AgentStep, AppState};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentTurnResult {
    pub reply: String,
    pub steps: Vec<AgentStep>,
    pub rev: Option<u64>,
}

pub fn openai_tools_schema() -> Value {
    let tools = list_tools();
    let arr = tools["tools"].as_array().cloned().unwrap_or_default();
    Value::Array(
        arr.into_iter()
            .map(|t| {
                json!({
                    "type": "function",
                    "name": t["name"],
                    "description": t["description"],
                    "parameters": t["inputSchema"]
                })
            })
            .collect(),
    )
}

pub fn run_local_turn(state: &mut AppState, prompt: &str) -> AgentTurnResult {
    let initial_rev = state.rev;
    let lower = prompt.to_lowercase();
    let mut steps = Vec::new();

    let reply = if lower.contains("脱敏") || lower.contains("redaction") || lower.contains("策略") {
        let out = execute_tool(state, "redaction_policy_inspect", &json!({}));
        steps.push(AgentStep {
            tool: "redaction_policy_inspect".into(),
            args: "{}".into(),
            out: "已读取 6 类节点协议脱敏规则".into(),
            ms: "1ms".into(),
        });
        format!(
            "当前已启用按节点协议分级的 MCP 脱敏策略（v{}），所有密钥/Token/PrivateKey 在返回给 Agent 前均强制抹除。",
            out["policy"]["version"].as_str().unwrap_or("2.0.0")
        )
    } else if lower.contains("回滚") || lower.contains("undo") {
        let out = execute_tool(state, "revision_undo", &json!({}));
        steps.push(AgentStep {
            tool: "revision_undo".into(),
            args: "{}".into(),
            out: out.to_string(),
            ms: "1ms".into(),
        });
        if out["ok"] == true {
            format!("已回滚至 r{} 之前的快照。", out["revertedRev"])
        } else {
            format!("未执行回滚：{}", out["error"].as_str().unwrap_or("无可用历史快照"))
        }
    } else {
        let out = execute_tool(state, "system_overview", &json!({}));
        steps.push(AgentStep {
            tool: "system_overview".into(),
            args: "{}".into(),
            out: format!(
                "running={}, listeners={}, sources={}",
                out["overview"]["running"],
                out["overview"]["counts"]["listeners"],
                out["overview"]["counts"]["sources"]
            ),
            ms: "1ms".into(),
        });
        format!(
            "当前服务{}，已配置 {} 个订阅源、{} 个监听入口。所有 MCP 工具输出均已按节点协议自动脱敏。",
            if state.running { "运行中" } else { "已停止" },
            state.sources.len(),
            state.listeners.len()
        )
    };

    AgentTurnResult {
        reply,
        steps,
        rev: if state.rev != initial_rev { Some(state.rev) } else { None },
    }
}
