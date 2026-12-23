import { useState } from "react";
import { Send, ShieldCheck, SlidersHorizontal, X } from "lucide-react";
import type { AppState } from "../types";
import { sendAgentPrompt } from "../api/client";

interface Props {
  state: AppState;
  onUpdate: (fn: (s: AppState) => AppState) => void;
  onReplace: (next: AppState) => void;
  onToast: (msg: string) => void;
}

const REDACTION_ROWS = [
  { proto: "WireGuard / WG", redact: "private-key, preshared-key", mask: "public-key (指纹), server" },
  { proto: "VMess / VLESS", redact: "short-id, WS Authorization", mask: "uuid (后4位), public-key, server" },
  { proto: "Shadowsocks", redact: "password, plugin-opts 密钥", mask: "server" },
  { proto: "Trojan", redact: "password, WS Authorization", mask: "server" },
  { proto: "Hysteria2 / TUIC", redact: "password, obfs-password, token", mask: "uuid (后4位), server" },
  { proto: "HTTP / SOCKS5", redact: "password", mask: "username (后2位), server" },
];

export function AgentView({ state, onUpdate, onReplace, onToast }: Props) {
  const [input, setInput] = useState("");
  const [sending, setSending] = useState(false);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [policyOpen, setPolicyOpen] = useState(false);

  const handleSend = async (e: React.FormEvent) => {
    e.preventDefault();
    const text = input.trim();
    if (!text || sending) return;
    setInput("");
    setSending(true);

    onUpdate((s) => ({
      ...s,
      agent: {
        ...s.agent,
        messages: [...s.agent.messages, { role: "user", text }],
      },
    }));

    const res = await sendAgentPrompt(text);
    setSending(false);
    if (res?.state) {
      onReplace({
        ...res.state,
        agent: {
          ...res.state.agent,
          messages: [
            ...state.agent.messages,
            { role: "user", text },
            { role: "assistant", text: res.reply, steps: res.steps },
          ],
        },
      });
    } else {
      onUpdate((s) => ({
        ...s,
        agent: {
          ...s.agent,
          messages: [
            ...s.agent.messages,
            {
              role: "assistant",
              text: `当前为离线预览模式。后端已就绪 19 个 MCP 工具，并按 6 类节点协议自动执行字段级脱敏。`,
            },
          ],
        },
      }));
    }
  };

  return (
    <div className="max-w-3xl mx-auto flex flex-col h-[calc(100vh-8.5rem)] lg:h-[calc(100vh-4.5rem)]">
      <div className="flex items-center justify-between pb-4">
        <div>
          <h1 className="text-lg font-semibold text-neutral-900">助手 · MCP</h1>
          <p className="text-xs text-neutral-500 mt-0.5">19 个受控运维工具 · 按节点协议分级脱敏</p>
        </div>
        <div className="flex items-center gap-2">
          <button
            onClick={() => setPolicyOpen(true)}
            className="touch-target px-3 py-2 rounded-xl border border-neutral-200 bg-white text-xs font-medium text-neutral-700 hover:bg-neutral-50 inline-flex items-center gap-1.5 cursor-pointer"
          >
            <ShieldCheck className="w-3.5 h-3.5" />
            脱敏规则
          </button>
          <button
            onClick={() => setDrawerOpen(true)}
            className="touch-target px-3 py-2 rounded-xl border border-neutral-200 bg-white text-xs font-medium text-neutral-700 hover:bg-neutral-50 inline-flex items-center gap-1.5 cursor-pointer"
          >
            <SlidersHorizontal className="w-3.5 h-3.5" />
            接入配置
          </button>
        </div>
      </div>

      {/* Messages */}
      <div className="surface-card flex-1 overflow-y-auto p-5 space-y-4">
        {state.agent.messages.length === 0 ? (
          <div className="h-full flex flex-col items-center justify-center text-center space-y-2 py-12">
            <div className="text-sm font-medium text-neutral-900">直接描述你想排查或修改的路由</div>
            <p className="text-xs text-neutral-500 max-w-sm">
              例如：“查看当前脱敏策略”、“检查系统总览”或“回滚最近一次配置修改”。
            </p>
          </div>
        ) : (
          state.agent.messages.map((m, idx) => (
            <div key={idx} className={`flex ${m.role === "user" ? "justify-end" : "justify-start"}`}>
              <div
                className={`max-w-[85%] rounded-2xl px-4 py-2.5 text-sm leading-relaxed ${
                  m.role === "user"
                    ? "bg-neutral-900 text-white"
                    : "bg-neutral-100 text-neutral-900"
                }`}
              >
                <div>{m.text}</div>
                {m.steps && m.steps.length > 0 && (
                  <div className="mt-2 pt-2 border-t border-neutral-200/70 space-y-1">
                    {m.steps.map((st, i) => (
                      <div key={i} className="mono text-[11px] text-neutral-500">
                        {st.tool} ({st.ms}) → {st.out}
                      </div>
                    ))}
                  </div>
                )}
              </div>
            </div>
          ))
        )}
      </div>

      {/* Input */}
      <form onSubmit={handleSend} className="pt-3 flex gap-2">
        <input
          value={input}
          onChange={(e) => setInput(e.target.value)}
          placeholder="输入指令…"
          className="touch-target flex-1 px-4 py-2.5 rounded-xl border border-neutral-200 bg-white text-sm focus:outline-none focus:border-neutral-900"
        />
        <button
          type="submit"
          disabled={sending || !input.trim()}
          className="touch-target px-4 rounded-xl bg-neutral-900 text-white inline-flex items-center justify-center disabled:opacity-40 cursor-pointer"
          aria-label="发送"
        >
          <Send className="w-4 h-4" />
        </button>
      </form>

      {/* Redaction Policy Modal */}
      {policyOpen && (
        <div className="fixed inset-0 z-50 bg-black/30 flex items-end sm:items-center justify-center p-0 sm:p-4" onClick={() => setPolicyOpen(false)}>
          <div
            onClick={(e) => e.stopPropagation()}
            className="sheet-up w-full sm:max-w-lg bg-white rounded-t-2xl sm:rounded-2xl border border-neutral-200 p-6 space-y-4 pb-safe max-h-[85vh] overflow-y-auto"
          >
            <div className="flex items-center justify-between">
              <h2 className="text-base font-semibold text-neutral-900">按节点类型的 MCP 脱敏规则</h2>
              <button onClick={() => setPolicyOpen(false)} className="p-1 text-neutral-400 hover:text-neutral-700 cursor-pointer">
                <X className="w-4 h-4" />
              </button>
            </div>
            <p className="text-xs text-neutral-500">
              所有返回给 Agent / 外部 MCP 客户端的数据都会经过 Rust 后端字段级脱敏，私钥、密码与订阅 Token 绝不出机。
            </p>
            <div className="divide-y divide-neutral-100 border border-neutral-200 rounded-xl">
              {REDACTION_ROWS.map((row) => (
                <div key={row.proto} className="p-3 space-y-1">
                  <div className="text-xs font-semibold text-neutral-900">{row.proto}</div>
                  <div className="text-[11px] text-neutral-600">全量抹除：<span className="mono">{row.redact}</span></div>
                  <div className="text-[11px] text-neutral-500">部分掩码：<span className="mono">{row.mask}</span></div>
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {/* Agent Config Slide-Over Drawer */}
      {drawerOpen && (
        <div className="fixed inset-0 z-50 bg-black/30 flex justify-end" onClick={() => setDrawerOpen(false)}>
          <div
            onClick={(e) => e.stopPropagation()}
            className="w-full max-w-sm bg-white h-full border-l border-neutral-200 p-6 flex flex-col justify-between"
          >
            <div className="space-y-4">
              <div className="flex items-center justify-between">
                <h2 className="text-base font-semibold text-neutral-900">Agent 与 MCP 接入</h2>
                <button onClick={() => setDrawerOpen(false)} className="p-1 text-neutral-400 hover:text-neutral-700 cursor-pointer">
                  <X className="w-4 h-4" />
                </button>
              </div>
              <div className="space-y-3 text-sm">
                <div>
                  <label className="block text-xs text-neutral-500 mb-1">MCP Endpoint</label>
                  <input
                    readOnly
                    value={state.settings.mcpEndpoint}
                    className="touch-target mono w-full px-3 py-2 rounded-xl border border-neutral-200 bg-neutral-50 text-xs text-neutral-600"
                  />
                </div>
                <div>
                  <label className="block text-xs text-neutral-500 mb-1">Responses API Base URL</label>
                  <input
                    value={state.agent.apiBaseUrl}
                    onChange={(e) =>
                      onUpdate((s) => ({ ...s, agent: { ...s.agent, apiBaseUrl: e.target.value } }))
                    }
                    placeholder="https://api.openai.com/v1/responses"
                    className="touch-target w-full px-3 py-2 rounded-xl border border-neutral-200 text-xs"
                  />
                </div>
                <div>
                  <label className="block text-xs text-neutral-500 mb-1">API Key</label>
                  <input
                    type="password"
                    value={state.agent.apiKey}
                    onChange={(e) =>
                      onUpdate((s) => ({ ...s, agent: { ...s.agent, apiKey: e.target.value } }))
                    }
                    placeholder="sk-..."
                    className="touch-target mono w-full px-3 py-2 rounded-xl border border-neutral-200 text-xs"
                  />
                </div>
                <div>
                  <label className="block text-xs text-neutral-500 mb-1">模型</label>
                  <input
                    value={state.agent.apiModel}
                    onChange={(e) =>
                      onUpdate((s) => ({ ...s, agent: { ...s.agent, apiModel: e.target.value } }))
                    }
                    className="touch-target mono w-full px-3 py-2 rounded-xl border border-neutral-200 text-xs"
                  />
                </div>
              </div>
            </div>
            <button
              onClick={() => {
                setDrawerOpen(false);
                onToast("已保存接入配置");
              }}
              className="touch-target w-full py-2.5 rounded-xl bg-neutral-900 text-white text-xs font-medium cursor-pointer"
            >
              完成
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
