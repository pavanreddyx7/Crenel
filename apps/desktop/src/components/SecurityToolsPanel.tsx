import React from "react";
import {
  X,
  RefreshCw,
  ShieldCheck,
  ShieldAlert,
  Play,
  Square,
  AlertTriangle,
  Box,
  Clock,
} from "lucide-react";
import {
  cancelJob,
  checkScope,
  getScope,
  ingestJobOutput,
  listJobs,
  listTools,
  putScope,
  startJob,
  type RiskTier,
  type ScopeDecision,
  type ScopePolicy,
  type ToolJob,
  type ToolSpec,
} from "../lib/s2Api";

type RuntimeChoice = "auto" | "bubblewrap" | "podman" | "docker";
type EgressPolicyChoice = "scope_only" | "none";

interface ExtendedToolJob extends ToolJob {
  runtime_used?: "bubblewrap" | "podman" | "docker" | "direct";
  egress_policy?: EgressPolicyChoice;
  egress_blocked_count?: number;
  egress_blocked_hosts?: string[];
  timed_out?: boolean;
  truncated?: boolean;
  timeout_sec?: number;
  memory_mb?: number;
  isolation_note?: string;
}

const ALL_TIERS: RiskTier[] = ["passive", "active_safe", "intrusive", "exploit_verify"];
const RUNTIME_OPTIONS: RuntimeChoice[] = ["auto", "bubblewrap", "podman", "docker"];

export function SecurityToolsPanel({ onClose }: { onClose: () => void }) {
  const [tab, setTab] = React.useState<"scope" | "tools" | "jobs">("tools");
  const [scope, setScope] = React.useState<ScopePolicy | null>(null);
  const [domainsTxt, setDomainsTxt] = React.useState("");
  const [cidrsTxt, setCidrsTxt] = React.useState("");
  const [excludedTxt, setExcludedTxt] = React.useState("");
  const [testTarget, setTestTarget] = React.useState("http://127.0.0.1:8080/health");
  const [testDec, setTestDec] = React.useState<ScopeDecision | null>(null);

  const [tools, setTools] = React.useState<ToolSpec[]>([]);
  const [catFilter, setCatFilter] = React.useState("all");
  const [installedOnly, setInstalledOnly] = React.useState(false);
  const [runTool, setRunTool] = React.useState<ToolSpec | null>(null);
  const [runTarget, setRunTarget] = React.useState("http://127.0.0.1:8080");
  const [runArgs, setRunArgs] = React.useState("-I http://127.0.0.1:8080");
  const [runRuntime, setRunRuntime] = React.useState<RuntimeChoice>("auto");
  const [runEgress, setRunEgress] = React.useState<EgressPolicyChoice>("scope_only");
  const [runTimeoutSec, setRunTimeoutSec] = React.useState(120);
  const [runMemoryMB, setRunMemoryMB] = React.useState(512);

  const [jobs, setJobs] = React.useState<ExtendedToolJob[]>([]);
  const [msg, setMsg] = React.useState<string | null>(null);
  const [err, setErr] = React.useState<string | null>(null);

  const loadAll = React.useCallback(async () => {
    try {
      const sc = await getScope();
      setScope(sc);
      setDomainsTxt(sc.allowed_domains.join("\n"));
      setCidrsTxt(sc.allowed_cidrs.join("\n"));
      setExcludedTxt(sc.excluded_paths.join("\n"));
    } catch (e) {
      setErr(String(e));
    }
    try {
      const [tl, jb] = await Promise.all([listTools(false), listJobs()]);
      setTools(tl.tools);
      setJobs(jb.jobs as ExtendedToolJob[]);
    } catch {
      // Fabric may be offline; scope still works via Rust crenel-scope.
    }
  }, []);

  React.useEffect(() => {
    void loadAll();
    const id = window.setInterval(() => {
      void listJobs()
        .then((r) => setJobs(r.jobs as ExtendedToolJob[]))
        .catch(() => {});
    }, 2500);
    return () => window.clearInterval(id);
  }, [loadAll]);

  const splitLines = (s: string) =>
    s
      .split(/\r?\n/)
      .map((x) => x.trim())
      .filter(Boolean);

  const saveScope = async () => {
    if (!scope) return;
    setErr(null);
    try {
      const next: ScopePolicy = {
        ...scope,
        allowed_domains: splitLines(domainsTxt),
        allowed_cidrs: splitLines(cidrsTxt),
        excluded_paths: splitLines(excludedTxt),
      };
      const res = await putScope(next);
      setScope(res.scope);
      setMsg(res.fabric_synced ? "Scope saved & synced to Go fabric." : "Scope saved locally (fabric offline).");
    } catch (e) {
      setErr(String(e));
    }
  };

  const handleRun = async () => {
    if (!runTool) return;
    setErr(null);
    try {
      const args = runArgs.trim() ? runArgs.trim().split(/\s+/) : [];
      const timeoutSec = Math.max(1, Math.min(3600, Math.round(Number(runTimeoutSec) || 120)));
      const memoryMB = Math.max(64, Math.min(8192, Math.round(Number(runMemoryMB) || 512)));
      const payload = {
        tool_id: runTool.id,
        target: runTarget,
        args,
        risk_tier: runTool.risk_tier,
        runtime: runRuntime,
        timeout_sec: timeoutSec,
        memory_mb: memoryMB,
        egress_policy: runEgress,
      };
      const job = (await startJob(payload as Parameters<typeof startJob>[0])) as ExtendedToolJob;
      setJobs((prev) => [job, ...prev]);
      setRunTool(null);
      setTab("jobs");
      setMsg(
        `Started ${job.binary} (${job.id}) via ${job.runtime_used ?? runRuntime}`
      );
    } catch (e) {
      setErr(String(e));
    }
  };

  const filteredTools = tools.filter((t) => {
    if (installedOnly && !t.installed) return false;
    if (catFilter !== "all" && t.category !== catFilter) return false;
    return true;
  });

  const installedCount = tools.filter((t) => t.installed).length;

  return (
    <section
      className="flex h-full w-[480px] max-w-[50vw] shrink-0 flex-col border-l"
      style={{ backgroundColor: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
    >
      <div className="flex h-11 items-center justify-between border-b px-3" style={{ borderColor: "var(--border-subtle)" }}>
        <div className="flex items-center gap-2">
          <ShieldCheck className="h-4 w-4" style={{ color: "var(--accent)" }} />
          <span className="text-[12.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
            Scope & Security Tools
          </span>
        </div>
        <button type="button" onClick={onClose} className="rounded p-1" style={{ color: "var(--text-muted)" }}>
          <X className="h-4 w-4" />
        </button>
      </div>

      <div className="flex items-center gap-1 border-b px-3 py-1.5" style={{ borderColor: "var(--border-subtle)" }}>
        {(
          [
            ["tools", `Tools (${installedCount}/${tools.length})`],
            ["scope", "Scope Gate"],
            ["jobs", `Jobs (${jobs.length})`],
          ] as const
        ).map(([id, label]) => (
          <button
            key={id}
            type="button"
            onClick={() => setTab(id)}
            className="rounded-md px-2.5 py-1 text-[11.5px] font-medium"
            style={{
              backgroundColor: tab === id ? "var(--accent-soft)" : "transparent",
              color: tab === id ? "var(--text-primary)" : "var(--text-muted)",
            }}
          >
            {label}
          </button>
        ))}
      </div>

      {(err || msg) && (
        <div
          className="border-b px-3 py-1.5 text-[11px]"
          style={{
            borderColor: "var(--border-subtle)",
            color: err ? "var(--status-err)" : "var(--status-ok)",
            backgroundColor: "var(--bg-elevated)",
          }}
        >
          {err ?? msg}
        </div>
      )}

      {tab === "scope" && scope && (
        <div className="flex flex-1 flex-col gap-2.5 overflow-y-auto p-3 text-[12px]">
          <div>
            <label className="text-[11px] font-semibold" style={{ color: "var(--text-muted)" }}>Engagement Name</label>
            <input
              value={scope.engagement_name}
              onChange={(e) => setScope({ ...scope, engagement_name: e.target.value })}
              className="mt-1 w-full rounded px-2 py-1.5 outline-none"
              style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
            />
          </div>
          <div>
            <label className="text-[11px] font-semibold" style={{ color: "var(--text-muted)" }}>Allowed Domains (one per line, supports *.example.com)</label>
            <textarea
              rows={3}
              value={domainsTxt}
              onChange={(e) => setDomainsTxt(e.target.value)}
              className="mt-1 w-full rounded p-2 font-mono text-[11px] outline-none"
              style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
            />
          </div>
          <div>
            <label className="text-[11px] font-semibold" style={{ color: "var(--text-muted)" }}>Allowed CIDRs (IPv4 / IPv6)</label>
            <textarea
              rows={2}
              value={cidrsTxt}
              onChange={(e) => setCidrsTxt(e.target.value)}
              className="mt-1 w-full rounded p-2 font-mono text-[11px] outline-none"
              style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
            />
          </div>
          <div>
            <label className="text-[11px] font-semibold" style={{ color: "var(--text-muted)" }}>Excluded Path Prefixes</label>
            <textarea
              rows={2}
              value={excludedTxt}
              onChange={(e) => setExcludedTxt(e.target.value)}
              className="mt-1 w-full rounded p-2 font-mono text-[11px] outline-none"
              style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
            />
          </div>
          <div>
            <label className="text-[11px] font-semibold" style={{ color: "var(--text-muted)" }}>Allowed Risk Tiers</label>
            <div className="mt-1 flex flex-wrap gap-2">
              {ALL_TIERS.map((tier) => {
                const checked = scope.allowed_risk_tiers.includes(tier);
                return (
                  <label key={tier} className="inline-flex cursor-pointer items-center gap-1 rounded px-2 py-1 text-[11px]" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}>
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={(e) => {
                        const next = e.target.checked
                          ? [...scope.allowed_risk_tiers, tier]
                          : scope.allowed_risk_tiers.filter((x) => x !== tier);
                        setScope({ ...scope, allowed_risk_tiers: next });
                      }}
                    />
                    {tier}
                  </label>
                );
              })}
            </div>
          </div>
          <label className="inline-flex items-center gap-2 text-[11.5px]" style={{ color: "var(--text-secondary)" }}>
            <input
              type="checkbox"
              checked={scope.block_out_of_scope}
              onChange={(e) => setScope({ ...scope, block_out_of_scope: e.target.checked })}
            />
            Hard-block out-of-scope proxy traffic (403 Forbidden)
          </label>
          <button
            type="button"
            onClick={() => void saveScope()}
            className="rounded-lg px-3 py-1.5 font-semibold"
            style={{ backgroundColor: "var(--accent)", color: "var(--bg-base)" }}
          >
            Save & Sync Scope Policy
          </button>

          <div className="mt-2 rounded-lg p-2.5" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}>
            <div className="mb-1.5 text-[11px] font-semibold" style={{ color: "var(--text-muted)" }}>Test Target Against Scope Gate</div>
            <div className="flex gap-1.5">
              <input
                value={testTarget}
                onChange={(e) => setTestTarget(e.target.value)}
                className="flex-1 rounded px-2 py-1 font-mono text-[11px] outline-none"
                style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
              />
              <button
                type="button"
                onClick={() => void checkScope(testTarget, "active_safe").then(setTestDec)}
                className="rounded px-2.5 py-1 text-[11px] font-medium"
                style={{ backgroundColor: "var(--accent-soft)", color: "var(--text-primary)" }}
              >
                Check
              </button>
            </div>
            {testDec && (
              <div className="mt-1.5 flex items-center gap-1.5 text-[11px]" style={{ color: testDec.allowed ? "var(--status-ok)" : "var(--status-err)" }}>
                {testDec.allowed ? <ShieldCheck className="h-3.5 w-3.5" /> : <ShieldAlert className="h-3.5 w-3.5" />}
                <span>{testDec.allowed ? "ALLOWED" : "BLOCKED"}: {testDec.reason}</span>
              </div>
            )}
          </div>
        </div>
      )}

      {tab === "tools" && (
        <div className="flex flex-1 flex-col overflow-hidden">
          <div className="flex items-center justify-between gap-2 border-b p-2" style={{ borderColor: "var(--border-subtle)" }}>
            <select
              value={catFilter}
              onChange={(e) => setCatFilter(e.target.value)}
              className="rounded px-2 py-1 text-[11.5px] outline-none"
              style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}
            >
              <option value="all">All categories</option>
              <option value="recon">Recon</option>
              <option value="web">Web</option>
              <option value="api">API</option>
              <option value="network">Network</option>
              <option value="sast">SAST</option>
              <option value="secrets">Secrets</option>
              <option value="cloud">Cloud</option>
              <option value="binary">Binary</option>
              <option value="dfir">DFIR</option>
            </select>
            <label className="inline-flex items-center gap-1 text-[11px]" style={{ color: "var(--text-muted)" }}>
              <input type="checkbox" checked={installedOnly} onChange={(e) => setInstalledOnly(e.target.checked)} />
              Installed only
            </label>
            <button
              type="button"
              onClick={() => void listTools(true).then((r) => setTools(r.tools)).catch((e) => setErr(String(e)))}
              className="rounded p-1"
              style={{ color: "var(--text-secondary)", border: "1px solid var(--border-subtle)" }}
              title="Re-scan PATH"
            >
              <RefreshCw className="h-3.5 w-3.5" />
            </button>
          </div>

          <div className="flex-1 space-y-1.5 overflow-y-auto p-2.5">
            {filteredTools.length === 0 && (
              <div className="p-4 text-center text-[12px]" style={{ color: "var(--text-muted)" }}>
                Start <code>crenel-fabric-go</code> to auto-discover native Kali tools.
              </div>
            )}
            {filteredTools.map((t) => (
              <div key={t.id} className="rounded-lg p-2.5" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}>
                <div className="flex items-center justify-between gap-2">
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <span className="text-[12.5px] font-semibold" style={{ color: "var(--text-primary)" }}>{t.name}</span>
                      <span className="rounded px-1.5 py-0.5 font-mono text-[9.5px]" style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-muted)" }}>
                        {t.category}
                      </span>
                      <span className="rounded px-1.5 py-0.5 font-mono text-[9.5px]" style={{ backgroundColor: "var(--accent-soft)", color: "var(--accent)" }}>
                        {t.risk_tier}
                      </span>
                    </div>
                    <p className="mt-0.5 text-[11px]" style={{ color: "var(--text-secondary)" }}>{t.description}</p>
                    {t.installed && t.version && (
                      <p className="mt-0.5 truncate font-mono text-[10px]" style={{ color: "var(--text-muted)" }}>{t.version}</p>
                    )}
                  </div>
                  {t.installed ? (
                    <button
                      type="button"
                      onClick={() => {
                        setRunTool(t);
                        let host = runTarget;
                        try {
                          host = new URL(runTarget).hostname || runTarget;
                        } catch {
                          host = runTarget.replace(/^https?:\/\//i, "").split("/")[0] || runTarget;
                        }
                        const tpl = t.default_args || "";
                        setRunArgs(tpl.replace(/\{target\}/g, runTarget).replace(/\{host\}/g, host));
                      }}
                      className="inline-flex shrink-0 items-center gap-1 rounded px-2 py-1 text-[11px] font-medium"
                      style={{ backgroundColor: "var(--accent)", color: "var(--bg-base)" }}
                    >
                      <Play className="h-3 w-3" /> Run
                    </button>
                  ) : (
                    <span className="shrink-0 font-mono text-[10px]" style={{ color: "var(--text-muted)" }}>missing</span>
                  )}
                </div>
              </div>
            ))}
          </div>

          {runTool && (
            <div className="space-y-2 border-t p-3" style={{ borderColor: "var(--border-subtle)", backgroundColor: "var(--bg-elevated)" }}>
              <div className="flex items-center justify-between text-[12px] font-semibold" style={{ color: "var(--text-primary)" }}>
                <span>Run {runTool.name} (scope-checked)</span>
                <button type="button" onClick={() => setRunTool(null)} style={{ color: "var(--text-muted)" }}>
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
              <input
                value={runTarget}
                onChange={(e) => setRunTarget(e.target.value)}
                placeholder="Authorized target URL or host"
                className="w-full rounded px-2 py-1 font-mono text-[11px] outline-none"
                style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
              />
              <div className="grid grid-cols-2 gap-1.5 text-[10.5px]">
                <label className="flex flex-col gap-0.5" style={{ color: "var(--text-muted)" }}>
                  <span>Runtime</span>
                  <select
                    aria-label="Execution runtime"
                    value={runRuntime}
                    onChange={(e) => setRunRuntime(e.target.value as RuntimeChoice)}
                    className="rounded px-2 py-1 font-mono text-[11px] outline-none"
                    style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
                  >
                    {RUNTIME_OPTIONS.map((rt) => (
                      <option key={rt} value={rt}>
                        {rt}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="flex flex-col gap-0.5" style={{ color: "var(--text-muted)" }}>
                  <span>Egress Policy</span>
                  <select
                    aria-label="Egress policy"
                    value={runEgress}
                    onChange={(e) => setRunEgress(e.target.value as EgressPolicyChoice)}
                    className="rounded px-2 py-1 font-mono text-[11px] outline-none"
                    style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
                  >
                    <option value="scope_only">scope_only</option>
                    <option value="none">none (offline)</option>
                  </select>
                </label>
                <label className="flex flex-col gap-0.5" style={{ color: "var(--text-muted)" }}>
                  <span>Timeout (sec)</span>
                  <input
                    type="number"
                    min={1}
                    max={3600}
                    value={runTimeoutSec}
                    onChange={(e) => setRunTimeoutSec(Number(e.target.value))}
                    className="rounded px-2 py-1 font-mono text-[11px] outline-none"
                    style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
                  />
                </label>
                <label className="flex flex-col gap-0.5" style={{ color: "var(--text-muted)" }}>
                  <span>Memory Cap (MB)</span>
                  <input
                    type="number"
                    min={64}
                    max={8192}
                    step={64}
                    value={runMemoryMB}
                    onChange={(e) => setRunMemoryMB(Number(e.target.value))}
                    className="rounded px-2 py-1 font-mono text-[11px] outline-none"
                    style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
                  />
                </label>
              </div>
              <div className="flex gap-1.5">
                <input
                  value={runArgs}
                  onChange={(e) => setRunArgs(e.target.value)}
                  placeholder="Arguments (no shell interpolation)"
                  className="flex-1 rounded px-2 py-1 font-mono text-[11px] outline-none"
                  style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
                />
                <button
                  type="button"
                  onClick={() => void handleRun()}
                  className="rounded px-3 py-1 text-[11px] font-semibold"
                  style={{ backgroundColor: "var(--accent)", color: "var(--bg-base)" }}
                >
                  Launch
                </button>
              </div>
            </div>
          )}
        </div>
      )}

      {tab === "jobs" && (
        <div className="flex-1 space-y-2 overflow-y-auto p-2.5">
          {jobs.length === 0 && (
            <div className="p-4 text-center text-[12px]" style={{ color: "var(--text-muted)" }}>
              No tool jobs launched yet.
            </div>
          )}
          {jobs.map((j) => {
            const blockedCount = j.egress_blocked_count ?? 0;
            const blockedHosts = j.egress_blocked_hosts ?? [];
            const isDirect = j.runtime_used === "direct";
            return (
              <div key={j.id} className="rounded-lg p-2.5" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}>
                <div className="flex items-center justify-between gap-2 text-[11.5px]">
                  <span className="min-w-0 truncate font-mono font-semibold" style={{ color: "var(--text-primary)" }}>
                    {j.binary} → {j.target}
                  </span>
                  <div className="flex shrink-0 items-center gap-1.5">
                    <span
                      className="font-mono text-[10px]"
                      style={{
                        color:
                          j.status === "completed"
                            ? "var(--status-ok)"
                            : j.status === "running"
                              ? "var(--accent)"
                              : "var(--status-err)",
                      }}
                    >
                      {j.status}
                    </span>
                    {j.status !== "running" && j.output && (
                      <button
                        type="button"
                        onClick={() =>
                          void ingestJobOutput(j.id)
                            .then((r) => setMsg(`Parsed ${r.format}: ${r.created} new, ${r.deduplicated} dup`))
                            .catch((e) => setErr(String(e)))
                        }
                        className="rounded px-1.5 py-0.5 text-[10px]"
                        style={{ backgroundColor: "var(--accent-soft)", color: "var(--text-primary)", border: "1px solid var(--border-subtle)" }}
                        title="Auto-parse output into Findings DB"
                      >
                        → Findings
                      </button>
                    )}
                    {j.status === "running" && (
                      <button
                        type="button"
                        onClick={() =>
                          void cancelJob(j.id)
                            .then(() => setMsg(`Cancelled job ${j.id}`))
                            .catch((e) => setErr(String(e)))
                        }
                        className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-medium"
                        style={{ color: "var(--status-err)", border: "1px solid var(--border-subtle)", backgroundColor: "var(--bg-surface)" }}
                        title="Cancel job"
                      >
                        <Square className="h-2.5 w-2.5 fill-current" />
                        Cancel
                      </button>
                    )}
                  </div>
                </div>

                <div className="mt-1.5 flex flex-wrap items-center gap-1.5 font-mono text-[9.5px]">
                  {j.runtime_used && (
                    <span
                      className="inline-flex items-center gap-1 rounded px-1.5 py-0.5"
                      style={{
                        backgroundColor: "var(--bg-surface)",
                        border: "1px solid var(--border-subtle)",
                        color: isDirect ? "var(--status-warn)" : "var(--text-secondary)",
                      }}
                    >
                      <Box className="h-2.5 w-2.5" />
                      {j.runtime_used}
                    </span>
                  )}
                  {j.egress_policy && (
                    <span
                      className="rounded px-1.5 py-0.5"
                      style={{
                        backgroundColor: "var(--bg-surface)",
                        border: "1px solid var(--border-subtle)",
                        color: "var(--text-muted)",
                      }}
                    >
                      egress:{j.egress_policy}
                    </span>
                  )}
                  {j.timed_out && (
                    <span
                      className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 font-semibold"
                      style={{
                        backgroundColor: "var(--bg-surface)",
                        border: "1px solid var(--status-err)",
                        color: "var(--status-err)",
                      }}
                    >
                      <Clock className="h-2.5 w-2.5" />
                      TIMEOUT
                    </span>
                  )}
                  {j.truncated && (
                    <span
                      className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 font-semibold"
                      style={{
                        backgroundColor: "var(--bg-surface)",
                        border: "1px solid var(--status-warn)",
                        color: "var(--status-warn)",
                      }}
                    >
                      <AlertTriangle className="h-2.5 w-2.5" />
                      TRUNCATED (4MiB)
                    </span>
                  )}
                </div>

                {j.isolation_note && (
                  <p className="mt-1 text-[10px]" style={{ color: "var(--status-warn)" }}>
                    {j.isolation_note}
                  </p>
                )}

                {blockedCount > 0 && (
                  <div
                    className="mt-1.5 rounded p-2 text-[10.5px]"
                    style={{
                      backgroundColor: "var(--bg-surface)",
                      border: "1px solid var(--status-err)",
                      color: "var(--status-err)",
                    }}
                  >
                    <div className="flex items-center gap-1 font-semibold">
                      <ShieldAlert className="h-3 w-3 shrink-0" />
                      <span>
                        Blocked out-of-scope egress ({blockedCount} attempt{blockedCount === 1 ? "" : "s"})
                      </span>
                    </div>
                    {blockedHosts.length > 0 && (
                      <ul className="mt-1 max-h-20 space-y-0.5 overflow-y-auto font-mono text-[10px]" style={{ color: "var(--text-secondary)" }}>
                        {blockedHosts.map((host) => (
                          <li key={host} className="truncate">
                            • {host}
                          </li>
                        ))}
                      </ul>
                    )}
                  </div>
                )}

                <pre className="mt-1.5 max-h-40 overflow-auto whitespace-pre-wrap rounded p-2 font-mono text-[10.5px]" style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-secondary)" }}>
                  {j.output || (j.status === "running" ? "Running..." : "(no output)")}
                </pre>
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}
