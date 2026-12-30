const BASE = import.meta.env.VITE_DAEMON_URL ?? "http://127.0.0.1:47821";

export type RiskTier = "passive" | "active_safe" | "intrusive" | "exploit_verify";

export interface ScopePolicy {
  engagement_name: string;
  allowed_domains: string[];
  allowed_cidrs: string[];
  excluded_paths: string[];
  allowed_risk_tiers: RiskTier[];
  max_rps: number;
  block_out_of_scope: boolean;
}

export interface ScopeDecision {
  allowed: boolean;
  host: string;
  path: string;
  reason: string;
}

export interface FabricStatus {
  online: boolean;
  fabric_url: string;
  proxy_addr?: string;
  proxy_running?: boolean;
  intercept_enabled?: boolean;
  upstream_proxy?: string;
  history_count?: number;
  intercept_count?: number;
  tools_total?: number;
  tools_installed?: number;
  ca_cert_path?: string;
  engagement_name?: string;
  block_out_of_scope?: boolean;
  error?: string;
}

export interface ProxyMessage {
  id: number;
  timestamp: string;
  source: "proxy" | "repeater";
  method: string;
  scheme: string;
  host: string;
  path: string;
  status: number;
  mime_type: string;
  length: number;
  duration_ms: number;
  in_scope: boolean;
  raw_request: string;
  raw_response: string;
  note?: string;
}

export interface InterceptItem {
  id: string;
  timestamp: string;
  method: string;
  scheme: string;
  host: string;
  path: string;
  raw_request: string;
  reason: string;
}

export interface ToolSpec {
  id: string;
  name: string;
  binary: string;
  category: string;
  risk_tier: RiskTier;
  description: string;
  installed: boolean;
  path?: string;
  version?: string;
}

export interface ToolJob {
  id: string;
  tool_id: string;
  binary: string;
  target: string;
  args: string[];
  risk_tier: RiskTier;
  status: "running" | "completed" | "failed" | "cancelled" | "blocked";
  started_at: string;
  finished_at?: string;
  exit_code: number;
  output: string;
}

async function req<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`${BASE}${path}`, {
    ...init,
    headers: {
      "Content-Type": "application/json",
      ...(init?.headers ?? {}),
    },
  });
  const text = await res.text();
  if (!res.ok) {
    try {
      const parsed = JSON.parse(text);
      throw new Error(parsed.error || text || `HTTP ${res.status}`);
    } catch {
      throw new Error(text || `HTTP ${res.status}`);
    }
  }
  return text ? (JSON.parse(text) as T) : ({} as T);
}

export const caCertDownloadUrl = () => `${BASE}/api/s2/proxy/ca.crt`;

export const getFabricStatus = () => req<FabricStatus>("/api/s2/status");

export const getScope = () => req<ScopePolicy>("/api/s2/scope");

export const putScope = (scope: ScopePolicy) =>
  req<{ scope: ScopePolicy; fabric_synced: boolean }>("/api/s2/scope", {
    method: "PUT",
    body: JSON.stringify(scope),
  });

export const checkScope = (target: string, risk_tier?: RiskTier) =>
  req<ScopeDecision>("/api/s2/scope/check", {
    method: "POST",
    body: JSON.stringify({ target, risk_tier }),
  });

export const updateProxyConfig = (cfg: {
  intercept_enabled?: boolean;
  upstream_proxy?: string;
}) =>
  req<{ intercept_enabled: boolean; upstream_proxy: string }>(
    "/api/s2/proxy/config",
    { method: "POST", body: JSON.stringify(cfg) }
  );

export const listProxyHistory = (params: {
  q?: string;
  method?: string;
  status?: string;
  in_scope?: boolean;
}) => {
  const qs = new URLSearchParams();
  if (params.q) qs.set("q", params.q);
  if (params.method) qs.set("method", params.method);
  if (params.status) qs.set("status", params.status);
  if (params.in_scope) qs.set("in_scope", "true");
  return req<{ items: ProxyMessage[]; total: number }>(
    `/api/s2/proxy/history?${qs.toString()}`
  );
};

export const clearProxyHistory = () =>
  req<{ ok: boolean }>("/api/s2/proxy/history", { method: "DELETE" });

export const listIntercepts = () =>
  req<{ enabled: boolean; items: InterceptItem[] }>("/api/s2/intercept");

export const decideIntercept = (
  id: string,
  action: "forward" | "drop",
  raw_request?: string
) =>
  req<{ ok: boolean }>(`/api/s2/intercept/${encodeURIComponent(id)}/decide`, {
    method: "POST",
    body: JSON.stringify({ action, raw_request }),
  });

export const forwardAllIntercepts = () =>
  req<{ forwarded: number }>("/api/s2/intercept/forward-all", {
    method: "POST",
  });

export const sendRepeater = (payload: {
  scheme: "http" | "https";
  host: string;
  raw_request: string;
}) =>
  req<ProxyMessage>("/api/s2/repeater/send", {
    method: "POST",
    body: JSON.stringify(payload),
  });

export const prepareAskAgent = (payload: {
  question?: string;
  raw_request: string;
  raw_response: string;
}) =>
  req<{ prompt: string; redactions: number; dlp_categories: string[] }>(
    "/api/s2/proxy/ask-agent",
    { method: "POST", body: JSON.stringify(payload) }
  );

export const listTools = (refresh = false) =>
  req<{ tools: ToolSpec[] }>(`/api/s2/tools${refresh ? "?refresh=true" : ""}`);

export const listJobs = () => req<{ jobs: ToolJob[] }>("/api/s2/jobs");

export const startJob = (payload: {
  tool_id: string;
  target: string;
  args: string[];
  risk_tier?: RiskTier;
}) =>
  req<ToolJob>("/api/s2/jobs", {
    method: "POST",
    body: JSON.stringify(payload),
  });

export const cancelJob = (id: string) =>
  req<{ ok: boolean }>(`/api/s2/jobs/${encodeURIComponent(id)}/cancel`, {
    method: "POST",
  });
