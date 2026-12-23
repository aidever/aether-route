import { useState } from "react";
import { Gauge, Loader2, Plus } from "lucide-react";
import { selectProxy, testProxyDelay } from "../api/client";
import type { AppState, NavView } from "../types";

interface Props {
  state: AppState;
  onReplace: (s: AppState) => void;
  onNavigate: (v: NavView) => void;
  onToast: (msg: string) => void;
}

export function ProxiesView({ state, onReplace, onNavigate, onToast }: Props) {
  const [testingNode, setTestingNode] = useState<string | null>(null);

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

  const handleSelect = async (group: string, node: string) => {
    try {
      const next = await selectProxy(group, node);
      onReplace(next);
      onToast(`${group} → ${node}`);
    } catch (err) {
      onToast(err instanceof Error ? err.message : "节点切换失败");
    }
  };

  const handleTestDelay = async (e: React.MouseEvent, node: string) => {
    e.stopPropagation();
    setTestingNode(node);
    try {
      const res = await testProxyDelay(node);
      onReplace(res.state);
      onToast(`${node}: ${res.ms} ms`);
    } catch (err) {
      onToast(err instanceof Error ? err.message : "测速失败");
    } finally {
      setTestingNode(null);
    }
  };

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
              const testing = testingNode === node.name;
              return (
                <div
                  key={node.name}
                  onClick={() => handleSelect(group.name, node.name)}
                  role="button"
                  tabIndex={0}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") handleSelect(group.name, node.name);
                  }}
                  className={`touch-target px-3.5 py-2.5 rounded-xl border text-left flex items-center justify-between gap-2 transition cursor-pointer ${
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
                  <button
                    type="button"
                    onClick={(e) => handleTestDelay(e, node.name)}
                    disabled={testing}
                    title="测速"
                    className={`mono text-xs shrink-0 inline-flex items-center gap-1 px-2 py-1 rounded-lg transition cursor-pointer ${
                      selected
                        ? "text-neutral-200 hover:bg-white/10"
                        : "text-neutral-500 hover:bg-neutral-100"
                    }`}
                  >
                    {testing ? (
                      <Loader2 className="w-3.5 h-3.5 animate-spin" />
                    ) : (
                      <>
                        <Gauge className="w-3 h-3" />
                        {node.ms > 0 ? `${node.ms} ms` : "测速"}
                      </>
                    )}
                  </button>
                </div>
              );
            })}
          </div>
        </section>
      ))}
    </div>
  );
}
