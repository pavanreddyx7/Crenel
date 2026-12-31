import { apiFetch, DAEMON_URL } from "./api";

export interface SubagentRecord {
  id: string;
  role: string;
  prompt: string;
  model: string;
  workspace_mode: string;
  status: string;
  result_summary: string;
  created_at: string;
}

export interface BackgroundTask {
  id: string;
  label: string;
  command: string;
  cwd: string;
  status: string;
  exit_code?: number | null;
  log_tail: string[];
  created_at: string;
}

export interface DiscoveredRule {
  path: string;
  scope: string;
  bytes: number;
  est_tokens: number;
  truncated: boolean;
  demoted_to_pointer: boolean;
  preview: string;
}

export interface DiscoveredSkill {
  name: string;
  description: string;
  path: string;
  scope: string;
}

export interface PluginEntry {
  id: string;
  name: string;
  description: string;
  enabled: boolean;
  kind: string;
}

export interface CustomAgentDef {
  id: string;
  name: string;
  role: string;
  model_hint: string;
  system_prompt: string;
}

export interface McpServerConfig {
  name: string;
  transport: string;
  target: string;
  enabled: boolean;
}

export interface McpToolSchema {
  server: string;
  name: string;
  description: string;
  input_schema: Record<string, unknown>;
  source: string;
}

export interface McpServerStatus {
  name: string;
  transport: string;
  target: string;
  enabled: boolean;
  connected: boolean;
  tool_count: number;
  tools: McpToolSchema[];
  last_error?: string | null;
}

async function ensureOk<T>(r: Response): Promise<T> {
  if (!r.ok) {
    const txt = await r.text().catch(() => "");
    throw new Error(txt || `HTTP ${r.status}`);
  }
  return r.json() as Promise<T>;
}

export interface HookDef {
  event: string;
  command: string;
}

export interface CustomizationsSnapshot {
  rules: DiscoveredRule[];
  total_rule_tokens: number;
  rules_budget_tokens: number;
  skills: DiscoveredSkill[];
  plugins: PluginEntry[];
  agents: CustomAgentDef[];
  mcp_servers: McpServerConfig[];
  hooks: HookDef[];
}

export interface AutomationRun {
  id: string;
  ts: string;
  status: string;
  summary: string;
}

export interface Automation {
  id: string;
  display_name: string;
  cron_expr: string;
  prompt: string;
  reuse_conv: boolean;
  enabled: boolean;
  last_run_at?: string | null;
  last_status?: string | null;
  runs: AutomationRun[];
}

export async function listSubagents(): Promise<SubagentRecord[]> {
  const r = await fetch(`${DAEMON_URL}/api/subagents`, { cache: "no-store" });
  return ensureOk(r);
}
export async function spawnSubagent(input: { role: string; prompt: string; model: string; workspace_mode: string }): Promise<SubagentRecord> {
  const r = await apiFetch(`${DAEMON_URL}/api/subagents`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(input) });
  return ensureOk(r);
}
export async function stopSubagent(id: string): Promise<void> {
  const r = await apiFetch(`${DAEMON_URL}/api/subagents/${id}/stop`, { method: "POST" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
}
export async function deleteSubagent(id: string): Promise<void> {
  const r = await apiFetch(`${DAEMON_URL}/api/subagents/${id}`, { method: "DELETE" });
  if (!r.ok && r.status !== 204) throw new Error(`HTTP ${r.status}`);
}

export async function listTasks(): Promise<BackgroundTask[]> {
  const r = await fetch(`${DAEMON_URL}/api/tasks`, { cache: "no-store" });
  return ensureOk(r);
}
export async function spawnTask(input: { label: string; command: string; cwd: string }): Promise<BackgroundTask> {
  const r = await apiFetch(`${DAEMON_URL}/api/tasks`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(input) });
  return ensureOk(r);
}
export async function killTask(id: string): Promise<void> {
  const r = await apiFetch(`${DAEMON_URL}/api/tasks/${id}/kill`, { method: "POST" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
}

export async function getCustomizations(root: string): Promise<CustomizationsSnapshot> {
  const r = await fetch(`${DAEMON_URL}/api/customizations?root=${encodeURIComponent(root)}`, { cache: "no-store" });
  return ensureOk(r);
}
export async function togglePlugin(id: string, enabled: boolean): Promise<PluginEntry[]> {
  const r = await apiFetch(`${DAEMON_URL}/api/customizations/plugins/toggle`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ id, enabled }) });
  return ensureOk(r);
}
export async function addMcp(input: { name: string; transport: string; target: string }): Promise<McpServerConfig[]> {
  const r = await apiFetch(`${DAEMON_URL}/api/customizations/mcp`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(input) });
  return ensureOk(r);
}
export async function deleteMcp(name: string): Promise<void> {
  const r = await apiFetch(`${DAEMON_URL}/api/customizations/mcp/${encodeURIComponent(name)}`, { method: "DELETE" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
}
export async function getMcpStatus(): Promise<McpServerStatus[]> {
  const r = await fetch(`${DAEMON_URL}/api/customizations/mcp/status`, { cache: "no-store" });
  return ensureOk(r);
}
export async function connectMcp(name: string): Promise<McpServerStatus> {
  const r = await apiFetch(`${DAEMON_URL}/api/customizations/mcp/${encodeURIComponent(name)}/connect`, { method: "POST" });
  return ensureOk(r);
}
export async function disconnectMcp(name: string): Promise<void> {
  const r = await apiFetch(`${DAEMON_URL}/api/customizations/mcp/${encodeURIComponent(name)}/disconnect`, { method: "POST" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
}
export async function callMcpTool(server: string, tool_name: string, args: Record<string, unknown>): Promise<{ server: string; tool_name: string; output: string }> {
  const r = await apiFetch(`${DAEMON_URL}/api/customizations/mcp/${encodeURIComponent(server)}/call`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ tool_name, arguments: args }),
  });
  return ensureOk(r);
}
export async function addCustomAgent(input: { name: string; role: string; model_hint: string; system_prompt: string }): Promise<CustomAgentDef[]> {
  const r = await apiFetch(`${DAEMON_URL}/api/customizations/agents`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(input) });
  return ensureOk(r);
}
export async function deleteCustomAgent(id: string): Promise<void> {
  const r = await apiFetch(`${DAEMON_URL}/api/customizations/agents/${id}`, { method: "DELETE" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
}
export async function createSkill(input: { root: string; name: string; description: string; instructions: string }): Promise<DiscoveredSkill> {
  const r = await apiFetch(`${DAEMON_URL}/api/customizations/skills`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(input) });
  return ensureOk(r);
}

export async function listAutomations(): Promise<Automation[]> {
  const r = await fetch(`${DAEMON_URL}/api/automations`, { cache: "no-store" });
  return ensureOk(r);
}
export async function createAutomation(input: { display_name: string; cron_expr: string; prompt: string; reuse_conv: boolean }): Promise<Automation> {
  const r = await apiFetch(`${DAEMON_URL}/api/automations`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(input) });
  return ensureOk(r);
}
export async function setAutomationEnabled(id: string, enabled: boolean): Promise<Automation> {
  const r = await apiFetch(`${DAEMON_URL}/api/automations/${id}/${enabled ? "enable" : "disable"}`, { method: "POST" });
  return ensureOk(r);
}
export async function testRunAutomation(id: string): Promise<Automation> {
  const r = await apiFetch(`${DAEMON_URL}/api/automations/${id}/run`, { method: "POST" });
  return ensureOk(r);
}
export async function deleteAutomation(id: string): Promise<void> {
  const r = await apiFetch(`${DAEMON_URL}/api/automations/${id}`, { method: "DELETE" });
  if (!r.ok && r.status !== 204) throw new Error(`HTTP ${r.status}`);
}
