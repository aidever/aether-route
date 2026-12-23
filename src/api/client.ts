import type { AgentStep, AppState, PlatformCapabilities } from "../types";

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function authHeaders(): Record<string, string> {
  const tok = typeof window !== "undefined" ? localStorage.getItem("aether_api_token") || "" : "";
  const h: Record<string, string> = { "Content-Type": "application/json" };
  if (tok) h.Authorization = `Bearer ${tok}`;
  return h;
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
