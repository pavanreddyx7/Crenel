import { apiFetch, DAEMON_URL } from "./api";

export const WS_DAEMON_URL = DAEMON_URL.replace(/^http/, "ws");

export interface TreeEntry {
  path: string;
  name: string;
  is_dir: boolean;
  size: number;
}

export interface GitFileStatus {
  code: string;
  path: string;
}

export interface PendingApproval {
  id: string;
  command: string;
  cwd: string;
  reason: string;
  matched_rule?: string | null;
  sandbox: boolean;
  status: "pending" | "approved" | "denied";
  created_at: number;
}

export interface AuditEntry {
  seq: number;
  ts: string;
  actor: string;
  event_type: string;
  payload_json: string;
  prev_hash: string;
  entry_hash: string;
}

export interface AuditVerify {
  valid: boolean;
  total_entries: number;
  broken_at_seq?: number | null;
  head_hash?: string | null;
}

export interface ExecResult {
  status: "ok" | "error" | "denied" | "approval_required";
  exit_code?: number;
  stdout?: string;
  stderr?: string;
  sandboxed?: boolean;
  duration_ms?: number;
  reason?: string;
  approval?: PendingApproval;
}

export async function fetchFileTree(root: string): Promise<{ root: string; entries: TreeEntry[] }> {
  const r = await fetch(`${DAEMON_URL}/api/files/tree?root=${encodeURIComponent(root)}`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function readFile(root: string, path: string): Promise<{ path: string; content: string; truncated: boolean }> {
  const r = await fetch(
    `${DAEMON_URL}/api/files/read?root=${encodeURIComponent(root)}&path=${encodeURIComponent(path)}`,
    { cache: "no-store" }
  );
  if (!r.ok) throw new Error(await r.text());
  return r.json();
}

export async function writeFile(root: string, path: string, content: string): Promise<void> {
  const r = await apiFetch(`${DAEMON_URL}/api/files/write`, {
    method: "PUT",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ root, path, content }),
  });
  if (!r.ok) throw new Error(await r.text());
}

export async function fetchGitStatus(root: string): Promise<{ is_git: boolean; files: GitFileStatus[] }> {
  const r = await fetch(`${DAEMON_URL}/api/git/status?root=${encodeURIComponent(root)}`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function fetchGitDiff(root: string, path?: string): Promise<string> {
  const qs = `root=${encodeURIComponent(root)}${path ? `&path=${encodeURIComponent(path)}` : ""}`;
  const r = await fetch(`${DAEMON_URL}/api/git/diff?${qs}`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return (await r.json()).diff ?? "";
}

export async function revertGitFile(root: string, path: string): Promise<void> {
  const r = await apiFetch(`${DAEMON_URL}/api/git/revert`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ root, path }),
  });
  if (!r.ok) throw new Error(await r.text());
}

export async function fetchApprovals(): Promise<PendingApproval[]> {
  const r = await fetch(`${DAEMON_URL}/api/approvals`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function decideApproval(id: string, decision: "approve" | "deny"): Promise<{ approval: PendingApproval; exec?: ExecResult }> {
  const r = await apiFetch(`${DAEMON_URL}/api/approvals/${id}/decide`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ decision }),
  });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function execCommand(command: string, cwd: string, sandbox: boolean): Promise<ExecResult> {
  const r = await apiFetch(`${DAEMON_URL}/api/terminal/exec`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ command, cwd, sandbox }),
  });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}

export async function fetchAudit(): Promise<{ verify: AuditVerify; entries: AuditEntry[] }> {
  const r = await fetch(`${DAEMON_URL}/api/audit`, { cache: "no-store" });
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.json();
}
