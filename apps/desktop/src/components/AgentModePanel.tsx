import React from "react";
import { X, Bot, Play, Square, ShieldAlert, ShieldCheck, CheckCircle2, Wrench, Users } from "lucide-react";
import { apiFetch, type ProviderId } from "../lib/api";

const BASE =
  import.meta.env.VITE_CRENEL_DAEMON_URL ??
  import.meta.env.VITE_DAEMON_URL ??
  "http://127.0.0.1:47821";

interface AgentTool {
  name: string;
  description: string;
  risk_tier: string;
  args_schema: string;
}

interface PendingHitl {
  run_id: string;
  approval_id: string;
  tool: string;
  risk_tier: string;
  command_preview: string;
  target: string;
}

interface TimelineItem {
  id: string;
  kind: "step" | "thought" | "tool_call" | "tool_result" | "approval" | "subagent" | "final" | "error";
  title: string;
  body: string;
  status?: string;
  redactions?: number;
}

const STARTERS = [
  "Search Crenel's tool catalog for fintech JWT and secrets tools (passive only).",
  "Check whether http://127.0.0.1:8080 and https://evil.example.com are in scope.",
  "List workspace files, read README.md, and summarize Crenel's architecture.",
];

const ORCHESTRATE_PRESETS = ["recon", "sast", "web_api", "fintech", "cloud", "blue_team"] as const;

export function AgentModePanel({
  providerId,
  model,
  workspaceRoot,
  onClose,
  onOpenReview,
}: {
  providerId: ProviderId;
  model: string;
  workspaceRoot: string;
  onClose: () => void;
  onOpenReview: () => void;
}) {
  const [tools, setTools] = React.useState<AgentTool[]>([]);
  const [prompt, setPrompt] = React.useState(STARTERS[0]);
  const [maxSteps, setMaxSteps] = React.useState(6);
  const [running, setRunning] = React.useState(false);
  const [items, setItems] = React.useState<TimelineItem[]>([]);
  const [pendingHitl, setPendingHitl] = React.useState<PendingHitl | null>(null);
  const [selectedPresets, setSelectedPresets] = React.useState<string[]>(["recon", "sast"]);
  const abortRef = React.useRef<AbortController | null>(null);

  React.useEffect(() => {
    void fetch(`${BASE}/api/s3/agent/tools`)
      .then((r) => r.json())
      .then((d) => setTools(d.tools ?? []))
      .catch(() => {});
  }, []);

  const push = (it: Omit<TimelineItem, "id">) =>
    setItems((prev) => [...prev, { ...it, id: `${Date.now()}-${Math.random()}` }]);

  const consumeSse = async (res: Response) => {
    if (!res.ok || !res.body) {
      push({ kind: "error", title: `HTTP ${res.status}`, body: await res.text() });
      return;
    }
    const reader = res.body.getReader();
    const dec = new TextDecoder();
    let buf = "";
    let eventName = "message";

    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      buf += dec.decode(value, { stream: true });
      let idx: number;
      while ((idx = buf.indexOf("\n")) >= 0) {
        const line = buf.slice(0, idx).trim();
        buf = buf.slice(idx + 1);
        if (line.startsWith("event:")) {
          eventName = line.slice(6).trim();
        } else if (line.startsWith("data:")) {
          const raw = line.slice(5).trim();
          if (!raw || raw === "keep-alive") continue;
          try {
            const d = JSON.parse(raw);
            if (eventName === "agent_step") {
              push({ kind: "step", title: `Step ${d.step} / ${d.max_steps}`, body: "" });
            } else if (eventName === "thought") {
              if (d.delta) {
                setItems((prev) => {
                  const last = prev[prev.length - 1];
                  if (last && last.kind === "thought") {
                    return [...prev.slice(0, -1), { ...last, body: last.body + d.delta }];
                  }
                  return [...prev, { id: `${Date.now()}-${Math.random()}`, kind: "thought", title: "Reasoning", body: String(d.delta) }];
                });
              }
            } else if (eventName === "agent_tool_call") {
              push({
                kind: "tool_call",
                title: `Tool Call: ${d.tool}${d.native ? " (native)" : ""}`,
                body: JSON.stringify(d.args, null, 2),
              });
            } else if (eventName === "agent_tool_result") {
              push({
                kind: "tool_result",
                title: `Result: ${d.tool} (${d.status})`,
                body: d.output ?? "",
                status: d.status,
                redactions: d.dlp_redactions ?? 0,
              });
            } else if (eventName === "agent_approval_required") {
              const hitl: PendingHitl = {
                run_id: d.run_id,
                approval_id: d.approval_id,
                tool: d.tool,
                risk_tier: d.risk_tier ?? "active_safe",
                command_preview: d.command_preview ?? "",
                target: d.target ?? "",
              };
              setPendingHitl(hitl);
              push({
                kind: "approval",
                title: `HITL Pause: ${hitl.tool} (${hitl.risk_tier})`,
                body: `${hitl.command_preview}${hitl.target ? `\nTarget: ${hitl.target}` : ""}`,
                status: "queued_approval",
              });
            } else if (eventName === "agent_resumed") {
              push({
                kind: "step",
                title: `Resumed (${d.decision})`,
                body: "",
              });
            } else if (eventName === "subagent_started") {
              push({
                kind: "subagent",
                title: `Subagent Started: ${d.role}`,
                body: `Preset: ${d.preset} · ID: ${d.id}`,
                status: "running",
              });
            } else if (eventName === "subagent_done") {
              push({
                kind: "subagent",
                title: `Subagent Done: ${d.role} (${d.status})`,
                body: d.summary ?? "",
                status: d.status === "completed" ? "ok" : "error",
              });
            } else if (eventName === "orchestrate_done") {
              push({
                kind: "final",
                title: `Parallel Orchestration Complete`,
                body: `Findings: ${d.findings_before} → ${d.findings_after} (+${d.new_findings} deduplicated)`,
              });
            } else if (eventName === "agent_done") {
              push({
                kind: "final",
                title: `Final Answer (step ${d.step})`,
                body: d.final_text ?? "",
              });
            } else if (eventName === "error") {
              push({ kind: "error", title: "Agent Error", body: d.message ?? raw });
            }
          } catch {
            // ignore non-JSON SSE comments
          }
        }
      }
    }
  };

  const stopAgent = () => {
    abortRef.current?.abort();
    abortRef.current = null;
    setRunning(false);
  };

  const runAgent = async () => {
    if (!prompt.trim() || running) return;
    setRunning(true);
    setPendingHitl(null);
    setItems([]);
    const ac = new AbortController();
    abortRef.current = ac;
    try {
      const res = await apiFetch(`${BASE}/api/s3/agent/run`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        signal: ac.signal,
        body: JSON.stringify({
          provider_id: providerId,
          model,
          prompt,
          workspace_root: workspaceRoot,
          max_steps: maxSteps,
        }),
      });
      await consumeSse(res);
    } catch (e) {
      if ((e as Error).name !== "AbortError") {
        push({ kind: "error", title: "Network Error", body: String(e) });
      }
    } finally {
      abortRef.current = null;
      setRunning(false);
    }
  };

  const decideHitl = async (decision: "approved" | "denied") => {
    if (!pendingHitl || running) return;
    const hitl = pendingHitl;
    setPendingHitl(null);
    setRunning(true);
    const ac = new AbortController();
    abortRef.current = ac;
    try {
      const res = await apiFetch(`${BASE}/api/s3/agent/runs/${encodeURIComponent(hitl.run_id)}/resume`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        signal: ac.signal,
        body: JSON.stringify({ approval_id: hitl.approval_id, decision }),
      });
      await consumeSse(res);
    } catch (e) {
      if ((e as Error).name !== "AbortError") {
        push({ kind: "error", title: "Resume Error", body: String(e) });
      }
    } finally {
      abortRef.current = null;
      setRunning(false);
    }
  };

  const runParallelSubagents = async () => {
    if (!prompt.trim() || selectedPresets.length === 0 || running) return;
    setRunning(true);
    setPendingHitl(null);
    setItems([]);
    const ac = new AbortController();
    abortRef.current = ac;
    try {
      const res = await apiFetch(`${BASE}/api/s3/agent/orchestrate`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        signal: ac.signal,
        body: JSON.stringify({
          provider_id: providerId,
          model,
          workspace_root: workspaceRoot,
          presets: selectedPresets.slice(0, 3),
          goal: prompt,
        }),
      });
      await consumeSse(res);
    } catch (e) {
      if ((e as Error).name !== "AbortError") {
        push({ kind: "error", title: "Orchestration Error", body: String(e) });
      }
    } finally {
      abortRef.current = null;
      setRunning(false);
    }
  };

  const togglePreset = (id: string) => {
    setSelectedPresets((prev) => {
      if (prev.includes(id)) return prev.filter((x) => x !== id);
      if (prev.length >= 3) return prev;
      return [...prev, id];
    });
  };

  return (
    <section
      className="flex h-full w-[520px] max-w-[54vw] shrink-0 flex-col border-l"
      style={{ backgroundColor: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
    >
      <div className="flex h-11 items-center justify-between border-b px-3" style={{ borderColor: "var(--border-subtle)" }}>
        <div className="flex items-center gap-2">
          <Bot className="h-4 w-4" style={{ color: "var(--accent)" }} />
          <span className="text-[12.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
            Agent Loop (Stage 3)
          </span>
          <span className="rounded px-1.5 py-0.5 font-mono text-[10px]" style={{ backgroundColor: "var(--bg-elevated)", color: "var(--text-muted)" }}>
            {providerId}:{model.slice(0, 18)}
          </span>
        </div>
        <button type="button" onClick={onClose} style={{ color: "var(--text-muted)" }}>
          <X className="h-4 w-4" />
        </button>
      </div>

      <div className="space-y-2 border-b p-3" style={{ borderColor: "var(--border-subtle)", backgroundColor: "var(--bg-elevated)" }}>
        <textarea
          rows={3}
          value={prompt}
          onChange={(e) => setPrompt(e.target.value)}
          placeholder="Give the autonomous agent a goal..."
          className="w-full rounded p-2 text-[12px] outline-none"
          style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
        />
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2 text-[11px]" style={{ color: "var(--text-secondary)" }}>
            <span>Max steps:</span>
            <input
              type="range"
              min={1}
              max={10}
              value={maxSteps}
              onChange={(e) => setMaxSteps(Number(e.target.value))}
            />
            <span className="font-mono">{maxSteps}</span>
          </div>
          <div className="flex items-center gap-1.5">
            {running ? (
              <button
                type="button"
                onClick={stopAgent}
                className="inline-flex items-center gap-1 rounded px-3 py-1 text-[11.5px] font-semibold text-white"
                style={{ backgroundColor: "var(--status-err)" }}
              >
                <Square className="h-3 w-3" /> Stop
              </button>
            ) : (
              <>
                <button
                  type="button"
                  disabled={!prompt.trim() || selectedPresets.length === 0}
                  onClick={() => void runParallelSubagents()}
                  className="inline-flex items-center gap-1 rounded px-2.5 py-1 text-[11px] font-medium disabled:opacity-40"
                  style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
                >
                  <Users className="h-3 w-3" style={{ color: "var(--accent)" }} /> Parallel ({selectedPresets.length})
                </button>
                <button
                  type="button"
                  disabled={!prompt.trim()}
                  onClick={() => void runAgent()}
                  className="inline-flex items-center gap-1 rounded px-3 py-1 text-[11.5px] font-semibold text-white disabled:opacity-40"
                  style={{ backgroundColor: "var(--accent)" }}
                >
                  <Play className="h-3 w-3" /> Run Agent
                </button>
              </>
            )}
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-1">
          <span className="text-[10px]" style={{ color: "var(--text-muted)" }}>Subagents (max 3):</span>
          {ORCHESTRATE_PRESETS.map((p) => {
            const active = selectedPresets.includes(p);
            return (
              <button
                key={p}
                type="button"
                onClick={() => togglePreset(p)}
                className="rounded px-1.5 py-0.5 font-mono text-[10px]"
                style={{
                  backgroundColor: active ? "var(--accent-soft)" : "var(--bg-surface)",
                  border: `1px solid ${active ? "var(--accent)" : "var(--border-subtle)"}`,
                  color: active ? "var(--accent)" : "var(--text-muted)",
                }}
              >
                {p}
              </button>
            );
          })}
        </div>
        <div className="flex flex-wrap gap-1">
          {STARTERS.map((s) => (
            <button
              key={s}
              type="button"
              onClick={() => setPrompt(s)}
              className="rounded px-1.5 py-0.5 text-[10px]"
              style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-muted)" }}
            >
              {s.slice(0, 32)}…
            </button>
          ))}
        </div>
      </div>

      <div className="flex-1 space-y-2 overflow-y-auto p-3">
        {items.length === 0 && (
          <div className="space-y-2 text-[11.5px]" style={{ color: "var(--text-secondary)" }}>
            <div className="font-semibold" style={{ color: "var(--text-primary)" }}>
              <Wrench className="mr-1 inline h-3.5 w-3.5" style={{ color: "var(--accent)" }} />
              Connected Tools ({tools.length})
            </div>
            {tools.map((t) => (
              <div key={t.name} className="rounded p-2" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}>
                <div className="font-mono text-[11px] font-semibold" style={{ color: "var(--text-primary)" }}>
                  {t.name} <span style={{ color: "var(--accent)" }}>({t.risk_tier})</span>
                </div>
                <div className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>{t.description}</div>
              </div>
            ))}
          </div>
        )}

        {pendingHitl && (
          <div
            className="space-y-2 rounded-lg p-3"
            style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--status-warn)" }}
          >
            <div className="flex items-center justify-between text-[12px] font-semibold" style={{ color: "var(--status-warn)" }}>
              <span className="inline-flex items-center gap-1.5">
                <ShieldAlert className="h-4 w-4" />
                Approval Required: {pendingHitl.tool}
              </span>
              <span className="rounded px-1.5 py-0.5 font-mono text-[10px]" style={{ backgroundColor: "var(--bg-surface)", color: "var(--accent)" }}>
                {pendingHitl.risk_tier}
              </span>
            </div>
            <pre className="max-h-32 overflow-auto whitespace-pre-wrap break-all rounded p-2 font-mono text-[10.5px]" style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-primary)" }}>
              {pendingHitl.command_preview}
              {pendingHitl.target ? `\nTarget: ${pendingHitl.target}` : ""}
            </pre>
            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={running}
                onClick={() => void decideHitl("approved")}
                className="rounded px-3 py-1 text-[11px] font-semibold text-white disabled:opacity-40"
                style={{ backgroundColor: "var(--status-ok)" }}
              >
                Approve &amp; Resume
              </button>
              <button
                type="button"
                disabled={running}
                onClick={() => void decideHitl("denied")}
                className="rounded px-3 py-1 text-[11px] font-semibold text-white disabled:opacity-40"
                style={{ backgroundColor: "var(--status-err)" }}
              >
                Deny &amp; Resume
              </button>
              <button
                type="button"
                onClick={onOpenReview}
                className="ml-auto text-[10.5px] underline"
                style={{ color: "var(--text-muted)" }}
              >
                Open Review
              </button>
            </div>
          </div>
        )}

        {items.map((it) => {
          if (it.kind === "step") {
            return (
              <div key={it.id} className="font-mono text-[10.5px] font-semibold" style={{ color: "var(--text-muted)" }}>
                ── {it.title} ──
              </div>
            );
          }
          const isErr = it.kind === "error" || it.status === "denied";
          const isAsk = it.status === "queued_approval";
          const isOk = it.kind === "final" || it.status === "ok";
          return (
            <div
              key={it.id}
              className="rounded-lg p-2.5"
              style={{
                backgroundColor: "var(--bg-elevated)",
                border: `1px solid ${isErr ? "var(--status-err)" : isOk ? "var(--accent)" : "var(--border-subtle)"}`,
              }}
            >
              <div className="mb-1 flex items-center justify-between text-[11.5px] font-semibold" style={{ color: isErr ? "var(--status-err)" : isAsk ? "var(--status-warn)" : "var(--text-primary)" }}>
                <span className="inline-flex items-center gap-1">
                  {isErr ? <ShieldAlert className="h-3.5 w-3.5" /> : isOk ? <CheckCircle2 className="h-3.5 w-3.5" style={{ color: "var(--status-ok)" }} /> : <ShieldCheck className="h-3.5 w-3.5" />}
                  {it.title}
                </span>
                {typeof it.redactions === "number" && it.redactions > 0 && (
                  <span className="font-mono text-[9.5px]" style={{ color: "var(--status-warn)" }}>
                    {it.redactions} DLP redacted
                  </span>
                )}
              </div>
              {it.body && (
                <pre className="max-h-56 overflow-auto whitespace-pre-wrap break-all rounded p-2 font-mono text-[10.5px]" style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-secondary)" }}>
                  {it.body}
                </pre>
              )}
              {isAsk && !pendingHitl && (
                <button
                  type="button"
                  onClick={onOpenReview}
                  className="mt-1.5 rounded px-2 py-0.5 text-[10.5px] font-medium text-white"
                  style={{ backgroundColor: "var(--accent)" }}
                >
                  Review &amp; Approve in Review Panel
                </button>
              )}
            </div>
          );
        })}
      </div>
    </section>
  );
}
