import React from "react";
import {
  X,
  Plus,
  Check,
  Trash2,
  Download,
  FileText,
  Sparkles,
  Bot,
  GitBranch,
  RefreshCw,
} from "lucide-react";
import {
  applyProfile,
  createEdge,
  createFinding,
  deleteEdge,
  deleteEvidence,
  deleteFinding,
  getGraph,
  getMarkdownReport,
  getMermaidReport,
  ingestFindings,
  listAgentPresets,
  listEvidence,
  listProfiles,
  listSecuritySkills,
  patchFindingStatus,
  sarifReportUrl,
  searchToolRouter,
  storeEvidence,
  suggestProfiles,
  upsertAsset,
  verifyEvidence,
  type EvidenceRecord,
  type EvidenceVerifyResult,
  type FindingRecord,
  type GraphSnapshot,
  type ProfileSuggestion,
  type RiskTier,
  type RouterSearchResult,
  type SecurityAgentPreset,
  type SecurityProfile,
  type SecuritySkill,
} from "../lib/s2Api";
import { spawnSubagent } from "../lib/l4Api";

type HubTab = "findings" | "graph" | "profiles" | "router" | "evidence" | "reports";

function sevColor(sev: string): string {
  switch (sev) {
    case "critical":
    case "high":
      return "var(--status-err)";
    case "medium":
      return "var(--status-warn)";
    case "low":
      return "var(--accent)";
    default:
      return "var(--text-muted)";
  }
}

export function SecurityHubPanel({
  workspaceRoot,
  onClose,
  onSaveArtifact,
  onSubagentSpawned,
}: {
  workspaceRoot: string;
  onClose: () => void;
  onSaveArtifact: (title: string, kind: "markdown" | "mermaid", content: string) => void;
  onSubagentSpawned: () => void;
}) {
  const [tab, setTab] = React.useState<HubTab>("findings");
  const [graph, setGraph] = React.useState<GraphSnapshot>({ assets: [], findings: [], edges: [] });
  const [profiles, setProfiles] = React.useState<SecurityProfile[]>([]);
  const [suggestions, setSuggestions] = React.useState<ProfileSuggestion[]>([]);
  const [presets, setPresets] = React.useState<SecurityAgentPreset[]>([]);
  const [selectedProfile, setSelectedProfile] = React.useState("fintech");
  const [reportMd, setReportMd] = React.useState("");
  const [targetHint, setTargetHint] = React.useState("");
  const [notice, setNotice] = React.useState<string | null>(null);
  const [err, setErr] = React.useState<string | null>(null);

  // Add finding form
  const [fTitle, setFTitle] = React.useState("");
  const [fSev, setFSev] = React.useState("high");
  const [fAsset, setFAsset] = React.useState("api.local");
  const [fEndpoint, setFEndpoint] = React.useState("/api/v1/items");
  const [fCwe, setFCwe] = React.useState("CWE-639");
  const [fRem, setFRem] = React.useState("");

  // Add edge form
  const [srcLabel, setSrcLabel] = React.useState("api.local");
  const [rel, setRel] = React.useState("exposes");
  const [dstLabel, setDstLabel] = React.useState("Weak JWT");

  // S3: Scanner ingest & 3-tier tool router
  const [ingestOpen, setIngestOpen] = React.useState(false);
  const [ingestFmt, setIngestFmt] = React.useState("auto");
  const [ingestPayload, setIngestPayload] = React.useState("");
  const [routerQ, setRouterQ] = React.useState("fintech jwt secrets");
  const [routerMaxRisk, setRouterMaxRisk] = React.useState<RiskTier>("active_safe");
  const [routerRes, setRouterRes] = React.useState<RouterSearchResult | null>(null);

  // S8: Evidence Vault & Built-in Security Skills
  const [evidence, setEvidence] = React.useState<EvidenceRecord[]>([]);
  const [skills, setSkills] = React.useState<SecuritySkill[]>([]);
  const [evLabel, setEvLabel] = React.useState("");
  const [evContent, setEvContent] = React.useState("");
  const [evVerify, setEvVerify] = React.useState<Record<string, EvidenceVerifyResult>>({});

  const flash = (m: string) => {
    setNotice(m);
    window.setTimeout(() => setNotice(null), 2800);
  };

  const refresh = React.useCallback(async () => {
    try {
      const [g, pr, ag] = await Promise.all([
        getGraph(),
        listProfiles(),
        listAgentPresets(),
      ]);
      setGraph(g);
      setProfiles(pr.profiles);
      setPresets(ag.presets);
      setErr(null);
    } catch (e) {
      setErr(String(e));
    }
  }, []);

  React.useEffect(() => {
    void refresh();
  }, [refresh]);

  React.useEffect(() => {
    if (tab === "reports") {
      void getMarkdownReport(selectedProfile)
        .then(setReportMd)
        .catch((e) => setErr(String(e)));
    }
    if (tab === "router") {
      void searchToolRouter({
        query: routerQ,
        profile: selectedProfile,
        max_risk: routerMaxRisk,
        limit: 12,
      })
        .then(setRouterRes)
        .catch((e) => setErr(String(e)));
    }
    if (tab === "evidence") {
      void Promise.all([listEvidence(), listSecuritySkills()])
        .then(([ev, sk]) => {
          setEvidence(ev.evidence);
          setSkills(sk.skills);
        })
        .catch((e) => setErr(String(e)));
    }
  }, [tab, selectedProfile, routerQ, routerMaxRisk, graph.findings.length, graph.edges.length]);

  const handleAddFinding = async () => {
    if (!fTitle.trim()) return;
    try {
      const res = await createFinding({
        title: fTitle,
        severity: fSev,
        cvss: fSev === "critical" ? 9.1 : fSev === "high" ? 7.8 : fSev === "medium" ? 5.3 : 3.1,
        cwe: fCwe,
        asset: fAsset,
        endpoint: fEndpoint,
        remediation: fRem,
      });
      setFTitle("");
      setFRem("");
      flash(res.deduplicated ? "Duplicate finding skipped (SHA-256 match)" : "Finding saved");
      await refresh();
    } catch (e) {
      setErr(String(e));
    }
  };

  const handleAddEdge = async () => {
    if (!srcLabel.trim() || !dstLabel.trim()) return;
    try {
      const a = await upsertAsset("domain", srcLabel.trim());
      await createEdge({
        src_id: a.asset.id,
        src_label: srcLabel.trim(),
        dst_id: dstLabel.trim().toLowerCase().replace(/[^a-z0-9]+/g, "_"),
        dst_label: dstLabel.trim(),
        relation: rel.trim() || "leads_to",
      });
      flash("Attack-path edge added");
      await refresh();
    } catch (e) {
      setErr(String(e));
    }
  };

  const handleAutoDetect = async () => {
    try {
      const res = await suggestProfiles(workspaceRoot, targetHint);
      setSuggestions(res.suggestions);
      if (res.suggestions[0]) {
        setSelectedProfile(res.suggestions[0].profile_id);
        flash(`Top match: ${res.suggestions[0].name} (${res.suggestions[0].confidence}%)`);
      }
    } catch (e) {
      setErr(String(e));
    }
  };

  const handleApplyProfile = async (id: string) => {
    try {
      const res = await applyProfile(id);
      setSelectedProfile(id);
      flash(
        res.fabric_synced
          ? `Applied ${res.profile.name} (max_rps=${res.scope.max_rps}, synced)`
          : `Applied ${res.profile.name} locally (max_rps=${res.scope.max_rps})`
      );
    } catch (e) {
      setErr(String(e));
    }
  };

  const handleSpawnPreset = async (p: SecurityAgentPreset) => {
    try {
      await spawnSubagent({
        role: p.role,
        prompt: p.prompt,
        model: p.model_hint,
        workspace_mode: p.workspace_mode,
      });
      onSubagentSpawned();
      flash(`Spawned ${p.role} into Subagents`);
    } catch (e) {
      setErr(String(e));
    }
  };

  const countSev = (s: FindingRecord["severity"]) =>
    graph.findings.filter((f) => f.severity === s).length;

  // Build simple deterministic layered SVG positions for attack-path graph
  const graphLayout = React.useMemo(() => {
    const nodeMap = new Map<string, { id: string; label: string }>();
    for (const e of graph.edges) {
      if (!nodeMap.has(e.src_id)) nodeMap.set(e.src_id, { id: e.src_id, label: e.src_label });
      if (!nodeMap.has(e.dst_id)) nodeMap.set(e.dst_id, { id: e.dst_id, label: e.dst_label });
    }
    const nodes = Array.from(nodeMap.values());
    const pos = new Map<string, { x: number; y: number }>();
    nodes.forEach((n, idx) => {
      const col = idx % 2;
      const row = Math.floor(idx / 2);
      pos.set(n.id, { x: col === 0 ? 110 : 350, y: 48 + row * 72 });
    });
    const height = Math.max(180, Math.ceil(nodes.length / 2) * 72 + 40);
    return { nodes, pos, height };
  }, [graph.edges]);

  return (
    <section
      className="flex h-full w-[520px] max-w-[54vw] shrink-0 flex-col border-l"
      style={{ backgroundColor: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
    >
      <div className="flex h-11 items-center justify-between border-b px-3" style={{ borderColor: "var(--border-subtle)" }}>
        <div className="flex items-center gap-2">
          <GitBranch className="h-4 w-4" style={{ color: "var(--accent)" }} />
          <span className="text-[12.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
            Findings, Graph & Profiles
          </span>
        </div>
        <div className="flex items-center gap-1">
          <button type="button" onClick={() => void refresh()} className="rounded p-1" style={{ color: "var(--text-secondary)" }}>
            <RefreshCw className="h-3.5 w-3.5" />
          </button>
          <button type="button" onClick={onClose} className="rounded p-1" style={{ color: "var(--text-muted)" }}>
            <X className="h-4 w-4" />
          </button>
        </div>
      </div>

      <div className="flex gap-1 border-b px-3 py-1.5" style={{ borderColor: "var(--border-subtle)" }}>
        {(
          [
            ["findings", `Findings (${graph.findings.length})`],
            ["graph", `Graph (${graph.edges.length})`],
            ["profiles", "Profiles"],
            ["router", "Router"],
            ["evidence", "Vault"],
            ["reports", "Reports"],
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

      {tab === "findings" && (
        <div className="flex flex-1 flex-col overflow-hidden">
          <div className="flex gap-2 border-b px-3 py-2 font-mono text-[10.5px]" style={{ borderColor: "var(--border-subtle)" }}>
            {(["critical", "high", "medium", "low", "info"] as const).map((s) => (
              <span key={s} style={{ color: sevColor(s) }}>
                {s.toUpperCase()}: {countSev(s)}
              </span>
            ))}
          </div>

          <div className="space-y-1.5 border-b p-2.5" style={{ borderColor: "var(--border-subtle)", backgroundColor: "var(--bg-elevated)" }}>
            <div className="flex gap-1.5">
              <input
                value={fTitle}
                onChange={(e) => setFTitle(e.target.value)}
                placeholder="Finding title (auto-deduped by SHA-256)..."
                className="flex-1 rounded px-2 py-1 text-[11.5px] outline-none"
                style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
              />
              <select
                value={fSev}
                onChange={(e) => setFSev(e.target.value)}
                className="rounded px-1.5 py-1 text-[11px] outline-none"
                style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}
              >
                <option value="critical">Critical</option>
                <option value="high">High</option>
                <option value="medium">Medium</option>
                <option value="low">Low</option>
                <option value="info">Info</option>
              </select>
            </div>
            <div className="flex gap-1.5">
              <input value={fAsset} onChange={(e) => setFAsset(e.target.value)} placeholder="Asset" className="w-28 rounded px-2 py-1 font-mono text-[10.5px] outline-none" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }} />
              <input value={fEndpoint} onChange={(e) => setFEndpoint(e.target.value)} placeholder="/endpoint" className="flex-1 rounded px-2 py-1 font-mono text-[10.5px] outline-none" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }} />
              <input value={fCwe} onChange={(e) => setFCwe(e.target.value)} placeholder="CWE" className="w-20 rounded px-2 py-1 font-mono text-[10.5px] outline-none" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }} />
              <button
                type="button"
                onClick={() => void handleAddFinding()}
                className="inline-flex items-center gap-1 rounded px-2.5 py-1 text-[11px] font-semibold text-white"
                style={{ backgroundColor: "var(--accent)" }}
              >
                <Plus className="h-3 w-3" /> Add
              </button>
              <button
                type="button"
                onClick={() => setIngestOpen((v) => !v)}
                className="rounded px-2 py-1 text-[10.5px]"
                style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}
              >
                Ingest
              </button>
            </div>
            {ingestOpen && (
              <div className="space-y-1.5 rounded-lg p-2" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
                <div className="flex items-center justify-between gap-2">
                  <select
                    value={ingestFmt}
                    onChange={(e) => setIngestFmt(e.target.value)}
                    className="rounded px-1.5 py-0.5 text-[11px] outline-none"
                    style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
                  >
                    <option value="auto">Auto-detect</option>
                    <option value="sarif">SARIF v2.1.0</option>
                    <option value="nuclei">Nuclei JSONL</option>
                    <option value="semgrep">Semgrep JSON</option>
                    <option value="gitleaks">Gitleaks JSON</option>
                    <option value="trivy">Trivy JSON</option>
                    <option value="nmap">Nmap XML</option>
                    <option value="ffuf">ffuf JSON</option>
                  </select>
                  <button
                    type="button"
                    onClick={() =>
                      void ingestFindings(ingestFmt, ingestPayload)
                        .then((r) => {
                          flash(`Ingested ${r.format}: ${r.created} new, ${r.deduplicated} dup skipped`);
                          setIngestPayload("");
                          setIngestOpen(false);
                          return refresh();
                        })
                        .catch((e) => setErr(String(e)))
                    }
                    className="rounded px-2.5 py-0.5 text-[11px] font-semibold text-white"
                    style={{ backgroundColor: "var(--accent)" }}
                  >
                    Parse & Ingest
                  </button>
                </div>
                <textarea
                  rows={4}
                  value={ingestPayload}
                  onChange={(e) => setIngestPayload(e.target.value)}
                  placeholder="Paste SARIF, Nuclei JSONL, Semgrep, Gitleaks, or Trivy JSON output (Gitleaks secrets are auto-masked)..."
                  className="w-full rounded p-1.5 font-mono text-[10.5px] outline-none"
                  style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
                />
              </div>
            )}
          </div>

          <div className="flex-1 space-y-2 overflow-y-auto p-2.5">
            {graph.findings.length === 0 ? (
              <div className="p-4 text-center text-[12px]" style={{ color: "var(--text-muted)" }}>
                No findings yet. Add one above or click <strong>Save Finding</strong> on any captured HTTP request in <strong>Proxy & Repeater</strong>.
              </div>
            ) : (
              graph.findings.map((f) => (
                <div key={f.id} className="rounded-lg p-2.5" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}>
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <span className="font-mono text-[10px] font-bold" style={{ color: sevColor(f.severity) }}>
                          {f.severity.toUpperCase()} {f.cvss.toFixed(1)}
                        </span>
                        <span className="rounded px-1.5 py-0.5 font-mono text-[9.5px]" style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-muted)" }}>
                          {f.status}
                        </span>
                        {f.cwe && <span className="font-mono text-[9.5px]" style={{ color: "var(--text-muted)" }}>{f.cwe}</span>}
                      </div>
                      <p className="mt-1 text-[12.5px] font-semibold" style={{ color: "var(--text-primary)" }}>{f.title}</p>
                      <p className="font-mono text-[10.5px]" style={{ color: "var(--text-secondary)" }}>{f.asset}{f.endpoint}</p>
                    </div>
                    <button type="button" onClick={() => void deleteFinding(f.id).then(refresh)} style={{ color: "var(--text-muted)" }}>
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                  <div className="mt-2 flex gap-1.5">
                    {(["confirmed", "false_positive", "remediated"] as const).map((st) => (
                      <button
                        key={st}
                        type="button"
                        onClick={() => void patchFindingStatus(f.id, st).then(refresh)}
                        className="rounded px-2 py-0.5 text-[10px]"
                        style={{
                          backgroundColor: f.status === st ? "var(--accent-soft)" : "var(--bg-surface)",
                          color: f.status === st ? "var(--text-primary)" : "var(--text-muted)",
                          border: "1px solid var(--border-subtle)",
                        }}
                      >
                        {st === "confirmed" && <Check className="mr-0.5 inline h-2.5 w-2.5" />}
                        {st.replace("_", " ")}
                      </button>
                    ))}
                  </div>
                </div>
              ))
            )}
          </div>
        </div>
      )}

      {tab === "graph" && (
        <div className="flex flex-1 flex-col overflow-hidden p-2.5">
          <div className="mb-2 flex gap-1.5">
            <input value={srcLabel} onChange={(e) => setSrcLabel(e.target.value)} placeholder="Source node" className="w-28 rounded px-2 py-1 text-[11px] outline-none" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }} />
            <input value={rel} onChange={(e) => setRel(e.target.value)} placeholder="relation" className="w-24 rounded px-2 py-1 font-mono text-[11px] outline-none" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }} />
            <input value={dstLabel} onChange={(e) => setDstLabel(e.target.value)} placeholder="Target node / finding" className="flex-1 rounded px-2 py-1 text-[11px] outline-none" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }} />
            <button type="button" onClick={() => void handleAddEdge()} className="rounded px-2.5 py-1 text-[11px] font-semibold text-white" style={{ backgroundColor: "var(--accent)" }}>Link</button>
          </div>
          <div className="flex-1 overflow-auto rounded-lg p-2" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}>
            {graph.edges.length === 0 ? (
              <div className="p-6 text-center text-[12px]" style={{ color: "var(--text-muted)" }}>
                Link assets and findings above to visualize multi-step attack paths.
              </div>
            ) : (
              <svg width="100%" viewBox={`0 0 460 ${graphLayout.height}`} className="overflow-visible">
                <defs>
                  <marker id="arrow" markerWidth="8" markerHeight="6" refX="7" refY="3" orient="auto">
                    <polygon points="0 0, 8 3, 0 6" style={{ fill: "var(--accent)" }} />
                  </marker>
                </defs>
                {graph.edges.map((e) => {
                  const a = graphLayout.pos.get(e.src_id);
                  const b = graphLayout.pos.get(e.dst_id);
                  if (!a || !b) return null;
                  return (
                    <g key={e.id}>
                      <line x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke="var(--accent)" strokeWidth="1.5" markerEnd="url(#arrow)" opacity="0.85" />
                      <text x={(a.x + b.x) / 2} y={(a.y + b.y) / 2 - 5} textAnchor="middle" fontSize="9" style={{ fill: "var(--text-muted)" }}>
                        {e.relation}
                      </text>
                    </g>
                  );
                })}
                {graphLayout.nodes.map((n) => {
                  const p = graphLayout.pos.get(n.id)!;
                  return (
                    <g key={n.id}>
                      <rect x={p.x - 76} y={p.y - 18} width="152" height="36" rx="8" fill="var(--bg-surface)" stroke="var(--border-strong)" />
                      <text x={p.x} y={p.y + 4} textAnchor="middle" fontSize="10.5" style={{ fill: "var(--text-primary)" }}>
                        {n.label.slice(0, 22)}
                      </text>
                    </g>
                  );
                })}
              </svg>
            )}
          </div>
          <div className="mt-2 flex items-center justify-between">
            <button
              type="button"
              onClick={() => void getMermaidReport().then((m) => onSaveArtifact("Attack-Path Graph", "mermaid", m))}
              className="inline-flex items-center gap-1 rounded px-2.5 py-1 text-[11px] font-medium"
              style={{ backgroundColor: "var(--accent-soft)", color: "var(--text-primary)", border: "1px solid var(--border-subtle)" }}
            >
              <FileText className="h-3 w-3" /> Save Mermaid Artifact
            </button>
            {graph.edges.length > 0 && (
              <button
                type="button"
                onClick={() => void deleteEdge(graph.edges[graph.edges.length - 1].id).then(refresh)}
                className="text-[11px]"
                style={{ color: "var(--text-muted)" }}
              >
                Remove last edge
              </button>
            )}
          </div>
        </div>
      )}

      {tab === "profiles" && (
        <div className="flex-1 space-y-3 overflow-y-auto p-3">
          <div className="flex gap-1.5">
            <input
              value={targetHint}
              onChange={(e) => setTargetHint(e.target.value)}
              placeholder="Optional target hint (e.g. payments.bank.local)"
              className="flex-1 rounded px-2 py-1 text-[11.5px] outline-none"
              style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
            />
            <button
              type="button"
              onClick={() => void handleAutoDetect()}
              className="inline-flex items-center gap-1 rounded px-2.5 py-1 text-[11px] font-semibold text-white"
              style={{ backgroundColor: "var(--accent)" }}
            >
              <Sparkles className="h-3 w-3" /> Auto-Detect
            </button>
          </div>

          <div className="space-y-2">
            {profiles.map((p) => {
              const sug = suggestions.find((s) => s.profile_id === p.id);
              return (
                <div key={p.id} className="rounded-lg p-2.5" style={{ backgroundColor: "var(--bg-elevated)", border: `1px solid ${selectedProfile === p.id ? "var(--accent)" : "var(--border-subtle)"}` }}>
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[12.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
                      {p.name}
                      {sug && <span className="ml-2 font-mono text-[10px]" style={{ color: "var(--accent)" }}>{sug.confidence}% match</span>}
                    </span>
                    <button
                      type="button"
                      onClick={() => void handleApplyProfile(p.id)}
                      className="rounded px-2 py-0.5 text-[10.5px] font-medium"
                      style={{ backgroundColor: "var(--accent-soft)", color: "var(--text-primary)", border: "1px solid var(--border-subtle)" }}
                    >
                      Apply (RPS {p.max_rps})
                    </button>
                  </div>
                  <p className="mt-1 text-[11px]" style={{ color: "var(--text-secondary)" }}>{p.description}</p>
                  <div className="mt-1.5 flex flex-wrap gap-1">
                    {p.frameworks.map((fw) => (
                      <span key={fw} className="rounded px-1.5 py-0.5 font-mono text-[9.5px]" style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-muted)" }}>
                        {fw}
                      </span>
                    ))}
                  </div>
                </div>
              );
            })}
          </div>

          <div className="border-t pt-2.5" style={{ borderColor: "var(--border-subtle)" }}>
            <div className="mb-2 text-[11.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
              Security Subagent Presets ({presets.length})
            </div>
            <div className="space-y-1.5">
              {presets.map((ag) => (
                <div key={ag.id} className="flex items-center justify-between gap-2 rounded-lg p-2" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}>
                  <div className="min-w-0">
                    <div className="text-[11.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
                      <Bot className="mr-1 inline h-3 w-3" style={{ color: "var(--accent)" }} />
                      {ag.role}
                      <span className="ml-1.5 font-mono text-[9.5px]" style={{ color: "var(--text-muted)" }}>{ag.risk_tier}</span>
                    </div>
                    <p className="truncate text-[10.5px]" style={{ color: "var(--text-secondary)" }}>{ag.description}</p>
                  </div>
                  <button
                    type="button"
                    onClick={() => void handleSpawnPreset(ag)}
                    className="shrink-0 rounded px-2 py-0.5 text-[10.5px] font-medium text-white"
                    style={{ backgroundColor: "var(--accent)" }}
                  >
                    Spawn
                  </button>
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {tab === "router" && (
        <div className="flex flex-1 flex-col gap-2 overflow-hidden p-3">
          <div className="flex gap-1.5">
            <input
              value={routerQ}
              onChange={(e) => setRouterQ(e.target.value)}
              placeholder="Search catalog (e.g. jwt secrets iac k8s)..."
              className="flex-1 rounded px-2 py-1 text-[11.5px] outline-none"
              style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
            />
            <select
              value={routerMaxRisk}
              onChange={(e) => setRouterMaxRisk(e.target.value as RiskTier)}
              className="rounded px-1.5 py-1 text-[11px] outline-none"
              style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}
            >
              <option value="passive">max: passive</option>
              <option value="active_safe">max: active_safe</option>
              <option value="intrusive">max: intrusive</option>
              <option value="exploit_verify">max: exploit_verify</option>
            </select>
          </div>
          {routerRes && (
            <>
              <div className="flex flex-wrap gap-1">
                {Object.entries(routerRes.category_index).map(([cat, count]) => (
                  <button
                    key={cat}
                    type="button"
                    onClick={() => setRouterQ(cat)}
                    className="rounded px-1.5 py-0.5 font-mono text-[9.5px]"
                    style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-muted)" }}
                  >
                    {cat} ({count})
                  </button>
                ))}
              </div>
              <div className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>
                Showing top {routerRes.tools.length} of {routerRes.matched_total} matched (profile: {selectedProfile})
              </div>
              <div className="flex-1 space-y-1.5 overflow-y-auto">
                {routerRes.tools.map((t) => (
                  <div key={t.id} className="rounded-lg p-2" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}>
                    <div className="flex items-center justify-between text-[11.5px]">
                      <span className="font-semibold" style={{ color: "var(--text-primary)" }}>
                        {t.name}{" "}
                        <span className="font-mono text-[9.5px]" style={{ color: "var(--text-muted)" }}>
                          [{t.category} · {t.risk_tier}]
                        </span>
                      </span>
                      <span className="font-mono text-[10px]" style={{ color: "var(--accent)" }}>
                        score {t.score.toFixed(1)}
                      </span>
                    </div>
                    <p className="mt-0.5 text-[10.5px]" style={{ color: "var(--text-secondary)" }}>{t.description}</p>
                    {t.parser && (
                      <div className="mt-0.5 font-mono text-[9.5px]" style={{ color: "var(--text-muted)" }}>
                        parser: {t.parser} · {t.example_args}
                      </div>
                    )}
                  </div>
                ))}
              </div>
            </>
          )}
        </div>
      )}

      {tab === "evidence" && (
        <div className="flex flex-1 flex-col gap-3 overflow-y-auto p-3 text-[12px]">
          <div className="space-y-1.5 rounded-lg p-2.5" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}>
            <div className="text-[11.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
              Evidence Vault (SHA-256 Content-Addressed)
            </div>
            <input
              value={evLabel}
              onChange={(e) => setEvLabel(e.target.value)}
              placeholder="Evidence label (e.g. BOLA replay response)"
              className="w-full rounded px-2 py-1 text-[11px] outline-none"
              style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
            />
            <textarea
              rows={3}
              value={evContent}
              onChange={(e) => setEvContent(e.target.value)}
              placeholder="Paste raw PoC, HTTP trace, or log excerpt..."
              className="w-full rounded p-1.5 font-mono text-[10.5px] outline-none"
              style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
            />
            <button
              type="button"
              onClick={() => {
                if (!evLabel.trim() || !evContent.trim()) return;
                void storeEvidence({ label: evLabel, kind: "poc", content: evContent })
                  .then(() => {
                    setEvLabel("");
                    setEvContent("");
                    flash("Evidence hashed & saved (0600)");
                    return listEvidence().then((r) => setEvidence(r.evidence));
                  })
                  .catch((e) => setErr(String(e)));
              }}
              className="rounded px-2.5 py-1 text-[11px] font-semibold text-white"
              style={{ backgroundColor: "var(--accent)" }}
            >
              Store Evidence
            </button>
          </div>

          <div className="space-y-1.5">
            {evidence.map((ev) => {
              const vr = evVerify[ev.id];
              return (
                <div key={ev.id} className="rounded-lg p-2" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}>
                  <div className="flex items-center justify-between gap-2">
                    <span className="truncate font-semibold" style={{ color: "var(--text-primary)" }}>{ev.label}</span>
                    <div className="flex items-center gap-1">
                      <button
                        type="button"
                        onClick={() =>
                          void verifyEvidence(ev.id)
                            .then((res) => setEvVerify((p) => ({ ...p, [ev.id]: res })))
                            .catch((e) => setErr(String(e)))
                        }
                        className="rounded px-1.5 py-0.5 text-[10px]"
                        style={{ backgroundColor: "var(--accent-soft)", color: "var(--text-primary)" }}
                      >
                        Verify
                      </button>
                      <button
                        type="button"
                        onClick={() => void deleteEvidence(ev.id).then(() => listEvidence().then((r) => setEvidence(r.evidence)))}
                        style={{ color: "var(--text-muted)" }}
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </div>
                  <div className="mt-0.5 truncate font-mono text-[9.5px]" style={{ color: "var(--text-muted)" }}>
                    sha256: {ev.sha256} ({ev.size_bytes} B)
                  </div>
                  {vr && (
                    <div className="mt-1 font-mono text-[10px]" style={{ color: vr.intact ? "var(--status-ok)" : "var(--status-err)" }}>
                      {vr.intact ? "INTACT — SHA-256 verified" : "TAMPERED / MISSING"}
                    </div>
                  )}
                </div>
              );
            })}
          </div>

          <div className="border-t pt-2" style={{ borderColor: "var(--border-subtle)" }}>
            <div className="mb-1.5 text-[11.5px] font-semibold" style={{ color: "var(--text-primary)" }}>
              Built-in Security Skills ({skills.length})
            </div>
            <div className="space-y-1.5">
              {skills.map((sk) => (
                <div key={sk.name} className="rounded-lg p-2" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}>
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-mono text-[11px] font-semibold" style={{ color: "var(--accent)" }}>{sk.name}</span>
                    <button
                      type="button"
                      onClick={() => onSaveArtifact(`Skill: ${sk.name}`, "markdown", sk.content)}
                      className="rounded px-1.5 py-0.5 text-[10px]"
                      style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}
                    >
                      Open
                    </button>
                  </div>
                  <p className="mt-0.5 text-[10.5px]" style={{ color: "var(--text-secondary)" }}>{sk.description}</p>
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {tab === "reports" && (
        <div className="flex flex-1 flex-col gap-2 overflow-hidden p-3">
          <div className="flex flex-wrap items-center gap-1.5">
            <select
              value={selectedProfile}
              onChange={(e) => setSelectedProfile(e.target.value)}
              className="rounded px-2 py-1 text-[11.5px] outline-none"
              style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
            >
              {profiles.map((p) => (
                <option key={p.id} value={p.id}>{p.name}</option>
              ))}
            </select>
            <a
              href={sarifReportUrl()}
              className="inline-flex items-center gap-1 rounded px-2.5 py-1 text-[11px] font-semibold text-white"
              style={{ backgroundColor: "var(--accent)" }}
            >
              <Download className="h-3 w-3" /> SARIF v2.1.0
            </a>
            <button
              type="button"
              onClick={() => onSaveArtifact(`Security Report (${selectedProfile})`, "markdown", reportMd)}
              className="inline-flex items-center gap-1 rounded px-2.5 py-1 text-[11px]"
              style={{ backgroundColor: "var(--accent-soft)", color: "var(--text-primary)", border: "1px solid var(--border-subtle)" }}
            >
              <FileText className="h-3 w-3" /> Save Artifact
            </button>
          </div>
          <pre
            className="flex-1 overflow-auto whitespace-pre-wrap rounded-lg p-2.5 font-mono text-[10.5px]"
            style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}
          >
            {reportMd || "Loading report preview..."}
          </pre>
        </div>
      )}
    </section>
  );
}
