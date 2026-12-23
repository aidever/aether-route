import { useState } from "react";
import { Plus, Trash2 } from "lucide-react";
import type { AppState, PlatformCapabilities } from "../types";

interface Props {
  state: AppState;
  caps: PlatformCapabilities;
  onUpdate: (fn: (s: AppState) => AppState) => void;
  onToast: (msg: string) => void;
}

export function ProfilesView({ state, caps, onUpdate, onToast }: Props) {
  const [urlInput, setUrlInput] = useState("");
  const [nameInput, setNameInput] = useState("");
  const prof = state.profiles.find((p) => p.id === state.activeProfileId) || state.profiles[0];

  const handleAddSource = (e: React.FormEvent) => {
    e.preventDefault();
    const u = urlInput.trim();
    if (!u.startsWith("http://") && !u.startsWith("https://")) {
      onToast("订阅链接须以 http:// 或 https:// 开头");
      return;
    }
    const name = nameInput.trim() || "外部订阅";
    onUpdate((s) => ({
      ...s,
      rev: s.rev + 1,
      sources: [
        ...s.sources,
        {
          id: `src-${Date.now()}`,
          name,
          url: u,
          policy: "auto",
          nodes: 0,
          updated: "已添加",
          ok: true,
        },
      ],
    }));
    setNameInput("");
    setUrlInput("");
    onToast(`已添加订阅「${name}」`);
  };

  return (
    <div className="max-w-3xl mx-auto space-y-6">
      <h1 className="text-lg font-semibold text-neutral-900">配置与订阅</h1>

      {/* Upstream Subscriptions */}
      <section className="surface-card p-5 space-y-4">
        <div>
          <h2 className="text-sm font-semibold text-neutral-900">上游订阅源</h2>
          <p className="text-xs text-neutral-500 mt-0.5">添加企业 VPN 或标准 Clash YAML 订阅链接。</p>
        </div>

        <form onSubmit={handleAddSource} className="grid grid-cols-1 sm:grid-cols-12 gap-2.5">
          <input
            value={nameInput}
            onChange={(e) => setNameInput(e.target.value)}
            placeholder="名称（可选）"
            className="touch-target sm:col-span-3 px-3 py-2 rounded-xl border border-neutral-200 text-sm focus:outline-none focus:border-neutral-900"
          />
          <input
            type="url"
            value={urlInput}
            onChange={(e) => setUrlInput(e.target.value)}
            placeholder="https://..."
            className="touch-target sm:col-span-7 px-3 py-2 rounded-xl border border-neutral-200 text-sm focus:outline-none focus:border-neutral-900"
          />
          <button
            type="submit"
            className="touch-target sm:col-span-2 inline-flex items-center justify-center gap-1 rounded-xl bg-neutral-900 text-white text-xs font-medium hover:bg-neutral-800 cursor-pointer"
          >
            <Plus className="w-4 h-4" />
            添加
          </button>
        </form>

        {state.sources.length > 0 && (
          <div className="divide-y divide-neutral-100 border-t border-neutral-100 pt-2">
            {state.sources.map((src) => (
              <div key={src.id} className="py-3 flex items-center justify-between gap-3">
                <div className="min-w-0">
                  <div className="text-sm font-medium text-neutral-900 truncate">{src.name}</div>
                  <div className="text-xs text-neutral-400 truncate mono">{src.updated}</div>
                </div>
                <button
                  onClick={() => {
                    onUpdate((s) => ({
                      ...s,
                      rev: s.rev + 1,
                      sources: s.sources.filter((x) => x.id !== src.id),
                    }));
                    onToast(`已移除「${src.name}」`);
                  }}
                  className="touch-target p-2 rounded-lg text-neutral-400 hover:text-red-600 cursor-pointer"
                  aria-label="删除订阅"
                >
                  <Trash2 className="w-4 h-4" />
                </button>
              </div>
            ))}
          </div>
        )}
      </section>

      {/* Active Profile Rules */}
      {prof && (
        <section className="surface-card p-5 space-y-4">
          <div className="flex items-center justify-between">
            <div>
              <h2 className="text-sm font-semibold text-neutral-900">{prof.name}</h2>
              <p className="text-xs text-neutral-500 mt-0.5">{prof.desc}</p>
            </div>
            <span className="mono text-xs text-neutral-400">slug: {prof.slug}</span>
          </div>

          {/* Outbound Subscription Publishing — Desktop/Headless ONLY (never on Mobile) */}
          {caps.supportsOutboundSubscription && (
            <div className="p-3.5 rounded-xl bg-neutral-50 border border-neutral-200/80 flex items-center justify-between gap-4">
              <div>
                <div className="text-xs font-medium text-neutral-900">作为内网订阅源对外发布</div>
                <div className="text-[11px] text-neutral-500 mt-0.5">
                  仅桌面端 / 服务端可用，自动剥离本机端口与密钥。
                </div>
              </div>
              <button
                onClick={() => {
                  onUpdate((s) => ({
                    ...s,
                    rev: s.rev + 1,
                    profiles: s.profiles.map((x) =>
                      x.id === prof.id ? { ...x, publishEnabled: !x.publishEnabled } : x
                    ),
                  }));
                  onToast(prof.publishEnabled ? "已关闭对外订阅发布" : "已开启对外订阅发布");
                }}
                className={`touch-target px-3.5 py-1.5 rounded-lg text-xs font-medium border transition cursor-pointer shrink-0 ${
                  prof.publishEnabled
                    ? "bg-neutral-900 text-white border-neutral-900"
                    : "bg-white text-neutral-600 border-neutral-200"
                }`}
              >
                {prof.publishEnabled ? "已开启" : "已关闭"}
              </button>
            </div>
          )}

          <div>
            <label className="block text-xs font-medium text-neutral-600 mb-1.5">自定义分流规则 (YAML)</label>
            <textarea
              value={prof.mergeYaml}
              onChange={(e) =>
                onUpdate((s) => ({
                  ...s,
                  profiles: s.profiles.map((x) =>
                    x.id === prof.id ? { ...x, mergeYaml: e.target.value } : x
                  ),
                }))
              }
              rows={7}
              className="mono w-full p-3.5 rounded-xl border border-neutral-200 bg-neutral-50/50 text-xs text-neutral-800 focus:outline-none focus:border-neutral-900"
            />
          </div>
        </section>
      )}
    </div>
  );
}
