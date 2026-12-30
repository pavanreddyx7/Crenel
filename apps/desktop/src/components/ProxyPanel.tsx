import React from "react";
import {
  X,
  RefreshCw,
  Trash2,
  Download,
  Send,
  ShieldAlert,
  Play,
  Copy,
  Sparkles,
  ArrowRight,
  PauseCircle,
} from "lucide-react";
import {
  caCertDownloadUrl,
  clearProxyHistory,
  decideIntercept,
  forwardAllIntercepts,
  getFabricStatus,
  listIntercepts,
  listProxyHistory,
  prepareAskAgent,
  saveProxyFinding,
  sendRepeater,
  updateProxyConfig,
  type FabricStatus,
  type InterceptItem,
  type ProxyMessage,
} from "../lib/s2Api";

type SubTab = "history" | "intercept" | "repeater" | "decoder";

interface RepeaterTab {
  id: string;
  name: string;
  scheme: "http" | "https";
  host: string;
  rawRequest: string;
  prevResponse: string;
  response: string;
  meta: string;
}

function toCurl(m: ProxyMessage): string {
  const lines = m.raw_request.replace(/\r\n/g, "\n").split("\n\n");
  const head = lines[0]?.split("\n") ?? [];
  const body = lines.slice(1).join("\n\n");
  const headers = head
    .slice(1)
    .filter((l) => l.includes(":") && !l.toLowerCase().startsWith("host:") && !l.toLowerCase().startsWith("content-length:"))
    .map((l) => `-H '${l.replace(/'/g, "'\\''")}'`)
    .join(" ");
  const url = `${m.scheme}://${m.host}${m.path}`;
  return `curl -i -X ${m.method} '${url}' ${headers}${body ? ` --data '${body.replace(/'/g, "'\\''")}'` : ""}`;
}

function decodeJwt(raw: string): string {
  const parts = raw.trim().split(".");
  if (parts.length !== 3) return "Not a 3-part JWT";
  const dec = (s: string) => {
    const b64 = s.replace(/-/g, "+").replace(/_/g, "/").padEnd(Math.ceil(s.length / 4) * 4, "=");
    return atob(b64);
  };
  try {
    const hdr = JSON.parse(dec(parts[0]));
    const pay = JSON.parse(dec(parts[1]));
    let expNote = "";
    if (typeof pay.exp === "number") {
      const expDate = new Date(pay.exp * 1000);
      expNote = `\nExpiry: ${expDate.toISOString()} (${expDate.getTime() < Date.now() ? "EXPIRED" : "valid"})`;
    }
    return `HEADER:\n${JSON.stringify(hdr, null, 2)}\n\nPAYLOAD:\n${JSON.stringify(pay, null, 2)}${expNote}`;
  } catch (e) {
    return `Decode error: ${String(e)}`;
  }
}

export function ProxyPanel({
  onClose,
  onAskAgent,
  onOpenScope,
}: {
  onClose: () => void;
  onAskAgent: (prompt: string) => void;
  onOpenScope: () => void;
}) {
  const [tab, setTab] = React.useState<SubTab>("history");
  const [status, setStatus] = React.useState<FabricStatus | null>(null);
  const [history, setHistory] = React.useState<ProxyMessage[]>([]);
  const [selectedId, setSelectedId] = React.useState<number | null>(null);
  const [intercepts, setIntercepts] = React.useState<InterceptItem[]>([]);
  const [editDrafts, setEditDrafts] = React.useState<Record<string, string>>({});

  const [q, setQ] = React.useState("");
  const [methodFilter, setMethodFilter] = React.useState("");
  const [inScopeOnly, setInScopeOnly] = React.useState(true);
  const [notice, setNotice] = React.useState<string | null>(null);
  const [err, setErr] = React.useState<string | null>(null);

  const [repTabs, setRepTabs] = React.useState<RepeaterTab[]>([
    {
      id: "rep-1",
      name: "Tab 1",
      scheme: "http",
      host: "127.0.0.1:8080",
      rawRequest: "GET / HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nAccept: */*\r\n\r\n",
      prevResponse: "",
      response: "",
      meta: "",
    },
  ]);
  const [activeRepId, setActiveRepId] = React.useState("rep-1");
  const [sendingRep, setSendingRep] = React.useState(false);

  const [decInput, setDecInput] = React.useState("");
  const [decMode, setDecMode] = React.useState<"base64_dec" | "base64_enc" | "url_dec" | "url_enc" | "hex_dec" | "jwt">("base64_dec");

  const refresh = React.useCallback(async () => {
    try {
      const st = await getFabricStatus();
      setStatus(st);
      if (st.online) {
        const [h, ic] = await Promise.all([
          listProxyHistory({ q, method: methodFilter, in_scope: inScopeOnly }),
          listIntercepts(),
        ]);
        setHistory(h.items);
        setIntercepts(ic.items);
        setErr(null);
      }
    } catch (e) {
      setErr(String(e));
    }
  }, [q, methodFilter, inScopeOnly]);

  React.useEffect(() => {
    void refresh();
    const id = window.setInterval(() => void refresh(), 2500);
    return () => window.clearInterval(id);
  }, [refresh]);

  const selected = history.find((m) => m.id === selectedId) ?? history[0] ?? null;
  const activeRep = repTabs.find((t) => t.id === activeRepId) ?? repTabs[0];

  const decOutput = React.useMemo(() => {
    if (!decInput.trim()) return "";
    try {
      switch (decMode) {
        case "base64_dec":
          return atob(decInput.trim());
        case "base64_enc":
          return btoa(decInput);
        case "url_dec":
          return decodeURIComponent(decInput);
        case "url_enc":
          return encodeURIComponent(decInput);
        case "hex_dec": {
          const clean = decInput.replace(/\s+/g, "");
          let out = "";
          for (let i = 0; i < clean.length; i += 2) {
            out += String.fromCharCode(parseInt(clean.slice(i, i + 2), 16));
          }
          return out;
        }
        case "jwt":
          return decodeJwt(decInput);
      }
    } catch (e) {
      return `Error: ${String(e)}`;
    }
  }, [decInput, decMode]);

  const flash = (msg: string) => {
    setNotice(msg);
    window.setTimeout(() => setNotice(null), 2600);
  };

  const handleToggleIntercept = async () => {
    if (!status?.online) return;
    try {
      await updateProxyConfig({ intercept_enabled: !status.intercept_enabled });
      await refresh();
    } catch (e) {
      setErr(String(e));
    }
  };

  const sendToRepeater = (m: ProxyMessage) => {
    const id = `rep-${Date.now()}`;
    const newTab: RepeaterTab = {
      id,
      name: `${m.method} ${m.path.slice(0, 14)}`,
      scheme: m.scheme === "https" ? "https" : "http",
      host: m.host,
      rawRequest: m.raw_request,
      prevResponse: "",
      response: m.raw_response,
      meta: `Seeded from #${m.id} (${m.status})`,
    };
    setRepTabs((prev) => [...prev, newTab]);
    setActiveRepId(id);
    setTab("repeater");
  };

  const handleSendRepeater = async () => {
    if (!activeRep) return;
    setSendingRep(true);
    setErr(null);
    try {
      const msg = await sendRepeater({
        scheme: activeRep.scheme,
        host: activeRep.host,
        raw_request: activeRep.rawRequest,
      });
      setRepTabs((prev) =>
        prev.map((t) =>
          t.id === activeRep.id
            ? {
                ...t,
                prevResponse: t.response,
                response: msg.raw_response,
                meta: `HTTP ${msg.status} · ${msg.length} B · ${msg.duration_ms} ms`,
              }
            : t
        )
      );
      void refresh();
    } catch (e) {
      setErr(String(e));
    } finally {
      setSendingRep(false);
    }
  };

  const handleAsk = async (m: ProxyMessage) => {
    try {
      const res = await prepareAskAgent({
        raw_request: m.raw_request,
        raw_response: m.raw_response,
      });
      onAskAgent(res.prompt);
      flash(
        res.redactions > 0
          ? `Sent to chat composer (${res.redactions} secret(s) DLP-redacted)`
          : "Sent to chat composer"
      );
    } catch (e) {
      setErr(String(e));
    }
  };

  const statusColor = (code: number) => {
    if (code >= 500) return "var(--status-err)";
    if (code >= 400) return "var(--status-warn)";
    if (code >= 200 && code < 300) return "var(--status-ok)";
    return "var(--text-secondary)";
  };

  return (
    <section
      className="flex h-full w-[580px] max-w-[56vw] shrink-0 flex-col border-l"
      style={{ backgroundColor: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
    >
      {/* Header */}
      <div
        className="flex h-11 items-center justify-between border-b px-3"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <div className="flex items-center gap-2">
          <span className="text-[12.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
            Proxy & Repeater
          </span>
          <span
            className="rounded-full px-2 py-0.5 font-mono text-[10px]"
            style={{
              backgroundColor: status?.online ? "var(--accent-soft)" : "var(--bg-elevated)",
              color: status?.online ? "var(--status-ok)" : "var(--text-muted)",
              border: "1px solid var(--border-subtle)",
            }}
          >
            {status?.online ? `ON :${status.proxy_addr?.split(":").pop() ?? "8080"}` : "Fabric Offline"}
          </span>
          <button
            type="button"
            onClick={() => void handleToggleIntercept()}
            disabled={!status?.online}
            className="inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10.5px] font-medium disabled:opacity-40"
            style={{
              backgroundColor: status?.intercept_enabled ? "var(--accent)" : "var(--bg-elevated)",
              color: status?.intercept_enabled ? "#fff" : "var(--text-secondary)",
              border: "1px solid var(--border-subtle)",
            }}
          >
            <PauseCircle className="h-3 w-3" />
            Intercept: {status?.intercept_enabled ? "ON" : "OFF"}
          </button>
        </div>
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={onOpenScope}
            className="rounded px-1.5 py-0.5 text-[10.5px]"
            style={{ border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}
            title="Edit Engagement Scope"
          >
            <ShieldAlert className="mr-1 inline h-3 w-3" />
            Scope
          </button>
          <a
            href={caCertDownloadUrl()}
            className="rounded p-1"
            style={{ color: "var(--text-secondary)" }}
            title="Download Crenel Local Root CA (.crt)"
          >
            <Download className="h-3.5 w-3.5" />
          </a>
          <button type="button" onClick={() => void refresh()} className="rounded p-1" style={{ color: "var(--text-secondary)" }} title="Refresh">
            <RefreshCw className="h-3.5 w-3.5" />
          </button>
          <button type="button" onClick={onClose} className="rounded p-1" style={{ color: "var(--text-muted)" }}>
            <X className="h-4 w-4" />
          </button>
        </div>
      </div>

      {/* Sub-tabs */}
      <div className="flex items-center justify-between border-b px-3 py-1.5" style={{ borderColor: "var(--border-subtle)" }}>
        <div className="flex gap-1">
          {(
            [
              ["history", `History (${history.length})`],
              ["intercept", `Intercept (${intercepts.length})`],
              ["repeater", `Repeater (${repTabs.length})`],
              ["decoder", "Decoder"],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              onClick={() => setTab(id)}
              className="rounded-md px-2 py-1 text-[11.5px] font-medium"
              style={{
                backgroundColor: tab === id ? "var(--accent-soft)" : "transparent",
                color: tab === id ? "var(--text-primary)" : "var(--text-muted)",
              }}
            >
              {label}
            </button>
          ))}
        </div>
        {tab === "history" && (
          <label className="inline-flex items-center gap-1 text-[11px]" style={{ color: "var(--text-muted)" }}>
            <input type="checkbox" checked={inScopeOnly} onChange={(e) => setInScopeOnly(e.target.checked)} />
            In-Scope
          </label>
        )}
      </div>

      {(err || notice) && (
        <div
          className="border-b px-3 py-1.5 text-[11px]"
          style={{
            borderColor: "var(--border-subtle)",
            backgroundColor: err ? "var(--bg-elevated)" : "var(--accent-soft)",
            color: err ? "var(--status-err)" : "var(--text-primary)",
          }}
        >
          {err ?? notice}
        </div>
      )}

      {!status?.online && (
        <div className="p-4 text-[12px]" style={{ color: "var(--text-secondary)" }}>
          <div className="rounded-lg p-3" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}>
            <p className="font-semibold" style={{ color: "var(--text-primary)" }}>Go Tool Fabric is not running</p>
            <p className="mt-1">Start it alongside <code>creneld</code> with:</p>
            <pre className="mt-2 rounded p-2 font-mono text-[11px]" style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-primary)" }}>
              ./scripts/dev-web.sh{"\n"}# or directly:{"\n"}cd services/tool-fabric-go && go run .
            </pre>
          </div>
        </div>
      )}

      {status?.online && tab === "history" && (
        <div className="flex flex-1 flex-col overflow-hidden">
          <div className="flex items-center gap-1.5 border-b p-2" style={{ borderColor: "var(--border-subtle)" }}>
            <input
              value={q}
              onChange={(e) => setQ(e.target.value)}
              placeholder="Filter host, path, headers, body..."
              className="flex-1 rounded px-2 py-1 text-[11.5px] outline-none"
              style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
            />
            <select
              value={methodFilter}
              onChange={(e) => setMethodFilter(e.target.value)}
              className="rounded px-1.5 py-1 text-[11.5px] outline-none"
              style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}
            >
              <option value="">All</option>
              <option value="GET">GET</option>
              <option value="POST">POST</option>
              <option value="PUT">PUT</option>
              <option value="DELETE">DELETE</option>
            </select>
            <button
              type="button"
              onClick={() => void clearProxyHistory().then(refresh)}
              className="rounded p-1"
              style={{ color: "var(--text-muted)", border: "1px solid var(--border-subtle)" }}
              title="Clear history"
            >
              <Trash2 className="h-3.5 w-3.5" />
            </button>
          </div>

          <div className="max-h-52 overflow-y-auto border-b" style={{ borderColor: "var(--border-subtle)" }}>
            {history.length === 0 ? (
              <div className="p-4 text-center text-[12px]" style={{ color: "var(--text-muted)" }}>
                No captured traffic yet. Point your browser/curl at <code>http://{status.proxy_addr}</code> or send a request in Repeater.
              </div>
            ) : (
              <table className="w-full text-left font-mono text-[11px]">
                <tbody>
                  {history.map((m) => (
                    <tr
                      key={m.id}
                      onClick={() => setSelectedId(m.id)}
                      className="cursor-pointer border-b"
                      style={{
                        borderColor: "var(--border-subtle)",
                        backgroundColor: selected?.id === m.id ? "var(--accent-soft)" : "transparent",
                      }}
                    >
                      <td className="px-2 py-1" style={{ color: "var(--text-muted)" }}>#{m.id}</td>
                      <td className="px-1.5 py-1 font-semibold" style={{ color: "var(--accent)" }}>{m.method}</td>
                      <td className="max-w-[140px] truncate px-1.5 py-1" style={{ color: "var(--text-primary)" }}>{m.host}</td>
                      <td className="max-w-[150px] truncate px-1.5 py-1" style={{ color: "var(--text-secondary)" }}>{m.path}</td>
                      <td className="px-1.5 py-1 font-semibold" style={{ color: statusColor(m.status) }}>{m.status}</td>
                      <td className="px-2 py-1 text-right" style={{ color: "var(--text-muted)" }}>{m.duration_ms}ms</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>

          {selected && (
            <div className="flex flex-1 flex-col overflow-hidden">
              <div className="flex flex-wrap items-center gap-1.5 border-b px-2.5 py-1.5" style={{ borderColor: "var(--border-subtle)" }}>
                <button
                  type="button"
                  onClick={() => sendToRepeater(selected)}
                  className="inline-flex items-center gap-1 rounded px-2 py-0.5 text-[11px] font-medium"
                  style={{ backgroundColor: "var(--accent-soft)", color: "var(--text-primary)", border: "1px solid var(--border-subtle)" }}
                >
                  <ArrowRight className="h-3 w-3" /> Send to Repeater
                </button>
                <button
                  type="button"
                  onClick={() => {
                    void navigator.clipboard?.writeText(toCurl(selected));
                    flash("Copied as cURL");
                  }}
                  className="inline-flex items-center gap-1 rounded px-2 py-0.5 text-[11px]"
                  style={{ color: "var(--text-secondary)", border: "1px solid var(--border-subtle)" }}
                >
                  <Copy className="h-3 w-3" /> Copy cURL
                </button>
                <button
                  type="button"
                  onClick={() => void handleAsk(selected)}
                  className="inline-flex items-center gap-1 rounded px-2 py-0.5 text-[11px] font-medium"
                  style={{ color: "var(--accent)", border: "1px solid var(--border-subtle)" }}
                >
                  <Sparkles className="h-3 w-3" /> Ask Agent (DLP)
                </button>
                <button
                  type="button"
                  onClick={() =>
                    void saveProxyFinding({
                      title: `Review ${selected.method} ${selected.path}`,
                      severity: selected.status >= 500 ? "medium" : "info",
                      host: selected.host,
                      path: selected.path,
                      raw_request: selected.raw_request,
                      raw_response: selected.raw_response,
                    })
                      .then((r) => flash(r.created ? "Saved to Findings DB (DLP-redacted)" : "Already in Findings DB"))
                      .catch((e) => setErr(String(e)))
                  }
                  className="inline-flex items-center gap-1 rounded px-2 py-0.5 text-[11px]"
                  style={{ color: "var(--text-secondary)", border: "1px solid var(--border-subtle)" }}
                >
                  <ShieldAlert className="h-3 w-3" /> Save Finding
                </button>
              </div>
              <div className="grid flex-1 grid-cols-2 divide-x overflow-hidden" style={{ borderColor: "var(--border-subtle)" }}>
                <div className="flex flex-col overflow-hidden">
                  <div className="px-2 py-1 text-[10.5px] font-semibold" style={{ color: "var(--text-muted)" }}>RAW REQUEST</div>
                  <pre className="flex-1 overflow-auto whitespace-pre-wrap break-all px-2 pb-2 font-mono text-[10.5px]" style={{ color: "var(--text-primary)" }}>
                    {selected.raw_request}
                  </pre>
                </div>
                <div className="flex flex-col overflow-hidden">
                  <div className="px-2 py-1 text-[10.5px] font-semibold" style={{ color: "var(--text-muted)" }}>RAW RESPONSE</div>
                  <pre className="flex-1 overflow-auto whitespace-pre-wrap break-all px-2 pb-2 font-mono text-[10.5px]" style={{ color: "var(--text-secondary)" }}>
                    {selected.raw_response}
                  </pre>
                </div>
              </div>
            </div>
          )}
        </div>
      )}

      {status?.online && tab === "intercept" && (
        <div className="flex flex-1 flex-col gap-2 overflow-y-auto p-3">
          <div className="flex items-center justify-between">
            <span className="text-[11.5px]" style={{ color: "var(--text-secondary)" }}>
              {status.intercept_enabled
                ? "In-scope requests pause here so you can inspect, edit, Forward, or Drop them."
                : "Intercept is OFF. Toggle Intercept ON in the header to pause matching requests."}
            </span>
            {intercepts.length > 0 && (
              <button
                type="button"
                onClick={() => void forwardAllIntercepts().then(refresh)}
                className="rounded px-2 py-1 text-[11px] font-medium"
                style={{ backgroundColor: "var(--accent)", color: "#fff" }}
              >
                Forward All
              </button>
            )}
          </div>
          {intercepts.map((it) => {
            const draft = editDrafts[it.id] ?? it.raw_request;
            return (
              <div key={it.id} className="rounded-lg p-2.5" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}>
                <div className="mb-1.5 flex items-center justify-between text-[11.5px]">
                  <span className="font-mono font-semibold" style={{ color: "var(--text-primary)" }}>
                    {it.method} {it.scheme}://{it.host}{it.path}
                  </span>
                  <div className="flex gap-1.5">
                    <button
                      type="button"
                      onClick={() => void decideIntercept(it.id, "forward", draft).then(refresh)}
                      className="rounded px-2 py-0.5 text-[11px] font-semibold text-white"
                      style={{ backgroundColor: "var(--status-ok)" }}
                    >
                      Forward
                    </button>
                    <button
                      type="button"
                      onClick={() => void decideIntercept(it.id, "drop").then(refresh)}
                      className="rounded px-2 py-0.5 text-[11px] font-semibold text-white"
                      style={{ backgroundColor: "var(--status-err)" }}
                    >
                      Drop
                    </button>
                  </div>
                </div>
                <textarea
                  value={draft}
                  onChange={(e) => setEditDrafts((p) => ({ ...p, [it.id]: e.target.value }))}
                  rows={8}
                  className="w-full rounded p-2 font-mono text-[11px] outline-none"
                  style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
                />
              </div>
            );
          })}
        </div>
      )}

      {status?.online && tab === "repeater" && activeRep && (
        <div className="flex flex-1 flex-col overflow-hidden p-2.5">
          <div className="mb-2 flex items-center gap-1 overflow-x-auto">
            {repTabs.map((t) => (
              <button
                key={t.id}
                type="button"
                onClick={() => setActiveRepId(t.id)}
                className="shrink-0 rounded px-2 py-1 text-[11px]"
                style={{
                  backgroundColor: t.id === activeRep.id ? "var(--accent-soft)" : "var(--bg-elevated)",
                  color: t.id === activeRep.id ? "var(--text-primary)" : "var(--text-muted)",
                  border: "1px solid var(--border-subtle)",
                }}
              >
                {t.name}
              </button>
            ))}
          </div>
          <div className="mb-2 flex items-center gap-1.5">
            <select
              value={activeRep.scheme}
              onChange={(e) =>
                setRepTabs((p) => p.map((t) => (t.id === activeRep.id ? { ...t, scheme: e.target.value as "http" | "https" } : t)))
              }
              className="rounded px-2 py-1 font-mono text-[11.5px] outline-none"
              style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
            >
              <option value="http">http</option>
              <option value="https">https</option>
            </select>
            <input
              value={activeRep.host}
              onChange={(e) =>
                setRepTabs((p) => p.map((t) => (t.id === activeRep.id ? { ...t, host: e.target.value } : t)))
              }
              placeholder="127.0.0.1:3000"
              className="flex-1 rounded px-2 py-1 font-mono text-[11.5px] outline-none"
              style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
            />
            <button
              type="button"
              disabled={sendingRep}
              onClick={() => void handleSendRepeater()}
              className="inline-flex items-center gap-1 rounded px-3 py-1 text-[11.5px] font-semibold text-white disabled:opacity-50"
              style={{ backgroundColor: "var(--accent)" }}
            >
              {sendingRep ? <RefreshCw className="h-3 w-3 animate-spin" /> : <Play className="h-3 w-3" />}
              Send
            </button>
          </div>
          {activeRep.meta && (
            <div className="mb-1.5 font-mono text-[10.5px]" style={{ color: "var(--text-muted)" }}>
              {activeRep.meta}
            </div>
          )}
          <div className="grid flex-1 grid-cols-2 gap-2 overflow-hidden">
            <div className="flex flex-col overflow-hidden">
              <div className="mb-1 text-[10.5px] font-semibold" style={{ color: "var(--text-muted)" }}>REQUEST</div>
              <textarea
                value={activeRep.rawRequest}
                onChange={(e) =>
                  setRepTabs((p) => p.map((t) => (t.id === activeRep.id ? { ...t, rawRequest: e.target.value } : t)))
                }
                className="flex-1 resize-none rounded p-2 font-mono text-[11px] outline-none"
                style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
              />
            </div>
            <div className="flex flex-col overflow-hidden">
              <div className="mb-1 flex items-center justify-between text-[10.5px] font-semibold" style={{ color: "var(--text-muted)" }}>
                <span>RESPONSE</span>
                {activeRep.prevResponse && activeRep.prevResponse !== activeRep.response && (
                  <span style={{ color: "var(--status-warn)" }}>changed from previous</span>
                )}
              </div>
              <pre
                className="flex-1 overflow-auto whitespace-pre-wrap break-all rounded p-2 font-mono text-[10.5px]"
                style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}
              >
                {activeRep.response || "Click Send to execute request (scope-enforced)."}
              </pre>
            </div>
          </div>
        </div>
      )}

      {tab === "decoder" && (
        <div className="flex flex-1 flex-col gap-2.5 p-3">
          <div className="flex flex-wrap gap-1">
            {(
              [
                ["base64_dec", "Base64 Decode"],
                ["base64_enc", "Base64 Encode"],
                ["url_dec", "URL Decode"],
                ["url_enc", "URL Encode"],
                ["hex_dec", "Hex Decode"],
                ["jwt", "JWT Inspect"],
              ] as const
            ).map(([id, label]) => (
              <button
                key={id}
                type="button"
                onClick={() => setDecMode(id)}
                className="rounded px-2 py-1 text-[11px] font-medium"
                style={{
                  backgroundColor: decMode === id ? "var(--accent)" : "var(--bg-elevated)",
                  color: decMode === id ? "#fff" : "var(--text-secondary)",
                  border: "1px solid var(--border-subtle)",
                }}
              >
                {label}
              </button>
            ))}
          </div>
          <textarea
            value={decInput}
            onChange={(e) => setDecInput(e.target.value)}
            placeholder="Paste Base64, URL-encoded string, Hex bytes, or JWT token..."
            rows={5}
            className="w-full rounded-lg p-2.5 font-mono text-[11.5px] outline-none"
            style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
          />
          <div className="flex items-center justify-between text-[11px]" style={{ color: "var(--text-muted)" }}>
            <span>Output</span>
            <button
              type="button"
              onClick={() => {
                void navigator.clipboard?.writeText(decOutput);
                flash("Copied decoded output");
              }}
              className="inline-flex items-center gap-1 rounded px-2 py-0.5"
              style={{ border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}
            >
              <Send className="h-3 w-3" /> Copy
            </button>
          </div>
          <pre
            className="flex-1 overflow-auto whitespace-pre-wrap break-all rounded-lg p-2.5 font-mono text-[11.5px]"
            style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
          >
            {decOutput || "Decoded output appears here offline."}
          </pre>
        </div>
      )}
    </section>
  );
}
