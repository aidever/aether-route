import { useState } from "react";
import { ArrowRight, Check, Loader2, Play, Plus, Shield, Square } from "lucide-react";
import {
  importSubscription,
  setRoutingMode,
  startKernel,
  stopKernel,
  toggleSystemProxy,
} from "../api/client";
import type { AppState, KernelStatus, NavView, PlatformCapabilities } from "../types";

interface Props {
  state: AppState;
  caps: PlatformCapabilities;
  kernel: KernelStatus | null;
  onUpdate: (fn: (s: AppState) => AppState) => void;
  onReplace: (s: AppState) => void;
  onKernelChange: (k: KernelStatus) => void;
  onNavigate: (v: NavView) => void;
  onToast: (msg: string) => void;
}

export function HomeView({
  state,
  caps,
  kernel,
  onUpdate,
  onReplace,
  onKernelChange,
  onNavigate,
  onToast,
}: Props) {
  const [subUrl, setSubUrl] = useState("");
  const [busy, setBusy] = useState(false);
  const [importing, setImporting] = useState(false);

  const activeProfile = state.profiles.find((p) => p.id === state.activeProfileId) || state.profiles[0];
  const enabledListeners = state.listeners.filter((l) => l.enabled).length;
  const totalNodes = state.proxyGroups.reduce((sum, g) => sum + g.nodes.length, 0);
  const isEmpty = state.sources.length === 0 && state.proxyGroups.length === 0 && state.listeners.length === 0;

  const handleToggleKernel = async () => {
    setBusy(true);
    try {
      const res = state.running ? await stopKernel() : await startKernel();
      onKernelChange(res.kernel);
      onReplace(res.state);
      onToast(
        res.kernel.running
          ? `Mihomo 已启动${res.kernel.version ? ` (${res.kernel.version})` : ""}`
          : "Mihomo 已停止"
      );
    } catch (err) {
      onToast(err instanceof Error ? err.message : "内核操作失败");
    } finally {
      setBusy(false);
    }
  };

  const handleModeChange = async (mode: AppState["mode"], label: string) => {
    try {
      const next = await setRoutingMode(mode);
      onReplace(next);
      onToast(`已切换为${label}模式`);
    } catch (err) {
      onToast(err instanceof Error ? err.message : "模式切换失败");
    }
  };

  const handleSysProxy = async () => {
    const nextEnable = !state.settings.sysProxy;
    try {
      const next = await toggleSystemProxy(nextEnable, state.settings.bindAddress, state.settings.mixedPort);
      onReplace(next);
      onToast(nextEnable ? "已开启系统代理" : "已关闭系统代理");
    } catch (err) {
      onToast(err instanceof Error ? err.message : "系统代理设置失败");
    }
  };

  const handleQuickAddSource = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = subUrl.trim();
    if (!trimmed.startsWith("http://") && !trimmed.startsWith("https://")) {
      onToast("请输入以 http:// 或 https:// 开头的订阅链接");
      return;
    }
    setImporting(true);
    try {
      const res = await importSubscription(trimmed);
      onReplace(res.state);
      setSubUrl("");
      onToast(`已同步订阅，解析 ${res.nodes} 个节点`);
    } catch (err) {
      onToast(err instanceof Error ? err.message : "订阅拉取失败");
    } finally {
      setImporting(false);
    }
  };

  const modes: { id: AppState["mode"]; label: string }[] = [
    { id: "rule", label: "规则" },
    { id: "global", label: "全局" },
    { id: "direct", label: "直连" },
  ];

  return (
    <div className="max-w-2xl mx-auto space-y-6">
      {/* Primary Control Surface */}
      <section className="surface-card p-6 sm:p-7">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-5">
          <div className="space-y-1.5">
            <div className="inline-flex items-center gap-2 text-xs font-medium text-neutral-500">
              <span
                className={`w-2 h-2 rounded-full ${
                  state.running ? "bg-emerald-500" : "bg-neutral-300"
                }`}
              />
              <span>{state.running ? "Mihomo 运行中" : "未启动"}</span>
              <span className="text-neutral-300">·</span>
              <span className="mono">:{state.settings.mixedPort}</span>
              {kernel?.pid && (
                <>
                  <span className="text-neutral-300">·</span>
                  <span className="mono">PID {kernel.pid}</span>
                </>
              )}
            </div>
            <h1 className="text-2xl font-semibold tracking-tight text-neutral-900">
              {state.running ? "代理内核正在运行" : "准备就绪"}
            </h1>
            <p className="text-sm text-neutral-500">
              {activeProfile ? activeProfile.name : "默认配置"}
              {kernel?.version ? ` · ${kernel.version}` : ""}
              {state.rev > 0 ? ` · r${state.rev}` : ""}
            </p>
          </div>

          <button
            disabled={busy}
            onClick={handleToggleKernel}
            className={`touch-target inline-flex items-center justify-center gap-2 px-6 py-3 rounded-xl text-sm font-medium transition cursor-pointer disabled:opacity-60 ${
              state.running
                ? "bg-white border border-neutral-300 text-neutral-900 hover:bg-neutral-50"
                : "bg-neutral-900 text-white hover:bg-neutral-800"
            }`}
          >
            {busy ? (
              <Loader2 className="w-4 h-4 animate-spin" />
            ) : state.running ? (
              <>
                <Square className="w-4 h-4 fill-current" />
                停止
              </>
            ) : (
              <>
                <Play className="w-4 h-4 fill-current" />
                启动
              </>
            )}
          </button>
        </div>

        <div className="mt-6 pt-5 border-t border-neutral-100 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          {/* Segmented Mode Control */}
          <div className="inline-flex bg-neutral-100 p-1 rounded-xl w-full sm:w-auto">
            {modes.map((m) => (
              <button
                key={m.id}
                onClick={() => handleModeChange(m.id, m.label)}
                className={`flex-1 sm:flex-none px-4 py-1.5 rounded-lg text-xs font-medium transition cursor-pointer ${
                  state.mode === m.id
                    ? "bg-white text-neutral-900 shadow-2xs"
                    : "text-neutral-500 hover:text-neutral-900"
                }`}
              >
                {m.label}
              </button>
            ))}
          </div>

          {/* Capability-Gated Switches */}
          <div className="flex items-center gap-2">
            {caps.supportsSysProxy && (
              <button
                onClick={handleSysProxy}
                className={`touch-target flex-1 sm:flex-none inline-flex items-center justify-center gap-2 px-3.5 py-2 rounded-xl text-xs font-medium border transition cursor-pointer ${
                  state.settings.sysProxy
                    ? "bg-neutral-900 text-white border-neutral-900"
                    : "bg-white text-neutral-600 border-neutral-200 hover:border-neutral-300"
                }`}
              >
                {state.settings.sysProxy && <Check className="w-3.5 h-3.5" />}
                系统代理
              </button>
            )}
            {(caps.supportsTun || caps.supportsAndroidVpn) && (
              <button
                onClick={() => {
                  onUpdate((s) => ({
                    ...s,
                    settings: { ...s.settings, tun: !s.settings.tun },
                  }));
                  onToast(state.settings.tun ? "已关闭接管（重启内核生效）" : "已开启接管（重启内核生效）");
                }}
                className={`touch-target flex-1 sm:flex-none inline-flex items-center justify-center gap-2 px-3.5 py-2 rounded-xl text-xs font-medium border transition cursor-pointer ${
                  state.settings.tun
                    ? "bg-neutral-900 text-white border-neutral-900"
                    : "bg-white text-neutral-600 border-neutral-200 hover:border-neutral-300"
                }`}
              >
                <Shield className="w-3.5 h-3.5" />
                {caps.supportsAndroidVpn ? "Android VPN" : "TUN 网卡"}
              </button>
            )}
          </div>
        </div>
      </section>

      {/* Clean First-Run Action (only when unconfigured) */}
      {isEmpty ? (
        <section className="surface-card p-6 space-y-4">
          <div className="space-y-1">
            <h2 className="text-sm font-semibold text-neutral-900">导入第一个订阅</h2>
            <p className="text-xs text-neutral-500">
              初始状态不包含任何预置节点或示例数据。粘贴 Clash YAML 或 Base64 订阅链接即可拉取并解析节点。
            </p>
          </div>
          <form onSubmit={handleQuickAddSource} className="flex flex-col sm:flex-row gap-2.5">
            <input
              type="url"
              value={subUrl}
              onChange={(e) => setSubUrl(e.target.value)}
              placeholder="https://..."
              className="touch-target flex-1 px-3.5 py-2.5 rounded-xl border border-neutral-200 bg-white text-sm text-neutral-900 placeholder:text-neutral-400 focus:outline-none focus:border-neutral-900"
            />
            <button
              type="submit"
              disabled={importing}
              className="touch-target inline-flex items-center justify-center gap-1.5 px-5 py-2.5 rounded-xl bg-neutral-900 text-white text-sm font-medium hover:bg-neutral-800 transition cursor-pointer shrink-0 disabled:opacity-60"
            >
              {importing ? <Loader2 className="w-4 h-4 animate-spin" /> : <Plus className="w-4 h-4" />}
              {importing ? "拉取中…" : "导入"}
            </button>
          </form>
        </section>
      ) : (
        <section className="surface-card divide-y divide-neutral-100">
          {[
            { label: "订阅源", value: `${state.sources.length} 个`, target: "profiles" as NavView },
            { label: "可用节点", value: `${totalNodes} 个`, target: "proxies" as NavView },
            { label: "本地专属入口", value: `${enabledListeners} 个运行中`, target: "listeners" as NavView },
          ].map((row) => (
            <button
              key={row.label}
              onClick={() => onNavigate(row.target)}
              className="touch-target w-full px-6 py-4 flex items-center justify-between text-left hover:bg-neutral-50/70 transition first:rounded-t-[14px] last:rounded-b-[14px] cursor-pointer"
            >
              <span className="text-sm text-neutral-700">{row.label}</span>
              <span className="inline-flex items-center gap-2 text-sm text-neutral-500 mono">
                {row.value}
                <ArrowRight className="w-4 h-4 text-neutral-400" />
              </span>
            </button>
          ))}
        </section>
      )}
    </div>
  );
}
