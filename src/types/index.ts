export type NavView = "home" | "proxies" | "listeners" | "profiles" | "agent" | "settings";

export interface PlatformCapabilities {
  os: string;
  arch: string;
  isMobile: boolean;
  isHeadless: boolean;
  supportsSysProxy: boolean;
  supportsTun: boolean;
  supportsAndroidVpn: boolean;
  supportsOutboundSubscription: boolean;
  supportsLocalListeners: boolean;
}

export interface GlobalSettings {
  sysProxy: boolean;
  tun: boolean;
  bindAddress: string;
  mixedPort: number;
  allowLan: boolean;
  externalController: string;
  secret: string;
  logLevel: "silent" | "error" | "warning" | "info" | "debug";
  ipv6: boolean;
  dnsEnhancedMode: string;
  dnsListen: string;
  mcpEnabled: boolean;
  mcpEndpoint: string;
  mcpToken: string;
  subscriptionToken: string;
}

export interface ListenerConfig {
  id: string;
  name: string;
  type: "mixed" | "socks" | "http" | "redir" | "tproxy" | "tunnel";
  listen: string;
  port: number;
  proxy: string;
  note: string;
  udp: boolean;
  auth: string;
  enabled: boolean;
}

export interface ExternalSource {
  id: string;
  name: string;
  url: string;
  policy: "auto" | "proxy" | "direct";
  nodes: number;
  updated: string;
  ok: boolean;
}

export interface RevisionEntry {
  rev: number;
  time: string;
  actor: string;
  msg: string;
  diff: string;
  beforeMergeYaml?: string;
  beforeListeners?: ListenerConfig[];
}

export interface Profile {
  id: string;
  name: string;
  slug: string;
  desc: string;
  mergeYaml: string;
  publishEnabled: boolean;
  history: RevisionEntry[];
}

export interface ProxyNode {
  name: string;
  proto: string;
  ms: number;
  udp: boolean;
}

export interface ProxyGroup {
  name: string;
  type: string;
  selected: string;
  nodes: ProxyNode[];
}

export interface ConnectionFlow {
  id: string;
  app: string;
  host: string;
  proto: string;
  dstIp: string;
  exit: string;
  exitIp: string;
  rule: string;
  latencyMs: number;
}

export interface LogEntry {
  time: string;
  level: string;
  msg: string;
}

export interface AgentStep {
  tool: string;
  args: string;
  out: string;
  ms: string;
}

export interface AgentMessage {
  role: "user" | "assistant";
  text: string;
  steps?: AgentStep[];
}

export interface AgentConfig {
  apiBaseUrl: string;
  apiKey: string;
  apiModel: string;
  messages: AgentMessage[];
}

export interface AppState {
  running: boolean;
  mode: "rule" | "global" | "direct";
  activeProfileId: string;
  rev: number;
  settings: GlobalSettings;
  listeners: ListenerConfig[];
  sources: ExternalSource[];
  profiles: Profile[];
  proxyGroups: ProxyGroup[];
  flows: ConnectionFlow[];
  logs: LogEntry[];
  agent: AgentConfig;
}

export const INITIAL_STATE: AppState = {
  running: false,
  mode: "rule",
  activeProfileId: "default",
  rev: 0,
  settings: {
    sysProxy: false,
    tun: false,
    bindAddress: "127.0.0.1",
    mixedPort: 7890,
    allowLan: false,
    externalController: "127.0.0.1:9090",
    secret: "",
    logLevel: "info",
    ipv6: false,
    dnsEnhancedMode: "fake-ip",
    dnsListen: "0.0.0.0:1053",
    mcpEnabled: true,
    mcpEndpoint: "http://127.0.0.1:17890/mcp",
    mcpToken: "",
    subscriptionToken: "",
  },
  listeners: [],
  sources: [],
  profiles: [
    {
      id: "default",
      name: "默认配置",
      slug: "default",
      desc: "空白起始配置，导入订阅或添加规则后生效。",
      mergeYaml: "rules:\n  - MATCH,DIRECT\n",
      publishEnabled: false,
      history: [],
    },
  ],
  proxyGroups: [],
  flows: [],
  logs: [],
  agent: {
    apiBaseUrl: "",
    apiKey: "",
    apiModel: "gpt-5.3-codex",
    messages: [],
  },
};

export const DEFAULT_DESKTOP_CAPS: PlatformCapabilities = {
  os: "web",
  arch: "unknown",
  isMobile: false,
  isHeadless: false,
  supportsSysProxy: true,
  supportsTun: true,
  supportsAndroidVpn: false,
  supportsOutboundSubscription: true,
  supportsLocalListeners: true,
};

export interface KernelStatus {
  running: boolean;
  pid: number | null;
  binaryPath: string | null;
  configPath: string | null;
  version: string | null;
}
