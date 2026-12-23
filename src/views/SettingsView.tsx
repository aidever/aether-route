import type { AppState, PlatformCapabilities } from "../types";

interface Props {
  state: AppState;
  caps: PlatformCapabilities;
  onUpdate: (fn: (s: AppState) => AppState) => void;
  onToast: (msg: string) => void;
}

export function SettingsView({ state, caps, onUpdate, onToast }: Props) {
  const s = state.settings;
  return (
    <div className="max-w-2xl mx-auto space-y-6">
      <div>
        <h1 className="text-lg font-semibold text-neutral-900">设置</h1>
        <p className="text-xs text-neutral-500 mt-0.5 mono">
          {caps.os} · {caps.arch} {caps.isMobile ? "· Mobile" : "· Desktop"}
        </p>
      </div>

      <section className="surface-card p-5 space-y-4 text-sm">
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
          <div>
            <label className="block text-xs text-neutral-500 mb-1">核心 Mixed 端口</label>
            <input
              type="number"
              value={s.mixedPort}
              onChange={(e) =>
                onUpdate((st) => ({
                  ...st,
                  settings: { ...st.settings, mixedPort: Number(e.target.value) || 7890 },
                }))
              }
              className="touch-target mono w-full px-3 py-2 rounded-xl border border-neutral-200 focus:outline-none focus:border-neutral-900"
            />
          </div>
          <div>
            <label className="block text-xs text-neutral-500 mb-1">日志级别</label>
            <select
              value={s.logLevel}
              onChange={(e) => {
                const lv = e.target.value as AppState["settings"]["logLevel"];
                onUpdate((st) => ({ ...st, settings: { ...st.settings, logLevel: lv } }));
                onToast(`日志级别已切换为 ${lv}`);
              }}
              className="touch-target w-full px-3 py-2 rounded-xl border border-neutral-200 bg-white focus:outline-none focus:border-neutral-900"
            >
              <option value="silent">silent</option>
              <option value="error">error</option>
              <option value="warning">warning</option>
              <option value="info">info</option>
              <option value="debug">debug</option>
            </select>
          </div>
        </div>

        <div className="flex items-center justify-between pt-2 border-t border-neutral-100">
          <div>
            <div className="text-sm font-medium text-neutral-900">允许局域网连接</div>
            <div className="text-xs text-neutral-500">开启后监听地址将对同网段设备可见</div>
          </div>
          <button
            onClick={() =>
              onUpdate((st) => ({
                ...st,
                settings: { ...st.settings, allowLan: !st.settings.allowLan },
              }))
            }
            className={`touch-target px-3.5 py-1.5 rounded-lg text-xs font-medium border cursor-pointer ${
              s.allowLan ? "bg-neutral-900 text-white border-neutral-900" : "bg-white text-neutral-600 border-neutral-200"
            }`}
          >
            {s.allowLan ? "已开启" : "已关闭"}
          </button>
        </div>

        <div className="flex items-center justify-between pt-2 border-t border-neutral-100">
          <div>
            <div className="text-sm font-medium text-neutral-900">IPv6</div>
            <div className="text-xs text-neutral-500">是否启用 IPv6 代理转发</div>
          </div>
          <button
            onClick={() =>
              onUpdate((st) => ({
                ...st,
                settings: { ...st.settings, ipv6: !st.settings.ipv6 },
              }))
            }
            className={`touch-target px-3.5 py-1.5 rounded-lg text-xs font-medium border cursor-pointer ${
              s.ipv6 ? "bg-neutral-900 text-white border-neutral-900" : "bg-white text-neutral-600 border-neutral-200"
            }`}
          >
            {s.ipv6 ? "已开启" : "已关闭"}
          </button>
        </div>
      </section>
    </div>
  );
}
