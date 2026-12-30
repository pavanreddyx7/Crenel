import React from "react";
import { Terminal as XTerm } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import "@xterm/xterm/css/xterm.css";
import { ShieldCheck, Play, X, Plus } from "lucide-react";
import { execCommand, WS_DAEMON_URL, type ExecResult } from "../lib/l3Api";

function XTermSession({ cwd }: { cwd: string }) {
  const hostRef = React.useRef<HTMLDivElement>(null);

  React.useEffect(() => {
    const el = hostRef.current;
    if (!el) return;
    const isLight = document.documentElement.getAttribute("data-theme") === "light";
    const term = new XTerm({
      fontFamily: "JetBrains Mono, ui-monospace, SFMono-Regular, Menlo, monospace",
      fontSize: 12,
      cursorBlink: true,
      theme: isLight
        ? { background: "#f8fafc", foreground: "#0d0e10", cursor: "#0d9488" }
        : { background: "#0e080a", foreground: "#f5f0f1", cursor: "#f43f5e" },
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(el);
    fit.fit();

    const ws = new WebSocket(`${WS_DAEMON_URL}/api/terminal/ws?cwd=${encodeURIComponent(cwd)}`);
    ws.onopen = () => {
      ws.send(JSON.stringify({ type: "resize", cols: term.cols, rows: term.rows }));
    };
    ws.onmessage = (ev) => {
      term.write(typeof ev.data === "string" ? ev.data : "");
    };
    ws.onclose = () => {
      term.writeln("\r\n[session closed]");
    };
    term.onData((data) => {
      if (ws.readyState === WebSocket.OPEN) ws.send(data);
    });

    const onResize = () => {
      fit.fit();
      if (ws.readyState === WebSocket.OPEN) {
        ws.send(JSON.stringify({ type: "resize", cols: term.cols, rows: term.rows }));
      }
    };
    const ro = new ResizeObserver(onResize);
    ro.observe(el);

    return () => {
      ro.disconnect();
      ws.close();
      term.dispose();
    };
  }, [cwd]);

  return <div ref={hostRef} className="h-full w-full" />;
}

export function TerminalPanel({
  cwd,
  bwrapAvailable,
  onClose,
  onApprovalCreated,
}: {
  cwd: string;
  bwrapAvailable: boolean;
  onClose: () => void;
  onApprovalCreated: () => void;
}) {
  const [tabs, setTabs] = React.useState([1]);
  const [activeTab, setActiveTab] = React.useState(1);
  const [quickCmd, setQuickCmd] = React.useState("");
  const [sandbox, setSandbox] = React.useState(true);
  const [execOut, setExecOut] = React.useState<ExecResult | null>(null);

  const runQuick = async () => {
    const cmd = quickCmd.trim();
    if (!cmd) return;
    const res = await execCommand(cmd, cwd, sandbox);
    setExecOut(res);
    if (res.status === "approval_required") {
      onApprovalCreated();
    }
  };

  return (
    <section
      className="flex h-full w-[480px] max-w-[50vw] shrink-0 flex-col border-l"
      style={{ backgroundColor: "var(--bg-base)", borderColor: "var(--border-subtle)" }}
    >
      <div
        className="flex h-11 shrink-0 items-center justify-between border-b px-3"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <div className="flex items-center gap-1">
          {tabs.map((id) => (
            <button
              key={id}
              type="button"
              onClick={() => setActiveTab(id)}
              className="rounded px-2 py-1 font-mono text-[11.5px]"
              style={{
                backgroundColor: activeTab === id ? "var(--accent-soft)" : "var(--bg-elevated)",
                color: activeTab === id ? "var(--accent)" : "var(--text-secondary)",
              }}
            >
              bash {id}
            </button>
          ))}
          <button
            type="button"
            title="New terminal tab"
            onClick={() => {
              const next = (tabs[tabs.length - 1] ?? 0) + 1;
              setTabs((p) => [...p, next]);
              setActiveTab(next);
            }}
            className="rounded p-1"
            style={{ color: "var(--text-muted)" }}
          >
            <Plus className="h-3.5 w-3.5" />
          </button>
        </div>
        <button type="button" onClick={onClose} className="rounded p-1" style={{ color: "var(--text-muted)" }}>
          <X className="h-4 w-4" />
        </button>
      </div>

      {/* Sandboxed policy-gated quick command bar */}
      <div
        className="space-y-1.5 border-b p-2"
        style={{ backgroundColor: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div className="flex items-center gap-1.5">
          <input
            value={quickCmd}
            onChange={(e) => setQuickCmd(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") void runQuick();
            }}
            placeholder="Policy-checked command (e.g. ls, git status, sudo id)..."
            className="flex-1 rounded-md px-2.5 py-1 font-mono text-[11.5px] outline-none"
            style={{
              backgroundColor: "var(--bg-elevated)",
              border: "1px solid var(--border-subtle)",
              color: "var(--text-primary)",
            }}
          />
          <label className="inline-flex cursor-pointer items-center gap-1 text-[10.5px]" style={{ color: bwrapAvailable ? "var(--status-ok)" : "var(--text-muted)" }}>
            <input type="checkbox" checked={sandbox} onChange={(e) => setSandbox(e.target.checked)} />
            <ShieldCheck className="h-3 w-3" /> bwrap
          </label>
          <button
            type="button"
            onClick={() => void runQuick()}
            className="inline-flex items-center gap-1 rounded-md px-2 py-1 text-[11px] font-semibold text-white"
            style={{ backgroundColor: "var(--accent)" }}
          >
            <Play className="h-3 w-3" /> Run
          </button>
        </div>
        {execOut && (
          <pre
            className="max-h-28 overflow-auto rounded p-2 font-mono text-[11px]"
            style={{
              backgroundColor: "var(--bg-elevated)",
              color:
                execOut.status === "denied"
                  ? "var(--status-err)"
                  : execOut.status === "approval_required"
                    ? "var(--status-warn)"
                    : "var(--text-secondary)",
            }}
          >
            {execOut.status === "approval_required"
              ? `⏸ Approval required — open Overview → Review → Approvals (${execOut.approval?.command})`
              : execOut.status === "denied"
                ? `⛔ DENIED: ${execOut.reason}`
                : `[exit ${execOut.exit_code} · sandboxed=${execOut.sandboxed} · ${execOut.duration_ms}ms]\n${execOut.stdout || ""}${execOut.stderr || ""}`}
          </pre>
        )}
      </div>

      {/* Live interactive xterm.js PTY */}
      <div className="min-h-0 flex-1 p-1.5">
        <XTermSession key={`${activeTab}-${cwd}`} cwd={cwd} />
      </div>
    </section>
  );
}
