import React from "react";
import { X, Bot, Play, ShieldAlert, ShieldCheck, CheckCircle2, Wrench } from "lucide-react";
import type { ProviderId } from "../lib/api";

const BASE = import.meta.env.VITE_DAEMON_URL ?? "http://127.0.0.1:47821";

interface AgentTool {
  name: string;
  description: string;
  risk_tier: string;
  args_schema: string;
}

interface TimelineItem {
  id: string;
  kind: "step" | "thought" | "tool_call" | "tool_result" | "final" | "error";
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

  React.useEffect(() => {
    void fetch(`${BASE}/api/s3/agent/tools`)
      .then((r) => r.json())
      .then((d) => setTools(d.tools ?? []))
      .catch(() => {});
  }, []);

  const push = (it: Omit<TimelineItem, "id">) =>
    setItems((prev) => [...prev, { ...it, id: `${Date.now()}-${Math.random()}` }]);

  const runAgent = async () => {
    if (!prompt.trim() || running) return;
    setRunning(true);
    setItems([]);
    try {
      const res = await fetch(`${BASE}/api/s3/agent/run`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          provider_id: providerId,
          model,
          prompt,
          workspace_root: workspaceRoot,
          max_steps: maxSteps,
        }),
      });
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
              } else if (eventName === "agent_tool_call") {
                push({
                  kind: "tool_call",
                  title: `Tool Call: ${d.tool}`,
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
    } catch (e) {
      push({ kind: "error", title: "Network Error", body: String(e) });
    } finally {
      setRunning(false);
    }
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
          <button
            type="button"
            disabled={running || !prompt.trim()}
            onClick={() => void runAgent()}
            className="inline-flex items-center gap-1 rounded px-3 py-1 text-[11.5px] font-semibold text-white disabled:opacity-40"
            style={{ backgroundColor: "var(--accent)" }}
          >
            <Play className="h-3 w-3" /> {running ? "Running..." : "Run Agent"}
          </button>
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
              {isAsk && (
                <button
                  type="button"
                  onClick={onOpenReview}
                  className="mt-1.5 rounded px-2 py-0.5 text-[10.5px] font-medium"
                  style={{ backgroundColor: "var(--accent)", color: "#fff" }}
                >
                  Review & Approve in Review Panel
                </button>
              )}
            </div>
          );
        })}
      </div>
    </section>
  );
}
