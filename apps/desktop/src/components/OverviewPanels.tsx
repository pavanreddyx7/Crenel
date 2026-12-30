import React from "react";
import {
  X,
  FolderOpen,
  FileCode,
  Save,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  ShieldAlert,
  Globe,
  ExternalLink,
  Search,
} from "lucide-react";
import { launchProxiedBrowser } from "../lib/s2Api";
import {
  decideApproval,
  fetchApprovals,
  fetchAudit,
  fetchFileTree,
  fetchGitDiff,
  fetchGitStatus,
  readFile,
  revertGitFile,
  writeFile,
  type AuditEntry,
  type AuditVerify,
  type GitFileStatus,
  type PendingApproval,
  type TreeEntry,
} from "../lib/l3Api";

export function FilesPanel({
  root,
  onChangeRoot,
  onClose,
}: {
  root: string;
  onChangeRoot: (r: string) => void;
  onClose: () => void;
}) {
  const [entries, setEntries] = React.useState<TreeEntry[]>([]);
  const [gitMap, setGitMap] = React.useState<Record<string, string>>({});
  const [filter, setFilter] = React.useState("");
  const [selectedPath, setSelectedPath] = React.useState<string | null>(null);
  const [content, setContent] = React.useState("");
  const [savedMsg, setSavedMsg] = React.useState("");
  const [err, setErr] = React.useState("");

  const refresh = React.useCallback(async () => {
    try {
      const [tree, gs] = await Promise.all([fetchFileTree(root), fetchGitStatus(root)]);
      setEntries(tree.entries);
      const map: Record<string, string> = {};
      for (const f of gs.files) map[f.path] = f.code;
      setGitMap(map);
      setErr("");
    } catch (e) {
      setErr(String(e));
    }
  }, [root]);

  React.useEffect(() => {
    void refresh();
  }, [refresh]);

  const openFile = async (path: string) => {
    setSelectedPath(path);
    setSavedMsg("");
    try {
      const res = await readFile(root, path);
      setContent(res.content);
      setErr("");
    } catch (e) {
      setErr(String(e));
      setContent("");
    }
  };

  const filtered = entries.filter((e) =>
    e.path.toLowerCase().includes(filter.toLowerCase())
  );

  return (
    <section
      className="flex h-full w-[520px] max-w-[54vw] shrink-0 flex-col border-l"
      style={{ backgroundColor: "var(--bg-base)", borderColor: "var(--border-subtle)" }}
    >
      <div className="flex h-11 shrink-0 items-center justify-between gap-2 border-b px-3" style={{ borderColor: "var(--border-subtle)" }}>
        <div className="flex min-w-0 flex-1 items-center gap-2 text-[13px] font-semibold">
          <FolderOpen className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
          <input
            value={root}
            onChange={(e) => onChangeRoot(e.target.value)}
            className="min-w-0 flex-1 truncate bg-transparent font-mono text-[11.5px] outline-none"
            style={{ color: "var(--text-secondary)" }}
          />
        </div>
        <button type="button" onClick={() => void refresh()} style={{ color: "var(--text-secondary)" }}>
          <RefreshCw className="h-3.5 w-3.5" />
        </button>
        <button type="button" onClick={onClose} style={{ color: "var(--text-muted)" }}>
          <X className="h-4 w-4" />
        </button>
      </div>

      {err && (
        <div className="px-3 py-1.5 text-[11.5px]" style={{ color: "var(--status-err)", backgroundColor: "var(--bg-surface)" }}>
          {err}
        </div>
      )}

      <div className="flex min-h-0 flex-1">
        {/* Tree */}
        <div className="flex w-52 shrink-0 flex-col border-r" style={{ borderColor: "var(--border-subtle)", backgroundColor: "var(--bg-surface)" }}>
          <div className="flex items-center gap-1.5 border-b px-2 py-1.5" style={{ borderColor: "var(--border-subtle)" }}>
            <Search className="h-3 w-3" style={{ color: "var(--text-muted)" }} />
            <input
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
              placeholder="Filter files..."
              className="flex-1 bg-transparent text-[11.5px] outline-none"
              style={{ color: "var(--text-primary)" }}
            />
          </div>
          <div className="flex-1 overflow-y-auto p-1 text-[11.5px]">
            {filtered.map((e) => (
              <button
                key={e.path}
                type="button"
                disabled={e.is_dir}
                onClick={() => void openFile(e.path)}
                className="flex w-full items-center gap-1.5 rounded px-2 py-1 text-left disabled:opacity-60"
                style={{
                  backgroundColor: selectedPath === e.path ? "var(--accent-soft)" : "transparent",
                  color: e.is_dir ? "var(--text-muted)" : "var(--text-secondary)",
                }}
              >
                {e.is_dir ? <FolderOpen className="h-3 w-3 shrink-0" /> : <FileCode className="h-3 w-3 shrink-0" />}
                <span className="min-w-0 flex-1 truncate">{e.path}</span>
                {gitMap[e.path] && (
                  <span className="font-mono text-[10px] font-bold" style={{ color: "var(--status-warn)" }}>
                    {gitMap[e.path]}
                  </span>
                )}
              </button>
            ))}
          </div>
        </div>

        {/* Viewer / Editor */}
        <div className="flex min-w-0 flex-1 flex-col">
          {selectedPath ? (
            <>
              <div className="flex items-center justify-between border-b px-3 py-1.5 text-[11.5px]" style={{ borderColor: "var(--border-subtle)" }}>
                <span className="truncate font-mono" style={{ color: "var(--text-secondary)" }}>
                  {selectedPath}
                </span>
                <div className="flex items-center gap-2">
                  {savedMsg && <span style={{ color: "var(--status-ok)" }}>{savedMsg}</span>}
                  <button
                    type="button"
                    onClick={() =>
                      void writeFile(root, selectedPath, content).then(() => {
                        setSavedMsg("Saved");
                        void refresh();
                        setTimeout(() => setSavedMsg(""), 1500);
                      })
                    }
                    className="inline-flex items-center gap-1 rounded px-2 py-0.5 text-[11px] font-semibold text-white"
                    style={{ backgroundColor: "var(--accent)" }}
                  >
                    <Save className="h-3 w-3" /> Save
                  </button>
                </div>
              </div>
              <textarea
                value={content}
                onChange={(e) => setContent(e.target.value)}
                spellCheck={false}
                className="flex-1 resize-none bg-transparent p-3 font-mono text-[11.5px] leading-relaxed outline-none"
                style={{ color: "var(--text-primary)" }}
              />
            </>
          ) : (
            <div className="flex flex-1 items-center justify-center text-[12.5px]" style={{ color: "var(--text-muted)" }}>
              Select a file to view or edit
            </div>
          )}
        </div>
      </div>
    </section>
  );
}

export function ReviewPanel({
  root,
  onClose,
}: {
  root: string;
  onClose: () => void;
}) {
  const [tab, setTab] = React.useState<"changes" | "approvals" | "audit">("changes");
  const [files, setFiles] = React.useState<GitFileStatus[]>([]);
  const [selected, setSelected] = React.useState<string | null>(null);
  const [diff, setDiff] = React.useState("");
  const [approvals, setApprovals] = React.useState<PendingApproval[]>([]);
  const [auditVerify, setAuditVerify] = React.useState<AuditVerify | null>(null);
  const [auditEntries, setAuditEntries] = React.useState<AuditEntry[]>([]);

  const load = React.useCallback(async () => {
    const [gs, ap, au] = await Promise.all([
      fetchGitStatus(root),
      fetchApprovals(),
      fetchAudit(),
    ]);
    setFiles(gs.files);
    setApprovals(ap);
    setAuditVerify(au.verify);
    setAuditEntries(au.entries);
    setDiff(await fetchGitDiff(root, selected ?? undefined));
  }, [root, selected]);

  React.useEffect(() => {
    void load();
  }, [load]);

  const pendingCount = approvals.filter((a) => a.status === "pending").length;

  return (
    <section
      className="flex h-full w-[480px] max-w-[50vw] shrink-0 flex-col border-l"
      style={{ backgroundColor: "var(--bg-base)", borderColor: "var(--border-subtle)" }}
    >
      <div className="flex h-11 shrink-0 items-center justify-between border-b px-3" style={{ borderColor: "var(--border-subtle)" }}>
        <div className="flex items-center gap-1">
          {(
            [
              ["changes", `Changes (${files.length})`],
              ["approvals", `Approvals (${pendingCount})`],
              ["audit", "Audit"],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              onClick={() => setTab(id)}
              className="rounded px-2.5 py-1 text-[11.5px] font-medium"
              style={{
                backgroundColor: tab === id ? "var(--accent-soft)" : "transparent",
                color: tab === id ? "var(--accent)" : "var(--text-secondary)",
              }}
            >
              {label}
            </button>
          ))}
        </div>
        <div className="flex items-center gap-1.5">
          <button type="button" onClick={() => void load()} style={{ color: "var(--text-secondary)" }}>
            <RefreshCw className="h-3.5 w-3.5" />
          </button>
          <button type="button" onClick={onClose} style={{ color: "var(--text-muted)" }}>
            <X className="h-4 w-4" />
          </button>
        </div>
      </div>

      <div className="flex-1 overflow-y-auto p-3 text-[12px]">
        {tab === "changes" && (
          <div className="space-y-3">
            {files.length === 0 ? (
              <div className="py-8 text-center" style={{ color: "var(--text-muted)" }}>
                Working tree is clean.
              </div>
            ) : (
              <div className="space-y-1">
                {files.map((f) => (
                  <div
                    key={f.path}
                    className="flex items-center justify-between rounded-lg px-2.5 py-1.5"
                    style={{
                      backgroundColor: selected === f.path ? "var(--accent-soft)" : "var(--bg-surface)",
                      border: "1px solid var(--border-subtle)",
                    }}
                  >
                    <button
                      type="button"
                      onClick={() => setSelected(f.path)}
                      className="min-w-0 flex-1 truncate text-left font-mono text-[11.5px]"
                    >
                      <span className="mr-2 font-bold" style={{ color: "var(--status-warn)" }}>
                        {f.code}
                      </span>
                      {f.path}
                    </button>
                    <button
                      type="button"
                      title="Revert file"
                      onClick={() => void revertGitFile(root, f.path).then(load)}
                      style={{ color: "var(--status-err)" }}
                    >
                      <RotateCcw className="h-3.5 w-3.5" />
                    </button>
                  </div>
                ))}
              </div>
            )}

            {diff && (
              <div
                className="overflow-x-auto rounded-lg p-2 font-mono text-[11px]"
                style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}
              >
                {diff.split("\n").map((line, i) => (
                  <div
                    key={i}
                    style={{
                      backgroundColor: line.startsWith("+") && !line.startsWith("+++")
                        ? "var(--diff-add-bg)"
                        : line.startsWith("-") && !line.startsWith("---")
                          ? "var(--diff-del-bg)"
                          : "transparent",
                    }}
                  >
                    {line || " "}
                  </div>
                ))}
              </div>
            )}
          </div>
        )}

        {tab === "approvals" && (
          <div className="space-y-2">
            {approvals.length === 0 ? (
              <div className="py-8 text-center" style={{ color: "var(--text-muted)" }}>
                No paused commands. Try running <code>sudo ls</code> in Terminal Quick Run!
              </div>
            ) : (
              approvals.map((a) => (
                <div
                  key={a.id}
                  className="space-y-2 rounded-xl p-3"
                  style={{
                    backgroundColor: "var(--bg-surface)",
                    border: `1px solid ${a.status === "pending" ? "var(--status-warn)" : "var(--border-subtle)"}`,
                  }}
                >
                  <div className="flex items-center justify-between">
                    <span className="inline-flex items-center gap-1.5 font-semibold" style={{ color: "var(--status-warn)" }}>
                      <ShieldAlert className="h-3.5 w-3.5" /> {a.status}
                    </span>
                    <span className="font-mono text-[10px]" style={{ color: "var(--text-muted)" }}>
                      sandbox={String(a.sandbox)}
                    </span>
                  </div>
                  <pre className="rounded p-2 font-mono text-[11px]" style={{ backgroundColor: "var(--bg-elevated)" }}>
                    {a.command}
                  </pre>
                  <div className="text-[11px]" style={{ color: "var(--text-secondary)" }}>
                    {a.reason}
                  </div>
                  {a.status === "pending" && (
                    <div className="flex justify-end gap-2">
                      <button
                        type="button"
                        onClick={() => void decideApproval(a.id, "deny").then(load)}
                        className="rounded px-2.5 py-1 text-[11.5px] font-medium"
                        style={{ border: "1px solid var(--border-subtle)", color: "var(--status-err)" }}
                      >
                        Deny
                      </button>
                      <button
                        type="button"
                        onClick={() => void decideApproval(a.id, "approve").then(load)}
                        className="rounded px-2.5 py-1 text-[11.5px] font-semibold text-white"
                        style={{ backgroundColor: "var(--accent)" }}
                      >
                        Approve Once
                      </button>
                    </div>
                  )}
                </div>
              ))
            )}
          </div>
        )}

        {tab === "audit" && (
          <div className="space-y-2.5">
            <div
              className="flex items-center justify-between rounded-xl p-3"
              style={{
                backgroundColor: "var(--bg-surface)",
                border: `1px solid ${auditVerify?.valid ? "var(--status-ok)" : "var(--status-err)"}`,
              }}
            >
              <span className="inline-flex items-center gap-2 font-semibold" style={{ color: auditVerify?.valid ? "var(--status-ok)" : "var(--status-err)" }}>
                <ShieldCheck className="h-4 w-4" />
                {auditVerify?.valid
                  ? `SHA-256 Chain Verified (${auditVerify.total_entries} entries)`
                  : `Chain Broken at #${auditVerify?.broken_at_seq}`}
              </span>
            </div>
            {auditEntries.map((e) => (
              <div
                key={e.seq}
                className="rounded-lg p-2.5 font-mono text-[10.5px]"
                style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}
              >
                <div className="flex justify-between">
                  <span style={{ color: "var(--accent)" }}>
                    #{e.seq} · {e.event_type}
                  </span>
                  <span style={{ color: "var(--text-muted)" }}>{e.entry_hash.slice(0, 12)}…</span>
                </div>
                <div className="mt-1 truncate" style={{ color: "var(--text-secondary)" }}>
                  {e.payload_json}
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </section>
  );
}

export function BrowserPanel({ onClose }: { onClose: () => void }) {
  const [urlInput, setUrlInput] = React.useState("http://127.0.0.1:1420");
  const [activeUrl, setActiveUrl] = React.useState("http://127.0.0.1:1420");
  const [allowJs, setAllowJs] = React.useState(true);
  const [proxyMsg, setProxyMsg] = React.useState<string | null>(null);
  const [cdpOnline, setCdpOnline] = React.useState(false);
  const [tabs, setTabs] = React.useState<{ id?: string; title?: string; url?: string }[]>([]);

  const refreshCdp = React.useCallback(async () => {
    try {
      const r = await fetch("http://127.0.0.1:47821/api/s3/browser/status");
      const st = await r.json();
      setCdpOnline(Boolean(st.cdp_online));
      if (st.cdp_online) {
        const tr = await fetch("http://127.0.0.1:47821/api/s3/browser/tabs");
        const td = await tr.json();
        setTabs(Array.isArray(td.tabs) ? td.tabs : []);
      } else {
        setTabs([]);
      }
    } catch {
      setCdpOnline(false);
    }
  }, []);

  React.useEffect(() => {
    void refreshCdp();
  }, [refreshCdp]);

  const navigate = () => {
    const raw = urlInput.trim();
    if (!raw) return;
    setActiveUrl(/^https?:\/\//i.test(raw) ? raw : `https://${raw}`);
  };

  const openProxied = async () => {
    try {
      const res = await launchProxiedBrowser(activeUrl);
      setProxyMsg(`Launched ${res.binary} via proxy ${res.proxy_addr}`);
    } catch (e) {
      setProxyMsg(String(e));
    }
  };

  const openCdp = async () => {
    try {
      const r = await fetch("http://127.0.0.1:47821/api/s3/browser/launch", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ url: activeUrl }),
      });
      const d = await r.json();
      if (!r.ok) throw new Error(d.error || `HTTP ${r.status}`);
      setProxyMsg(`CDP+Proxy launched (${d.binary} -> :9222, proxy ${d.proxy_addr})`);
      window.setTimeout(() => void refreshCdp(), 1200);
    } catch (e) {
      setProxyMsg(String(e));
    }
  };

  return (
    <section
      className="flex h-full w-[480px] max-w-[50vw] shrink-0 flex-col border-l"
      style={{ backgroundColor: "var(--bg-base)", borderColor: "var(--border-subtle)" }}
    >
      <div className="flex h-11 shrink-0 items-center gap-1.5 border-b px-3" style={{ borderColor: "var(--border-subtle)" }}>
        <Globe className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
        <input
          value={urlInput}
          onChange={(e) => setUrlInput(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") navigate();
          }}
          className="min-w-0 flex-1 rounded px-2 py-1 font-mono text-[11.5px] outline-none"
          style={{ backgroundColor: "var(--bg-elevated)", color: "var(--text-primary)" }}
        />
        <label className="inline-flex cursor-pointer items-center gap-1 text-[10.5px]" style={{ color: "var(--text-muted)" }}>
          <input type="checkbox" checked={allowJs} onChange={(e) => setAllowJs(e.target.checked)} />
          JS
        </label>
        <button
          type="button"
          onClick={() => void openCdp()}
          title="Launch Chromium with CDP (:9222) + local MITM proxy (:8080)"
          className="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium"
          style={{ backgroundColor: cdpOnline ? "var(--accent)" : "var(--accent-soft)", color: cdpOnline ? "#fff" : "var(--text-primary)", border: "1px solid var(--border-subtle)" }}
        >
          {cdpOnline ? `CDP (${tabs.length})` : "CDP+Proxy"}
        </button>
        <button
          type="button"
          onClick={() => void openProxied()}
          title="Launch Chromium routed through local MITM proxy (127.0.0.1:8080)"
          className="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-medium"
          style={{ backgroundColor: "var(--bg-elevated)", color: "var(--text-secondary)", border: "1px solid var(--border-subtle)" }}
        >
          Proxy
        </button>
        <button type="button" onClick={() => void refreshCdp()} style={{ color: "var(--text-muted)" }} title="Refresh CDP tabs">
          <RefreshCw className="h-3 w-3" />
        </button>
        <a href={activeUrl} target="_blank" rel="noreferrer" style={{ color: "var(--text-secondary)" }}>
          <ExternalLink className="h-3.5 w-3.5" />
        </a>
        <button type="button" onClick={onClose} style={{ color: "var(--text-muted)" }}>
          <X className="h-4 w-4" />
        </button>
      </div>
      {tabs.length > 0 && (
        <div className="flex gap-1 overflow-x-auto border-b px-2 py-1" style={{ borderColor: "var(--border-subtle)", backgroundColor: "var(--bg-surface)" }}>
          {tabs.slice(0, 6).map((t, i) => (
            <button
              key={t.id ?? i}
              type="button"
              onClick={() => {
                if (t.url) {
                  setUrlInput(t.url);
                  setActiveUrl(t.url);
                }
              }}
              className="max-w-[140px] shrink-0 truncate rounded px-1.5 py-0.5 font-mono text-[9.5px]"
              style={{ backgroundColor: "var(--bg-elevated)", color: "var(--text-secondary)", border: "1px solid var(--border-subtle)" }}
            >
              {t.title || t.url || "Tab"}
            </button>
          ))}
        </div>
      )}
      {proxyMsg && (
        <div className="border-b px-3 py-1 font-mono text-[10px]" style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)", backgroundColor: "var(--bg-surface)" }}>
          {proxyMsg}
        </div>
      )}
      <div className="flex-1 bg-white">
        <iframe
          title="Crenel Browser"
          src={activeUrl}
          sandbox={allowJs ? "allow-scripts allow-forms allow-same-origin" : ""}
          className="h-full w-full border-0"
        />
      </div>
    </section>
  );
}
