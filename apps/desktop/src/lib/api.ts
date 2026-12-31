export type ProviderId =
  | "openai"
  | "anthropic"
  | "gemini"
  | "deepseek"
  | "openrouter"
  | "ollama"
  | "custom";

export type EffortLevel = "off" | "low" | "medium" | "high" | "extra";

export interface ProviderConfig {
  id: ProviderId;
  display_name: string;
  base_url: string;
  headers: Record<string, string>;
  enabled: boolean;
  has_key: boolean;
  key_preview?: string;
  last_checked_at?: string;
  last_latency_ms?: number;
  last_error?: string;
  discovered_models: string[];
}

export interface TestConnectionResult {
  ok: boolean;
  latency_ms: number;
  models: string[];
  error?: string;
}

export interface ModelCatalogItem {
  provider_id: ProviderId;
  provider_name: string;
  model: string;
  has_key: boolean;
  connected?: boolean;
  is_local: boolean;
  input_per_1m: number;
  output_per_1m: number;
}

export interface AppSettings {
  theme: "dark" | "light" | "system";
  interface_layout: "engineering" | "knowledge";
  conversation_width: "compact" | "default" | "wide";
  default_provider: ProviderId;
  default_model: string;
  default_effort: EffortLevel;
  dlp_enabled: boolean;
  local_only: boolean;
  fallback_chain: ProviderId[];
  daily_budget_warn_usd: number;
  daily_budget_cap_usd: number;
}

export interface UsageEntry {
  timestamp: string;
  provider_id: string;
  model: string;
  input_tokens: number;
  output_tokens: number;
  estimated_cost_usd: number;
}

export interface UsageSummary {
  total_requests: number;
  total_input_tokens: number;
  total_output_tokens: number;
  total_cost_usd: number;
  by_provider: Record<string, number>;
  recent: UsageEntry[];
}

export interface HealthStatus {
  ok: boolean;
  service: string;
  version: string;
  os: string;
  arch: string;
  bwrap_available: boolean;
  config_dir: string;
  data_dir: string;
}

export interface Project {
  id: string;
  name: string;
  root_path: string;
  interface_mode: string;
  created_at: number;
  updated_at: number;
}

export interface Conversation {
  id: string;
  project_id?: string | null;
  title: string;
  summary?: string | null;
  provider_id: ProviderId;
  model_id: string;
  effort: EffortLevel;
  run_state: string;
  pinned: boolean;
  starred: boolean;
  archived: boolean;
  tags: string[];
  created_at: number;
  updated_at: number;
}

export interface AttachmentMeta {
  id: string;
  name: string;
  mime_type: string;
  size_bytes: number;
}

export interface MessageRecord {
  id: string;
  conv_id: string;
  seq: number;
  role: "system" | "user" | "assistant";
  content: string;
  thought?: string | null;
  attachments: AttachmentMeta[];
  compacted: boolean;
  input_tokens: number;
  output_tokens: number;
  cost_usd: number;
  created_at: number;
}

export interface ArtifactRecord {
  id: string;
  conv_id: string;
  title: string;
  kind: "markdown" | "html" | "mermaid" | "plan" | string;
  content: string;
  request_feedback: boolean;
  status: "draft" | "approved" | string;
  created_at: number;
  updated_at: number;
}

export interface TranscriptEntry {
  seq: number;
  timestamp: string;
  role: string;
  content: string;
  thought?: string;
  truncated?: boolean;
}

export interface EngagementInfo {
  id: string;
  name: string;
  description: string;
  db_path: string;
  evidence_dir: string;
  scope_path: string;
  created_at: number;
  active: boolean;
}

export const DAEMON_URL =
  import.meta.env.VITE_CRENEL_DAEMON_URL ?? "http://127.0.0.1:47821";

let cachedCsrfToken: string | null = null;
let csrfPromise: Promise<string | null> | null = null;

export async function initCsrfToken(): Promise<string | null> {
  if (cachedCsrfToken) return cachedCsrfToken;
  if (csrfPromise) return csrfPromise;
  csrfPromise = (async () => {
    try {
      const tauriInvoke = (
        window as unknown as {
          __TAURI_INTERNALS__?: { invoke?: (cmd: string) => Promise<unknown> };
        }
      ).__TAURI_INTERNALS__?.invoke;
      if (typeof tauriInvoke === "function") {
        const tok = await tauriInvoke("get_csrf_token");
        if (typeof tok === "string" && tok.trim()) {
          cachedCsrfToken = tok.trim();
          return cachedCsrfToken;
        }
      }
    } catch {
      // Browser dev fallback (no Tauri IPC available)
    }
    return null;
  })();
  return csrfPromise;
}

/**
 * Shared daemon fetch helper. Automatically attaches `x-crenel-csrf-token`
 * on mutating HTTP requests when running inside the Tauri desktop shell.
 */
export async function apiFetch(input: string, init?: RequestInit): Promise<Response> {
  const method = (init?.method ?? "GET").toUpperCase();
  const isMutating = ["POST", "PUT", "PATCH", "DELETE"].includes(method);
  const headers = new Headers(init?.headers ?? {});
  if (isMutating) {
    const tok = await initCsrfToken();
    if (tok && !headers.has("x-crenel-csrf-token")) {
      headers.set("x-crenel-csrf-token", tok);
    }
  }
  return fetch(input, { ...init, headers });
}

export async function getHealth(): Promise<HealthStatus> {
  const r = await apiFetch(`${DAEMON_URL}/api/health`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function getSettings(): Promise<AppSettings> {
  const r = await apiFetch(`${DAEMON_URL}/api/settings`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function putSettings(next: AppSettings): Promise<AppSettings> {
  const r = await apiFetch(`${DAEMON_URL}/api/settings`, {
    method: "PUT",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(next),
  });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function getProviders(): Promise<ProviderConfig[]> {
  const r = await apiFetch(`${DAEMON_URL}/api/providers`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function updateProvider(
  id: ProviderId,
  patch: Partial<Pick<ProviderConfig, "base_url" | "headers" | "enabled" | "display_name">>
): Promise<ProviderConfig> {
  const r = await apiFetch(`${DAEMON_URL}/api/providers/${id}`, {
    method: "PUT",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(patch),
  });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function setProviderKey(id: ProviderId, apiKey: string): Promise<ProviderConfig> {
  const r = await apiFetch(`${DAEMON_URL}/api/providers/${id}/key`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ api_key: apiKey }),
  });
  if (!r.ok) throw new Error(await r.text());
  return r.json();
}

export async function deleteProviderKey(id: ProviderId): Promise<ProviderConfig> {
  const r = await apiFetch(`${DAEMON_URL}/api/providers/${id}/key`, { method: "DELETE" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function testProvider(id: ProviderId): Promise<TestConnectionResult> {
  const r = await apiFetch(`${DAEMON_URL}/api/providers/${id}/test`, { method: "POST" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function getModels(): Promise<ModelCatalogItem[]> {
  const r = await apiFetch(`${DAEMON_URL}/api/models`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return (await r.json()).models ?? [];
}

export async function getUsage(): Promise<UsageSummary> {
  const r = await apiFetch(`${DAEMON_URL}/api/usage`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

// --- S4-P1c Isolated Engagements ---
export async function listEngagements(): Promise<{
  active_engagement_id: string;
  engagements: EngagementInfo[];
}> {
  const r = await apiFetch(`${DAEMON_URL}/api/engagements`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function createEngagement(
  name: string,
  description = ""
): Promise<EngagementInfo> {
  const r = await apiFetch(`${DAEMON_URL}/api/engagements`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ name, description }),
  });
  if (!r.ok) throw new Error(await r.text());
  return r.json();
}

export async function activateEngagement(id: string): Promise<EngagementInfo> {
  const r = await apiFetch(`${DAEMON_URL}/api/engagements/${encodeURIComponent(id)}/activate`, {
    method: "POST",
  });
  if (!r.ok) throw new Error(await r.text());
  return r.json();
}

// --- L2 Projects ---
export async function listProjects(): Promise<Project[]> {
  const r = await apiFetch(`${DAEMON_URL}/api/projects`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function createProject(name: string, rootPath: string): Promise<Project> {
  const r = await apiFetch(`${DAEMON_URL}/api/projects`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ name, root_path: rootPath }),
  });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

// --- L2 Conversations ---
export async function listConversations(opts?: {
  includeArchived?: boolean;
  projectId?: string | null;
  q?: string;
}): Promise<Conversation[]> {
  const p = new URLSearchParams();
  if (opts?.includeArchived) p.set("include_archived", "true");
  if (opts?.projectId) p.set("project_id", opts.projectId);
  if (opts?.q) p.set("q", opts.q);
  const qs = p.toString();
  const r = await fetch(`${DAEMON_URL}/api/conversations${qs ? `?${qs}` : ""}`, {
    cache: "no-store",
  });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function createConversation(input?: {
  title?: string;
  project_id?: string | null;
  provider_id?: ProviderId;
  model_id?: string;
  effort?: EffortLevel;
}): Promise<Conversation> {
  const r = await apiFetch(`${DAEMON_URL}/api/conversations`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(input ?? {}),
  });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function patchConversation(
  id: string,
  patch: Partial<Pick<Conversation, "title" | "pinned" | "starred" | "archived" | "provider_id" | "model_id" | "effort">>
): Promise<Conversation> {
  const r = await apiFetch(`${DAEMON_URL}/api/conversations/${id}`, {
    method: "PATCH",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(patch),
  });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function deleteConversation(id: string): Promise<void> {
  await apiFetch(`${DAEMON_URL}/api/conversations/${id}`, { method: "DELETE" });
}

export async function forkConversation(id: string): Promise<Conversation> {
  const r = await apiFetch(`${DAEMON_URL}/api/conversations/${id}/fork`, { method: "POST" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function listMessages(convId: string): Promise<MessageRecord[]> {
  const r = await fetch(`${DAEMON_URL}/api/conversations/${convId}/messages`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function getTranscript(convId: string, full: boolean): Promise<TranscriptEntry[]> {
  const r = await fetch(`${DAEMON_URL}/api/conversations/${convId}/transcript?full=${full}`, {
    cache: "no-store",
  });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function compactConversation(
  convId: string
): Promise<{ compacted: boolean; message?: MessageRecord; reason?: string }> {
  const r = await apiFetch(`${DAEMON_URL}/api/conversations/${convId}/compact`, { method: "POST" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

// --- L2 Artifacts ---
export async function listArtifacts(convId: string): Promise<ArtifactRecord[]> {
  const r = await apiFetch(`${DAEMON_URL}/api/conversations/${convId}/artifacts`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function createArtifact(input: {
  conv_id: string;
  title: string;
  kind: string;
  content: string;
  request_feedback?: boolean;
}): Promise<ArtifactRecord> {
  const r = await apiFetch(`${DAEMON_URL}/api/artifacts`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(input),
  });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function patchArtifactStatus(id: string, status: string): Promise<void> {
  await apiFetch(`${DAEMON_URL}/api/artifacts/${id}`, {
    method: "PATCH",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ status }),
  });
}

export async function deleteArtifact(id: string): Promise<void> {
  await apiFetch(`${DAEMON_URL}/api/artifacts/${id}`, { method: "DELETE" });
}

export async function stopStream(sessionId: string): Promise<void> {
  await apiFetch(`${DAEMON_URL}/api/chat/stop/${sessionId}`, { method: "POST" });
}

export interface StreamHandlers {
  onDlp?: (info: { redactions: number; categories: string[] }) => void;
  onFallback?: (info: { provider_id: ProviderId; model: string }) => void;
  onThought?: (delta: string) => void;
  onText?: (delta: string) => void;
  onUsage?: (u: { input_tokens: number; output_tokens: number; estimated_cost_usd: number }) => void;
  onError?: (err: { code: string; message: string }) => void;
  onFinish?: (reason: string) => void;
}

export async function streamChat(
  payload: {
    conv_id?: string;
    session_id: string;
    provider_id: ProviderId;
    model: string;
    effort: EffortLevel;
    messages: { role: string; content: string }[];
    attachments?: AttachmentMeta[];
    use_fallback: boolean;
  },
  handlers: StreamHandlers,
  signal?: AbortSignal
): Promise<void> {
  const r = await apiFetch(`${DAEMON_URL}/api/chat/stream`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
    signal,
  });
  if (!r.ok || !r.body) throw new Error(`Stream failed: HTTP ${r.status}`);

  const reader = r.body.getReader();
  const dec = new TextDecoder();
  let buf = "";

  const dispatch = (block: string) => {
    let ev = "message";
    const dataLines: string[] = [];
    for (const line of block.split("\n")) {
      if (line.startsWith("event:")) ev = line.slice(6).trim();
      else if (line.startsWith("data:")) dataLines.push(line.slice(5).trim());
    }
    if (!dataLines.length) return;
    try {
      const data = JSON.parse(dataLines.join("\n"));
      if (ev === "dlp") handlers.onDlp?.(data);
      else if (ev === "fallback") handlers.onFallback?.(data);
      else if (ev === "thought") handlers.onThought?.(data.delta ?? "");
      else if (ev === "text") handlers.onText?.(data.delta ?? "");
      else if (ev === "usage") handlers.onUsage?.(data);
      else if (ev === "error") handlers.onError?.(data);
      else if (ev === "finish") handlers.onFinish?.(data.reason ?? "stop");
    } catch {
      // Ignore malformed chunk
    }
  };

  while (true) {
    const { done, value } = await reader.read();
    if (done) break;
    buf += dec.decode(value, { stream: true });
    let idx: number;
    while ((idx = buf.indexOf("\n\n")) !== -1) {
      const block = buf.slice(0, idx);
      buf = buf.slice(idx + 2);
      if (block.trim()) dispatch(block);
    }
  }
  if (buf.trim()) dispatch(buf);
}
