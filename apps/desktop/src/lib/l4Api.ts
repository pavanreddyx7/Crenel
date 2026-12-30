import { DAEMON_URL } from "./api";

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
  return r.json();
}
export async function spawnSubagent(input: { role: string; prompt: string; model: string; workspace_mode: string }): Promise<SubagentRecord> {
  const r = await fetch(`${DAEMON_URL}/api/subagents`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(input) });
  return r.json();
}
export async function deleteSubagent(id: string): Promise<void> {
  await fetch(`${DAEMON_URL}/api/subagents/${id}`, { method: "DELETE" });
}

export async function listTasks(): Promise<BackgroundTask[]> {
  const r = await fetch(`${DAEMON_URL}/api/tasks`, { cache: "no-store" });
  return r.json();
}
export async function spawnTask(input: { label: string; command: string; cwd: string }): Promise<BackgroundTask> {
  const r = await fetch(`${DAEMON_URL}/api/tasks`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(input) });
  return r.json();
}
export async function killTask(id: string): Promise<void> {
  await fetch(`${DAEMON_URL}/api/tasks/${id}/kill`, { method: "POST" });
}

export async function getCustomizations(root: string): Promise<CustomizationsSnapshot> {
  const r = await fetch(`${DAEMON_URL}/api/customizations?root=${encodeURIComponent(root)}`, { cache: "no-store" });
  return r.json();
}
export async function togglePlugin(id: string, enabled: boolean): Promise<PluginEntry[]> {
  const r = await fetch(`${DAEMON_URL}/api/customizations/plugins/toggle`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ id, enabled }) });
  return r.json();
}
export async function addMcp(input: { name: string; transport: string; target: string }): Promise<McpServerConfig[]> {
  const r = await fetch(`${DAEMON_URL}/api/customizations/mcp`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(input) });
  return r.json();
}
export async function deleteMcp(name: string): Promise<void> {
  await fetch(`${DAEMON_URL}/api/customizations/mcp/${encodeURIComponent(name)}`, { method: "DELETE" });
}
export async function addCustomAgent(input: { name: string; role: string; model_hint: string; system_prompt: string }): Promise<CustomAgentDef[]> {
  const r = await fetch(`${DAEMON_URL}/api/customizations/agents`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(input) });
  return r.json();
}
export async function deleteCustomAgent(id: string): Promise<void> {
  await fetch(`${DAEMON_URL}/api/customizations/agents/${id}`, { method: "DELETE" });
}
export async function createSkill(input: { root: string; name: string; description: string; instructions: string }): Promise<DiscoveredSkill> {
  const r = await fetch(`${DAEMON_URL}/api/customizations/skills`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(input) });
  return r.json();
}

export async function listAutomations(): Promise<Automation[]> {
  const r = await fetch(`${DAEMON_URL}/api/automations`, { cache: "no-store" });
  return r.json();
}
export async function createAutomation(input: { display_name: string; cron_expr: string; prompt: string; reuse_conv: boolean }): Promise<Automation> {
  const r = await fetch(`${DAEMON_URL}/api/automations`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(input) });
  if (!r.ok) throw new Error(await r.text());
  return r.json();
}
export async function setAutomationEnabled(id: string, enabled: boolean): Promise<Automation> {
  const r = await fetch(`${DAEMON_URL}/api/automations/${id}/${enabled ? "enable" : "disable"}`, { method: "POST" });
  return r.json();
}
export async function testRunAutomation(id: string): Promise<Automation> {
  const r = await fetch(`${DAEMON_URL}/api/automations/${id}/run`, { method: "POST" });
  return r.json();
}
export async function deleteAutomation(id: string): Promise<void> {
  await fetch(`${DAEMON_URL}/api/automations/${id}`, { method: "DELETE" });
}
