import type { AgentStep, AppState, KernelStatus, PlatformCapabilities } from "../types";

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function authHeaders(): Record<string, string> {
  const tok = typeof window !== "undefined" ? localStorage.getItem("aether_api_token") || "" : "";
  const h: Record<string, string> = { "Content-Type": "application/json" };
  if (tok) h.Authorization = `Bearer ${tok}`;
  return h;
}

async function parseJsonOrThrow<T>(r: Response): Promise<T> {
  const data = await r.json().catch(() => ({}));
  if (!r.ok) {
    throw new Error((data as { error?: string }).error || `HTTP ${r.status}`);
  }
  return data as T;
}

export async function fetchCapabilities(): Promise<PlatformCapabilities | null> {
  try {
    if (isTauri()) {
      const { invoke } = await import("@tauri-apps/api/core");
      return await invoke<PlatformCapabilities>("get_platform_capabilities");
    }
    const r = await fetch("/api/v1/capabilities");
    if (r.ok) return (await r.json()) as PlatformCapabilities;
  } catch {
    // Web preview fallback
  }
  return null;
}

export async function fetchKernelStatus(): Promise<KernelStatus | null> {
  try {
    if (isTauri()) {
      const { invoke } = await import("@tauri-apps/api/core");
      return await invoke<KernelStatus>("get_kernel_status");
    }
    const r = await fetch("/api/v1/kernel/status", { headers: authHeaders() });
    if (r.ok) return (await r.json()) as KernelStatus;
  } catch {
    // Offline preview
  }
  return null;
}

export async function fetchState(): Promise<AppState | null> {
  try {
    if (isTauri()) {
      const { invoke } = await import("@tauri-apps/api/core");
      return await invoke<AppState>("get_app_state");
    }
    const r = await fetch("/api/v1/state", { headers: authHeaders() });
    if (r.ok) return (await r.json()) as AppState;
  } catch {
    // Offline preview
  }
  return null;
}

export async function saveState(state: AppState): Promise<void> {
  try {
    if (isTauri()) {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("save_app_state", { newState: state });
      return;
    }
    await fetch("/api/v1/state", {
      method: "PUT",
      headers: authHeaders(),
      body: JSON.stringify(state),
    });
  } catch {
    // Ignore in static preview
  }
}

export async function startKernel(): Promise<{ kernel: KernelStatus; state: AppState }> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    const [kernel, state] = await invoke<[KernelStatus, AppState]>("start_kernel");
    return { kernel, state };
  }
  const r = await fetch("/api/v1/kernel/start", { method: "POST", headers: authHeaders() });
  return parseJsonOrThrow<{ kernel: KernelStatus; state: AppState }>(r);
}

export async function stopKernel(): Promise<{ kernel: KernelStatus; state: AppState }> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    const [kernel, state] = await invoke<[KernelStatus, AppState]>("stop_kernel");
    return { kernel, state };
  }
  const r = await fetch("/api/v1/kernel/stop", { method: "POST", headers: authHeaders() });
  return parseJsonOrThrow<{ kernel: KernelStatus; state: AppState }>(r);
}

export async function setRoutingMode(mode: AppState["mode"]): Promise<AppState> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<AppState>("set_mode", { mode });
  }
  const r = await fetch("/api/v1/mode", {
    method: "POST",
    headers: authHeaders(),
    body: JSON.stringify({ mode }),
  });
  const data = await parseJsonOrThrow<{ state: AppState }>(r);
  return data.state;
}

export async function toggleSystemProxy(enable: boolean, host: string, port: number): Promise<AppState> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<AppState>("toggle_system_proxy", { enable, host, port });
  }
  const r = await fetch("/api/v1/system-proxy", {
    method: "POST",
    headers: authHeaders(),
    body: JSON.stringify({ enable, host, port }),
  });
  const data = await parseJsonOrThrow<{ state: AppState }>(r);
  return data.state;
}

export async function importSubscription(
  url: string,
  name?: string
): Promise<{ nodes: number; state: AppState }> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<{ nodes: number; state: AppState }>("import_subscription", { url, name: name || null });
  }
  const r = await fetch("/api/v1/subscriptions/import", {
    method: "POST",
    headers: authHeaders(),
    body: JSON.stringify({ url, name: name || null }),
  });
  return parseJsonOrThrow<{ nodes: number; state: AppState }>(r);
}

export async function selectProxy(group: string, node: string): Promise<AppState> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<AppState>("select_proxy", { group, node });
  }
  const r = await fetch("/api/v1/proxies/select", {
    method: "POST",
    headers: authHeaders(),
    body: JSON.stringify({ group, node }),
  });
  const data = await parseJsonOrThrow<{ state: AppState }>(r);
  return data.state;
}

export async function testProxyDelay(node: string): Promise<{ ms: number; state: AppState }> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<{ ms: number; state: AppState }>("test_proxy_delay", { node });
  }
  const r = await fetch("/api/v1/proxies/delay", {
    method: "POST",
    headers: authHeaders(),
    body: JSON.stringify({ node }),
  });
  return parseJsonOrThrow<{ ms: number; state: AppState }>(r);
}

export async function sendAgentPrompt(
  prompt: string
): Promise<{ reply: string; steps: AgentStep[]; state?: AppState } | null> {
  try {
    if (isTauri()) {
      const { invoke } = await import("@tauri-apps/api/core");
      const [turn, next] = await invoke<[{ reply: string; steps: AgentStep[] }, AppState]>("agent_chat", { prompt });
      return { reply: turn.reply, steps: turn.steps, state: next };
    }
    const r = await fetch("/api/v1/agent/chat", {
      method: "POST",
      headers: authHeaders(),
      body: JSON.stringify({ prompt }),
    });
    if (r.ok) {
      const data = await r.json();
      return { reply: data.turn.reply, steps: data.turn.steps || [], state: data.state };
    }
  } catch {
    // Offline preview fallback handled by caller
  }
  return null;
}
