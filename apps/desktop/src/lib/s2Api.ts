import { apiFetch } from "./api";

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
  parser?: string;
  default_args?: string;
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
  const res = await apiFetch(`${BASE}${path}`, {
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

export const ingestJobOutput = (id: string) =>
  req<{ format: string; created: number; deduplicated: number }>(
    `/api/s2/jobs/${encodeURIComponent(id)}/ingest`,
    { method: "POST" }
  );

// --- Stage 2 S2: Profiles, Agent Presets, Findings, Attack Graph & Reports ---

export interface SecurityProfile {
  id: string;
  name: string;
  description: string;
  frameworks: string[];
  recommended_tools: string[];
  max_rps: number;
  allowed_risk_tiers: RiskTier[];
  focus_areas: string[];
}

export interface ProfileSuggestion {
  profile_id: string;
  name: string;
  confidence: number;
  matched_signals: string[];
}

export interface SecurityAgentPreset {
  id: string;
  role: string;
  model_hint: string;
  risk_tier: string;
  workspace_mode: string;
  description: string;
  prompt: string;
}

export interface FindingRecord {
  id: string;
  fingerprint: string;
  title: string;
  severity: "critical" | "high" | "medium" | "low" | "info";
  cvss: number;
  cwe: string;
  owasp: string;
  status: "open" | "confirmed" | "false_positive" | "duplicate" | "remediated";
  asset: string;
  endpoint: string;
  tool_source: string;
  evidence: string;
  remediation: string;
  created_at: number;
  updated_at: number;
}

export interface AssetRecord {
  id: string;
  kind: string;
  value: string;
  source: string;
  created_at: number;
}

export interface GraphEdge {
  id: string;
  src_id: string;
  src_label: string;
  dst_id: string;
  dst_label: string;
  relation: string;
  created_at: number;
}

export interface GraphSnapshot {
  assets: AssetRecord[];
  findings: FindingRecord[];
  edges: GraphEdge[];
}

export const listProfiles = () =>
  req<{ profiles: SecurityProfile[] }>("/api/s2/profiles");

export const suggestProfiles = (workspace_path: string, target_hint: string) =>
  req<{ suggestions: ProfileSuggestion[] }>("/api/s2/profiles/suggest", {
    method: "POST",
    body: JSON.stringify({ workspace_path, target_hint }),
  });

export const applyProfile = (id: string) =>
  req<{ profile: SecurityProfile; scope: ScopePolicy; fabric_synced: boolean }>(
    `/api/s2/profiles/${encodeURIComponent(id)}/apply`,
    { method: "POST" }
  );

export const listAgentPresets = () =>
  req<{ presets: SecurityAgentPreset[] }>("/api/s2/agents/presets");

export const listFindings = () =>
  req<{ findings: FindingRecord[] }>("/api/s2/findings");

export const createFinding = (payload: {
  title: string;
  severity: string;
  cvss?: number;
  cwe?: string;
  owasp?: string;
  asset?: string;
  endpoint?: string;
  tool_source?: string;
  evidence?: string;
  remediation?: string;
}) =>
  req<{ finding: FindingRecord; created: boolean; deduplicated: boolean }>(
    "/api/s2/findings",
    { method: "POST", body: JSON.stringify(payload) }
  );

export const patchFindingStatus = (id: string, status: string) =>
  req<{ finding: FindingRecord }>(`/api/s2/findings/${encodeURIComponent(id)}`, {
    method: "PATCH",
    body: JSON.stringify({ status }),
  });

export const deleteFinding = (id: string) =>
  req<{ deleted: boolean }>(`/api/s2/findings/${encodeURIComponent(id)}`, {
    method: "DELETE",
  });

export const saveProxyFinding = (payload: {
  title: string;
  severity: string;
  host: string;
  path: string;
  raw_request: string;
  raw_response: string;
}) =>
  req<{ finding: FindingRecord; created: boolean }>(
    "/api/s2/proxy/save-finding",
    { method: "POST", body: JSON.stringify(payload) }
  );

export const getGraph = () => req<GraphSnapshot>("/api/s2/graph");

export const upsertAsset = (kind: string, value: string) =>
  req<{ asset: AssetRecord }>("/api/s2/assets", {
    method: "POST",
    body: JSON.stringify({ kind, value }),
  });

export const createEdge = (payload: {
  src_id: string;
  src_label: string;
  dst_id: string;
  dst_label: string;
  relation: string;
}) =>
  req<{ edge: GraphEdge }>("/api/s2/edges", {
    method: "POST",
    body: JSON.stringify(payload),
  });

export const deleteEdge = (id: string) =>
  req<{ deleted: boolean }>(`/api/s2/edges/${encodeURIComponent(id)}`, {
    method: "DELETE",
  });

export const sarifReportUrl = () => `${BASE}/api/s2/reports/sarif`;

export const getMarkdownReport = async (profile?: string) => {
  const res = await fetch(
    `${BASE}/api/s2/reports/markdown${profile ? `?profile=${encodeURIComponent(profile)}` : ""}`
  );
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.text();
};

export const getMermaidReport = async () => {
  const res = await fetch(`${BASE}/api/s2/reports/mermaid`);
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.text();
};

// --- Stage 2 S3: Scanner Ingest & 3-Tier Tool Router ---

export interface IngestResult {
  format: string;
  parsed: number;
  created: number;
  deduplicated: number;
  findings: FindingRecord[];
}

export interface RoutedToolManifest {
  score: number;
  id: string;
  name: string;
  binary: string;
  category: string;
  risk_tier: RiskTier;
  profiles: string[];
  tags: string[];
  parser: string;
  description: string;
  example_args: string;
}

export interface RouterSearchResult {
  category_index: Record<string, number>;
  matched_total: number;
  tools: RoutedToolManifest[];
}

export const ingestFindings = (format: string, payload: string) =>
  req<IngestResult>("/api/s2/findings/ingest", {
    method: "POST",
    body: JSON.stringify({ format, payload }),
  });

export const searchToolRouter = (payload: {
  query: string;
  profile?: string;
  max_risk?: RiskTier;
  limit?: number;
}) =>
  req<RouterSearchResult>("/api/s2/router/search", {
    method: "POST",
    body: JSON.stringify(payload),
  });

export const launchProxiedBrowser = (url: string, proxy_addr?: string) =>
  req<{ ok: boolean; binary: string; url: string; proxy_addr: string }>(
    "/api/s2/browser/launch",
    {
      method: "POST",
      body: JSON.stringify({ url, proxy_addr }),
    }
  );

// --- Stage 2 S8: Evidence Vault & Built-in Security Skills ---

export interface EvidenceRecord {
  id: string;
  sha256: string;
  label: string;
  kind: string;
  size_bytes: number;
  finding_id: string;
  source: string;
  created_at: number;
}

export interface EvidenceVerifyResult {
  id: string;
  intact: boolean;
  expected_sha256: string;
  actual_sha256: string;
  preview: string;
}

export interface SecuritySkill {
  name: string;
  description: string;
  path: string;
  content: string;
}

export const listEvidence = () =>
  req<{ evidence: EvidenceRecord[] }>("/api/s2/evidence");

export const storeEvidence = (payload: {
  label: string;
  kind: string;
  content: string;
  finding_id?: string;
  source?: string;
}) =>
  req<{ evidence: EvidenceRecord }>("/api/s2/evidence", {
    method: "POST",
    body: JSON.stringify(payload),
  });

export const verifyEvidence = (id: string) =>
  req<EvidenceVerifyResult>(`/api/s2/evidence/${encodeURIComponent(id)}/verify`);

export const deleteEvidence = (id: string) =>
  req<{ deleted: boolean }>(`/api/s2/evidence/${encodeURIComponent(id)}`, {
    method: "DELETE",
  });

export const listSecuritySkills = () =>
  req<{ skills: SecuritySkill[] }>("/api/s2/skills");

