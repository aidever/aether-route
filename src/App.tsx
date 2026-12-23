import { useCallback, useEffect, useState } from "react";
import {
  DoorOpen,
  FileCode2,
  Home,
  MoreHorizontal,
  Network,
  Settings,
  Sparkles,
} from "lucide-react";
import {
  DEFAULT_DESKTOP_CAPS,
  INITIAL_STATE,
  type AppState,
  type KernelStatus,
  type NavView,
  type PlatformCapabilities,
} from "./types";
import { fetchCapabilities, fetchKernelStatus, fetchState, saveState } from "./api/client";
import { HomeView } from "./views/HomeView";
import { ProxiesView } from "./views/ProxiesView";
import { ListenersView } from "./views/ListenersView";
import { ProfilesView } from "./views/ProfilesView";
import { AgentView } from "./views/AgentView";
import { SettingsView } from "./views/SettingsView";

export function App() {
  const [state, setState] = useState<AppState>(INITIAL_STATE);
  const [caps, setCaps] = useState<PlatformCapabilities>(DEFAULT_DESKTOP_CAPS);
  const [kernel, setKernel] = useState<KernelStatus | null>(null);
  const [view, setView] = useState<NavView>("home");
  const [moreOpen, setMoreOpen] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  useEffect(() => {
    void fetchCapabilities().then((c) => {
      if (c) setCaps(c);
    });
    void fetchState().then((s) => {
      if (s) setState(s);
    });
    void fetchKernelStatus().then((k) => {
      if (k) setKernel(k);
    });
  }, []);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 3200);
  }, []);

  const updateState = useCallback((fn: (s: AppState) => AppState) => {
    setState((prev) => {
      const next = fn(prev);
      void saveState(next);
      return next;
    });
  }, []);

  const desktopNav: { id: NavView; label: string; icon: typeof Home }[] = [
    { id: "home", label: "首页", icon: Home },
    { id: "proxies", label: "节点", icon: Network },
    { id: "listeners", label: "入口", icon: DoorOpen },
    { id: "profiles", label: "配置", icon: FileCode2 },
    { id: "agent", label: "助手", icon: Sparkles },
  ];

  const inMore = view === "listeners" || view === "profiles" || view === "settings";

  return (
    <div className="min-h-screen flex bg-[#fafafa] text-neutral-900">
      {/* Desktop Quiet Left Rail */}
      <aside className="hidden lg:flex lg:w-56 shrink-0 sticky top-0 h-screen border-r border-neutral-200/80 bg-white px-3 py-5 flex-col justify-between">
        <div className="space-y-6">
          <div className="px-3 flex items-center gap-2.5">
            <span className={`w-2.5 h-2.5 rounded-full ${state.running ? "bg-emerald-500" : "bg-neutral-300"}`} />
            <span className="text-sm font-semibold tracking-tight text-neutral-900">AetherRoute</span>
          </div>

          <nav className="space-y-1">
            {desktopNav.map((item) => {
              const Icon = item.icon;
              const active = view === item.id;
              return (
                <button
                  key={item.id}
                  onClick={() => setView(item.id)}
                  className={`w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-sm transition cursor-pointer ${
                    active
                      ? "bg-neutral-100 text-neutral-900 font-medium"
                      : "text-neutral-500 hover:text-neutral-900 hover:bg-neutral-50"
                  }`}
                >
                  <Icon className="w-4 h-4 shrink-0" />
                  <span>{item.label}</span>
                </button>
              );
            })}
          </nav>
        </div>

        <button
          onClick={() => setView("settings")}
          className={`w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-sm transition cursor-pointer ${
            view === "settings"
              ? "bg-neutral-100 text-neutral-900 font-medium"
              : "text-neutral-500 hover:text-neutral-900 hover:bg-neutral-50"
          }`}
        >
          <Settings className="w-4 h-4 shrink-0" />
          <span>设置</span>
        </button>
      </aside>

      {/* Main Content */}
      <main className="flex-1 px-4 py-6 sm:px-8 sm:py-10 pb-24 lg:pb-10 overflow-y-auto">
        {view === "home" && (
          <HomeView
            state={state}
            caps={caps}
            kernel={kernel}
            onUpdate={updateState}
            onReplace={setState}
            onKernelChange={setKernel}
            onNavigate={setView}
            onToast={showToast}
          />
        )}
        {view === "proxies" && (
          <ProxiesView
            state={state}
            onReplace={setState}
            onNavigate={setView}
            onToast={showToast}
          />
        )}
        {view === "listeners" && (
          <ListenersView state={state} onUpdate={updateState} onToast={showToast} />
        )}
        {view === "profiles" && (
          <ProfilesView
            state={state}
            caps={caps}
            onUpdate={updateState}
            onReplace={setState}
            onToast={showToast}
          />
        )}
        {view === "agent" && (
          <AgentView state={state} onUpdate={updateState} onReplace={setState} onToast={showToast} />
        )}
        {view === "settings" && (
          <SettingsView state={state} caps={caps} onUpdate={updateState} onToast={showToast} />
        )}
      </main>

      {/* Mobile Slide-Up More Sheet */}
      {moreOpen && (
        <div className="lg:hidden fixed inset-0 z-40 flex items-end bg-black/30" onClick={() => setMoreOpen(false)}>
          <div
            onClick={(e) => e.stopPropagation()}
            className="sheet-up w-full bg-white rounded-t-2xl border-t border-neutral-200 p-5 pb-24 space-y-2"
          >
            <div className="w-9 h-1 bg-neutral-200 rounded-full mx-auto mb-3" />
            {(
              [
                { id: "listeners", label: "本地监听入口", icon: DoorOpen },
                { id: "profiles", label: "配置与订阅", icon: FileCode2 },
                { id: "settings", label: "设置", icon: Settings },
              ] as const
            ).map((item) => {
              const Icon = item.icon;
              return (
                <button
                  key={item.id}
                  onClick={() => {
                    setView(item.id);
                    setMoreOpen(false);
                  }}
                  className={`touch-target w-full flex items-center gap-3 px-4 py-3 rounded-xl text-sm font-medium ${
                    view === item.id ? "bg-neutral-100 text-neutral-900" : "text-neutral-700"
                  }`}
                >
                  <Icon className="w-4 h-4 text-neutral-500" />
                  <span>{item.label}</span>
                </button>
              );
            })}
          </div>
        </div>
      )}

      {/* Clean Single-Row 4-Tab Mobile Bottom Bar */}
      <nav className="lg:hidden fixed bottom-0 inset-x-0 z-40 bg-white/95 backdrop-blur-sm border-t border-neutral-200 px-2 pt-1.5 pb-safe">
        <div className="grid grid-cols-4 gap-1">
          {(
            [
              { id: "home", label: "首页", icon: Home },
              { id: "proxies", label: "节点", icon: Network },
              { id: "agent", label: "助手", icon: Sparkles },
            ] as const
          ).map((item) => {
            const Icon = item.icon;
            const active = view === item.id && !moreOpen;
            return (
              <button
                key={item.id}
                onClick={() => {
                  setView(item.id);
                  setMoreOpen(false);
                }}
                className={`touch-target flex flex-col items-center justify-center gap-1 rounded-xl text-[11px] font-medium ${
                  active ? "text-neutral-900" : "text-neutral-400"
                }`}
              >
                <Icon className="w-5 h-5" />
                <span>{item.label}</span>
              </button>
            );
          })}
          <button
            onClick={() => setMoreOpen((v) => !v)}
            className={`touch-target flex flex-col items-center justify-center gap-1 rounded-xl text-[11px] font-medium ${
              inMore || moreOpen ? "text-neutral-900" : "text-neutral-400"
            }`}
          >
            <MoreHorizontal className="w-5 h-5" />
            <span>更多</span>
          </button>
        </div>
      </nav>

      {/* Quiet Toast */}
      {toast && (
        <div className="fixed bottom-20 lg:bottom-6 left-1/2 -translate-x-1/2 z-50 px-4 py-2 rounded-full bg-neutral-900 text-white text-xs font-medium shadow-lg max-w-[90vw] truncate">
          {toast}
        </div>
      )}
    </div>
  );
}
