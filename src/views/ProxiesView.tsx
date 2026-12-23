import { Plus } from "lucide-react";
import type { AppState, NavView } from "../types";

interface Props {
  state: AppState;
  onUpdate: (fn: (s: AppState) => AppState) => void;
  onNavigate: (v: NavView) => void;
  onToast: (msg: string) => void;
}

export function ProxiesView({ state, onUpdate, onNavigate, onToast }: Props) {
  if (state.proxyGroups.length === 0) {
    return (
      <div className="max-w-2xl mx-auto">
        <div className="surface-card p-10 text-center space-y-4">
          <div className="space-y-1">
            <h1 className="text-base font-semibold text-neutral-900">暂无代理节点</h1>
            <p className="text-sm text-neutral-500">导入订阅并同步后，策略组与节点将显示在这里。</p>
          </div>
          <button
            onClick={() => onNavigate("profiles")}
            className="touch-target inline-flex items-center gap-1.5 px-5 py-2.5 rounded-xl bg-neutral-900 text-white text-sm font-medium hover:bg-neutral-800 transition cursor-pointer"
          >
            <Plus className="w-4 h-4" />
            前往添加订阅
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="max-w-3xl mx-auto space-y-6">
      <h1 className="text-lg font-semibold text-neutral-900">节点</h1>
      {state.proxyGroups.map((group) => (
        <section key={group.name} className="surface-card p-5 space-y-3">
          <div className="flex items-center justify-between">
            <div>
              <h2 className="text-sm font-semibold text-neutral-900">{group.name}</h2>
              <p className="text-xs text-neutral-500 mt-0.5">
                {group.type} · 当前：{group.selected}
              </p>
            </div>
            <span className="text-xs text-neutral-400 mono">{group.nodes.length} 节点</span>
          </div>
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
            {group.nodes.map((node) => {
              const selected = group.selected === node.name;
              return (
                <button
                  key={node.name}
                  onClick={() => {
                    onUpdate((s) => ({
                      ...s,
                      rev: s.rev + 1,
                      proxyGroups: s.proxyGroups.map((g) =>
                        g.name === group.name ? { ...g, selected: node.name } : g
                      ),
                    }));
                    onToast(`${group.name} → ${node.name}`);
                  }}
                  className={`touch-target px-3.5 py-2.5 rounded-xl border text-left flex items-center justify-between transition cursor-pointer ${
                    selected
                      ? "border-neutral-900 bg-neutral-900 text-white"
                      : "border-neutral-200 bg-white text-neutral-800 hover:border-neutral-300"
                  }`}
                >
                  <div className="min-w-0">
                    <div className="text-sm font-medium truncate">{node.name}</div>
                    <div className={`text-[11px] ${selected ? "text-neutral-300" : "text-neutral-400"}`}>
                      {node.proto}
                    </div>
                  </div>
                  <span className={`mono text-xs shrink-0 ${selected ? "text-neutral-200" : "text-neutral-500"}`}>
                    {node.ms > 0 ? `${node.ms} ms` : "—"}
                  </span>
                </button>
              );
            })}
          </div>
        </section>
      ))}
    </div>
  );
}
