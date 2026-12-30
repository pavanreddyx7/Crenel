import React from "react";
import { X, FileJson } from "lucide-react";
import { getTranscript, type TranscriptEntry } from "../lib/api";

export function TranscriptDrawer({
  convId,
  onClose,
}: {
  convId: string;
  onClose: () => void;
}) {
  const [full, setFull] = React.useState(false);
  const [entries, setEntries] = React.useState<TranscriptEntry[]>([]);

  React.useEffect(() => {
    void getTranscript(convId, full).then(setEntries).catch(() => setEntries([]));
  }, [convId, full]);

  return (
    <section
      className="flex h-full w-[400px] max-w-[44vw] shrink-0 flex-col border-l"
      style={{ backgroundColor: "var(--bg-base)", borderColor: "var(--border-subtle)" }}
    >
      <div
        className="flex h-11 shrink-0 items-center justify-between border-b px-3"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <div className="flex items-center gap-2 text-[13px] font-semibold">
          <FileJson className="h-4 w-4" style={{ color: "var(--accent)" }} />
          <span>Transcript</span>
        </div>
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() => setFull(false)}
            className="rounded px-2 py-0.5 text-[11px] font-medium"
            style={{
              backgroundColor: !full ? "var(--accent-soft)" : "var(--bg-elevated)",
              color: !full ? "var(--accent)" : "var(--text-secondary)",
            }}
          >
            Compact
          </button>
          <button
            type="button"
            onClick={() => setFull(true)}
            className="rounded px-2 py-0.5 text-[11px] font-medium"
            style={{
              backgroundColor: full ? "var(--accent-soft)" : "var(--bg-elevated)",
              color: full ? "var(--accent)" : "var(--text-secondary)",
            }}
          >
            Full
          </button>
          <button type="button" onClick={onClose} className="rounded p-1" style={{ color: "var(--text-muted)" }}>
            <X className="h-4 w-4" />
          </button>
        </div>
      </div>

      <div className="flex-1 space-y-2 overflow-y-auto p-3 text-[11.5px]">
        {entries.length === 0 ? (
          <div className="py-8 text-center" style={{ color: "var(--text-muted)" }}>
            No JSONL entries yet.
          </div>
        ) : (
          entries.map((e) => (
            <div
              key={e.seq}
              className="rounded-lg p-2.5"
              style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}
            >
              <div className="mb-1 flex justify-between font-mono text-[10px]">
                <span style={{ color: "var(--accent)" }}>
                  #{e.seq} · {e.role}
                </span>
                <span style={{ color: "var(--text-muted)" }}>
                  {e.truncated ? "truncated · " : ""}
                  {new Date(e.timestamp).toLocaleTimeString()}
                </span>
              </div>
              <pre className="max-h-48 overflow-auto whitespace-pre-wrap break-words font-mono text-[11px]" style={{ color: "var(--text-secondary)" }}>
                {e.content}
              </pre>
            </div>
          ))
        )}
      </div>
    </section>
  );
}
