import React from "react";
import { X, Download, CheckCircle2, Trash2, Search, Play } from "lucide-react";
import type { ArtifactRecord } from "../lib/api";
import { MarkdownView } from "./MarkdownView";

export const ARTIFACT_CSP =
  "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; connect-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none';";

function escapeHtmlText(raw: string): string {
  return raw
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

/**
 * Wraps untrusted HTML artifact markup with a strict Content-Security-Policy
 * blocking network egress, framing, forms, plugins, and base-URI hijacking.
 * Used alongside `<iframe sandbox="allow-scripts" referrerPolicy="no-referrer">`
 * (deliberately omitting `allow-same-origin`, `allow-top-navigation`, `allow-popups`, and `allow-forms`).
 */
export function wrapSandboxedHtml(rawHtml: string): string {
  const cspTag = `<meta http-equiv="Content-Security-Policy" content="${ARTIFACT_CSP}">`;
  const referrerTag = `<meta name="referrer" content="no-referrer">`;
  const injected = `${cspTag}\n${referrerTag}`;
  if (/<head[\s>]/i.test(rawHtml)) {
    return rawHtml.replace(/<head([^>]*)>/i, `<head$1>\n${injected}`);
  }
  return `<!doctype html><html><head><meta charset="utf-8">\n${injected}\n</head><body>${rawHtml}</body></html>`;
}

export function ArtifactDrawer({
  artifact,
  onClose,
  onApprove,
  onDelete,
}: {
  artifact: ArtifactRecord;
  onClose: () => void;
  onApprove: (id: string) => void;
  onDelete: (id: string) => void;
}) {
  const [findOpen, setFindOpen] = React.useState(false);
  const [findTerm, setFindTerm] = React.useState("");
  const slug = artifact.title.toLowerCase().replace(/[^a-z0-9]+/g, "-");

  React.useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
        e.preventDefault();
        setFindOpen((v) => !v);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const matchCount = React.useMemo(() => {
    if (!findTerm.trim()) return 0;
    const escaped = findTerm.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    return (artifact.content.match(new RegExp(escaped, "gi")) ?? []).length;
  }, [artifact.content, findTerm]);

  const exportFile = (ext: string, mime: string, body: string) => {
    const blob = new Blob([body], { type: mime });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${slug}.${ext}`;
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <section
      className="flex h-full w-[440px] max-w-[46vw] shrink-0 flex-col border-l"
      style={{ backgroundColor: "var(--bg-base)", borderColor: "var(--border-subtle)" }}
    >
      <div
        className="flex h-11 shrink-0 items-center justify-between gap-2 border-b px-3"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <div className="flex min-w-0 items-center gap-2">
          <h2 className="truncate text-[13px] font-semibold">{artifact.title}</h2>
          <span
            className="rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase"
            style={{
              backgroundColor: "var(--accent-soft)",
              color: artifact.status === "approved" ? "var(--status-ok)" : "var(--accent)",
            }}
          >
            {artifact.status}
          </span>
        </div>
        <div className="flex items-center gap-1">
          <button
            type="button"
            title="Find (Ctrl+F)"
            onClick={() => setFindOpen((v) => !v)}
            className="rounded p-1.5"
            style={{ color: "var(--text-secondary)" }}
          >
            <Search className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            title="Export Markdown"
            onClick={() => exportFile("md", "text/markdown", artifact.content)}
            className="rounded p-1.5"
            style={{ color: "var(--text-secondary)" }}
          >
            <Download className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            title="Export HTML"
            onClick={() =>
              exportFile(
                "html",
                "text/html",
                wrapSandboxedHtml(
                  `<!doctype html><html><head><meta charset="utf-8"><title>${escapeHtmlText(artifact.title)}</title></head><body style="font-family:system-ui;max-width:860px;margin:2rem auto;padding:0 1rem"><pre style="white-space:pre-wrap">${escapeHtmlText(artifact.content)}</pre></body></html>`
                )
              )
            }
            className="rounded px-1.5 py-1 text-[10px] font-semibold"
            style={{ color: "var(--text-secondary)" }}
          >
            HTML
          </button>
          <button
            type="button"
            onClick={() => onDelete(artifact.id)}
            className="rounded p-1.5"
            style={{ color: "var(--text-muted)" }}
          >
            <Trash2 className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1.5"
            style={{ color: "var(--text-muted)" }}
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      </div>

      {findOpen && (
        <div
          className="flex items-center gap-2 border-b px-3 py-1.5 text-[12px]"
          style={{ backgroundColor: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          <Search className="h-3.5 w-3.5" style={{ color: "var(--text-muted)" }} />
          <input
            autoFocus
            value={findTerm}
            onChange={(e) => setFindTerm(e.target.value)}
            placeholder="Search inside artifact..."
            className="flex-1 bg-transparent outline-none"
            style={{ color: "var(--text-primary)" }}
          />
          {findTerm && (
            <span className="font-mono text-[11px]" style={{ color: "var(--text-muted)" }}>
              {matchCount} match(es)
            </span>
          )}
        </div>
      )}

      <div className="flex-1 overflow-y-auto p-5">
        {artifact.kind === "html" ? (
          <iframe
            title={artifact.title}
            sandbox="allow-scripts"
            referrerPolicy="no-referrer"
            srcDoc={wrapSandboxedHtml(artifact.content)}
            className="h-full min-h-[420px] w-full rounded-xl"
            style={{ border: "1px solid var(--border-subtle)" }}
          />
        ) : (
          <MarkdownView content={artifact.content} />
        )}
      </div>

      {artifact.request_feedback && (
        <div
          className="flex items-center justify-between border-t px-4 py-2.5"
          style={{ backgroundColor: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          {artifact.status === "approved" ? (
            <span className="inline-flex items-center gap-1.5 text-[12px] font-medium" style={{ color: "var(--status-ok)" }}>
              <CheckCircle2 className="h-4 w-4" /> Approved
            </span>
          ) : (
            <>
              <span className="text-[12px]" style={{ color: "var(--text-secondary)" }}>
                Review artifact before proceeding.
              </span>
              <button
                type="button"
                onClick={() => onApprove(artifact.id)}
                className="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-[12px] font-semibold text-white"
                style={{ backgroundColor: "var(--accent)" }}
              >
                <Play className="h-3.5 w-3.5" /> Proceed
              </button>
            </>
          )}
        </div>
      )}
    </section>
  );
}
