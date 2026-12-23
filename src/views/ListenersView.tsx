import { useState } from "react";
import { Copy, Plus, Trash2, X } from "lucide-react";
import type { AppState, ListenerConfig } from "../types";

interface Props {
  state: AppState;
  onUpdate: (fn: (s: AppState) => AppState) => void;
  onToast: (msg: string) => void;
}

export function ListenersView({ state, onUpdate, onToast }: Props) {
  const [open, setOpen] = useState(false);
  const [name, setName] = useState("");
  const [type, setType] = useState<ListenerConfig["type"]>("socks");
  const [port, setPort] = useState("7895");
  const [proxy, setProxy] = useState("DIRECT");
  const [note, setNote] = useState("");

  const handleAdd = (e: React.FormEvent) => {
    e.preventDefault();
    const p = Number(port);
    if (!name.trim() || !Number.isInteger(p) || p < 1 || p > 65535) {
      onToast("请填写有效的入口名称与端口 (1–65535)");
      return;
    }
    if (p === state.settings.mixedPort || state.listeners.some((l) => l.port === p)) {
      onToast(`端口 ${p} 已被占用`);
      return;
    }
    const item: ListenerConfig = {
      id: `ln-${Date.now()}`,
      name: name.trim(),
      type,
      listen: "127.0.0.1",
      port: p,
      proxy: proxy.trim() || "DIRECT",
      note: note.trim(),
      udp: true,
      auth: "",
      enabled: true,
    };
    onUpdate((s) => ({ ...s, rev: s.rev + 1, listeners: [...s.listeners, item] }));
    setName("");
    setNote("");
    setOpen(false);
    onToast(`已新增监听入口 ${item.name} (:${item.port})`);
  };

  return (
    <div className="max-w-3xl mx-auto space-y-5">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-lg font-semibold text-neutral-900">本地监听入口</h1>
          <p className="text-xs text-neutral-500 mt-0.5">为特定应用（IDE / Docker / 终端）分配固定本地代理端口。</p>
        </div>
        <button
          onClick={() => setOpen(true)}
          className="touch-target inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-neutral-900 text-white text-xs font-medium hover:bg-neutral-800 transition cursor-pointer"
        >
          <Plus className="w-4 h-4" />
          新建入口
        </button>
      </div>

      {state.listeners.length === 0 ? (
        <div className="surface-card p-10 text-center space-y-2">
          <div className="text-sm font-medium text-neutral-900">尚未创建专属监听入口</div>
          <p className="text-xs text-neutral-500">默认情况下，所有流量通过核心端口 :{state.settings.mixedPort} 进入。</p>
        </div>
      ) : (
        <div className="surface-card divide-y divide-neutral-100">
          {state.listeners.map((ln) => (
            <div key={ln.id} className="p-4 sm:px-5 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <span className="text-sm font-medium text-neutral-900">{ln.name}</span>
                  <span className="mono text-xs text-neutral-500">
                    {ln.type} · {ln.listen}:{ln.port}
                  </span>
                </div>
                <div className="text-xs text-neutral-500 mt-0.5">
                  出口：{ln.proxy}
                  {ln.note ? ` · ${ln.note}` : ""}
                </div>
              </div>
              <div className="flex items-center gap-2">
                <button
                  onClick={() => {
                    const scheme = ln.type === "http" ? "http" : "socks5h";
                    void navigator.clipboard?.writeText(`ALL_PROXY=${scheme}://${ln.listen}:${ln.port}`);
                    onToast("已复制环境变量命令");
                  }}
                  className="touch-target px-3 py-1.5 rounded-lg border border-neutral-200 text-xs text-neutral-700 hover:bg-neutral-50 inline-flex items-center gap-1.5 cursor-pointer"
                >
                  <Copy className="w-3.5 h-3.5" />
                  复制变量
                </button>
                <button
                  onClick={() => {
                    onUpdate((s) => ({
                      ...s,
                      rev: s.rev + 1,
                      listeners: s.listeners.filter((x) => x.id !== ln.id),
                    }));
                    onToast(`已删除 ${ln.name}`);
                  }}
                  className="touch-target p-2 rounded-lg border border-neutral-200 text-neutral-500 hover:text-red-600 hover:border-red-200 cursor-pointer"
                  aria-label="删除"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          ))}
        </div>
      )}

      {open && (
        <div className="fixed inset-0 z-50 bg-black/30 flex items-end sm:items-center justify-center p-0 sm:p-4" onClick={() => setOpen(false)}>
          <form
            onClick={(e) => e.stopPropagation()}
            onSubmit={handleAdd}
            className="sheet-up w-full sm:max-w-md bg-white rounded-t-2xl sm:rounded-2xl border border-neutral-200 p-6 space-y-4 pb-safe"
          >
            <div className="flex items-center justify-between">
              <h2 className="text-base font-semibold text-neutral-900">新建监听入口</h2>
              <button type="button" onClick={() => setOpen(false)} className="p-1 text-neutral-400 hover:text-neutral-700 cursor-pointer">
                <X className="w-4 h-4" />
              </button>
            </div>
            <div className="space-y-3 text-sm">
              <div>
                <label className="block text-xs text-neutral-500 mb-1">名称</label>
                <input
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  placeholder="例如 ide-proxy"
                  className="touch-target w-full px-3 py-2 rounded-xl border border-neutral-200 focus:outline-none focus:border-neutral-900"
                />
              </div>
              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs text-neutral-500 mb-1">协议</label>
                  <select
                    value={type}
                    onChange={(e) => setType(e.target.value as ListenerConfig["type"])}
                    className="touch-target w-full px-3 py-2 rounded-xl border border-neutral-200 bg-white focus:outline-none focus:border-neutral-900"
                  >
                    <option value="socks">SOCKS5</option>
                    <option value="mixed">Mixed</option>
                    <option value="http">HTTP</option>
                  </select>
                </div>
                <div>
                  <label className="block text-xs text-neutral-500 mb-1">本地端口</label>
                  <input
                    type="number"
                    value={port}
                    onChange={(e) => setPort(e.target.value)}
                    className="touch-target mono w-full px-3 py-2 rounded-xl border border-neutral-200 focus:outline-none focus:border-neutral-900"
                  />
                </div>
              </div>
              <div>
                <label className="block text-xs text-neutral-500 mb-1">绑定出口策略组</label>
                <input
                  value={proxy}
                  onChange={(e) => setProxy(e.target.value)}
                  className="touch-target w-full px-3 py-2 rounded-xl border border-neutral-200 focus:outline-none focus:border-neutral-900"
                />
              </div>
              <div>
                <label className="block text-xs text-neutral-500 mb-1">备注（可选）</label>
                <input
                  value={note}
                  onChange={(e) => setNote(e.target.value)}
                  placeholder="用途说明"
                  className="touch-target w-full px-3 py-2 rounded-xl border border-neutral-200 focus:outline-none focus:border-neutral-900"
                />
              </div>
            </div>
            <div className="flex justify-end gap-2 pt-2">
              <button type="button" onClick={() => setOpen(false)} className="touch-target px-4 py-2 rounded-xl border border-neutral-200 text-xs font-medium text-neutral-600 cursor-pointer">
                取消
              </button>
              <button type="submit" className="touch-target px-5 py-2 rounded-xl bg-neutral-900 text-white text-xs font-medium hover:bg-neutral-800 cursor-pointer">
                保存
              </button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
}
