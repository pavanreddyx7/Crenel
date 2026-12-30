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

export interface ChatTurn {
  id: string;
  role: "user" | "assistant";
  content: string;
  thought?: string;
  provider_id?: ProviderId;
  model?: string;
  cost_usd?: number;
  tokens?: { in: number; out: number };
  error?: { code: string; message: string };
  dlp_redactions?: number;
  fallback_from?: string;
}

export const DAEMON_URL =
  import.meta.env.VITE_CRENEL_DAEMON_URL ?? "http://127.0.0.1:47821";

export async function getHealth(): Promise<HealthStatus> {
  const r = await fetch(`${DAEMON_URL}/api/health`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function getSettings(): Promise<AppSettings> {
  const r = await fetch(`${DAEMON_URL}/api/settings`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function putSettings(next: AppSettings): Promise<AppSettings> {
  const r = await fetch(`${DAEMON_URL}/api/settings`, {
    method: "PUT",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(next),
  });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function getProviders(): Promise<ProviderConfig[]> {
  const r = await fetch(`${DAEMON_URL}/api/providers`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function updateProvider(
  id: ProviderId,
  patch: Partial<Pick<ProviderConfig, "base_url" | "headers" | "enabled" | "display_name">>
): Promise<ProviderConfig> {
  const r = await fetch(`${DAEMON_URL}/api/providers/${id}`, {
    method: "PUT",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(patch),
  });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function setProviderKey(
  id: ProviderId,
  apiKey: string
): Promise<ProviderConfig> {
  const r = await fetch(`${DAEMON_URL}/api/providers/${id}/key`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ api_key: apiKey }),
  });
  if (!r.ok) throw new Error(await r.text());
  return r.json();
}

export async function deleteProviderKey(id: ProviderId): Promise<ProviderConfig> {
  const r = await fetch(`${DAEMON_URL}/api/providers/${id}/key`, {
    method: "DELETE",
  });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function testProvider(id: ProviderId): Promise<TestConnectionResult> {
  const r = await fetch(`${DAEMON_URL}/api/providers/${id}/test`, {
    method: "POST",
  });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function getModels(): Promise<ModelCatalogItem[]> {
  const r = await fetch(`${DAEMON_URL}/api/models`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  const data = await r.json();
  return data.models ?? [];
}

export async function getUsage(): Promise<UsageSummary> {
  const r = await fetch(`${DAEMON_URL}/api/usage`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function stopStream(sessionId: string): Promise<void> {
  await fetch(`${DAEMON_URL}/api/chat/stop/${sessionId}`, { method: "POST" });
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
    session_id: string;
    provider_id: ProviderId;
    model: string;
    effort: EffortLevel;
    messages: { role: string; content: string }[];
    use_fallback: boolean;
  },
  handlers: StreamHandlers,
  signal?: AbortSignal
): Promise<void> {
  const r = await fetch(`${DAEMON_URL}/api/chat/stream`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
    signal,
  });
  if (!r.ok || !r.body) {
    throw new Error(`Stream failed: HTTP ${r.status}`);
  }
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
