import React from "react";
import {
  KeyRound,
  CheckCircle2,
  XCircle,
  Loader2,
  Trash2,
  ShieldCheck,
  Lock,
  BarChart3,
  Download,
  Palette,
  Activity,
  Keyboard,
} from "lucide-react";
import {
  activateEngagement,
  createEngagement,
  DAEMON_URL,
  deleteProviderKey,
  listEngagements,
  setProviderKey,
  testProvider,
  updateProvider,
  type AppSettings,
  type EffortLevel,
  type EngagementInfo,
  type ProviderConfig,
  type ProviderId,
  type UsageSummary,
} from "../lib/api";

interface SettingsPanelProps {
  settings: AppSettings;
  providers: ProviderConfig[];
  usage: UsageSummary | null;
  onUpdateSettings: (next: AppSettings) => void;
  onProvidersChanged: () => void;
}

export function SettingsPanel({
  settings,
  providers,
  usage,
  onUpdateSettings,
  onProvidersChanged,
}: SettingsPanelProps) {
  const [editingId, setEditingId] = React.useState<ProviderId | null>(null);
  const [keyDraft, setKeyDraft] = React.useState("");
  const [urlDraft, setUrlDraft] = React.useState("");
  const [testingId, setTestingId] = React.useState<ProviderId | null>(null);
  const [testMsg, setTestMsg] = React.useState<Record<string, { ok: boolean; text: string }>>({});
  const [diag, setDiag] = React.useState<{
    checks: Record<string, boolean>;
    audit_entries: number;
    stage2_seam: { ready: boolean; go_fabric_default: string; proxy_default: string; note: string };
    shortcuts: { keys: string; action: string }[];
  } | null>(null);
  const [posture, setPosture] = React.useState<{
    loopback_only: boolean;
    csrf_required: boolean;
    active_engagement?: string;
    engagement_isolation?: boolean;
    catalog_integrity_valid: boolean;
    catalog_verified_files: number;
    catalog_total_files: number;
    audit_chain_valid: boolean;
    isolation_runtimes?: { online?: boolean; preferred?: string; bwrap?: boolean; podman?: boolean; docker?: boolean };
  } | null>(null);
  const [engagements, setEngagements] = React.useState<EngagementInfo[]>([]);
  const [newEngName, setNewEngName] = React.useState("");
  const [newEngDesc, setNewEngDesc] = React.useState("");
  const [engErr, setEngErr] = React.useState<string | null>(null);

  const refreshEngagements = React.useCallback(() => {
    void listEngagements()
      .then((d) => setEngagements(d.engagements))
      .catch(() => {});
  }, []);

  React.useEffect(() => {
    void fetch(`${DAEMON_URL}/api/diagnostics`, { cache: "no-store" })
      .then((r) => r.json())
      .then(setDiag)
      .catch(() => {});
    void fetch(`${DAEMON_URL}/api/s3/posture`, { cache: "no-store" })
      .then((r) => r.json())
      .then(setPosture)
      .catch(() => {});
    refreshEngagements();
  }, [refreshEngagements]);

  const startEdit = (p: ProviderConfig) => {
    setEditingId(p.id);
    setKeyDraft("");
    setUrlDraft(p.base_url);
  };

  const handleSave = async (p: ProviderConfig) => {
    if (urlDraft.trim() !== p.base_url) {
      await updateProvider(p.id, { base_url: urlDraft.trim() });
    }
    if (p.id !== "ollama" && keyDraft.trim()) {
      await setProviderKey(p.id, keyDraft.trim());
    }
    setEditingId(null);
    setKeyDraft("");
    onProvidersChanged();
  };

  const handleTest = async (id: ProviderId) => {
    setTestingId(id);
    try {
      const res = await testProvider(id);
      setTestMsg((prev) => ({
        ...prev,
        [id]: {
          ok: res.ok,
          text: res.ok
            ? `OK · ${res.latency_ms}ms · ${res.models.length} model(s)`
            : res.error ?? "Failed",
        },
      }));
      onProvidersChanged();
    } catch (e) {
      setTestMsg((prev) => ({
        ...prev,
        [id]: { ok: false, text: String(e) },
      }));
    } finally {
      setTestingId(null);
    }
  };

  return (
    <div className="flex-1 overflow-y-auto px-6 py-8">
      <div className="mx-auto max-w-3xl space-y-6">
        <div>
          <h1 className="text-xl font-bold tracking-tight">Settings</h1>
          <p className="mt-1 text-[13px]" style={{ color: "var(--text-secondary)" }}>
            BYOK Multi-LLM API keys (encrypted in Argon2id + AES-256-GCM vault),
            Pre-send DLP redaction, Local-Only privacy lock, usage & themes.
          </p>
        </div>

        {/* Models & API Keys (§6.5 wireframe) */}
        <section
          className="space-y-3 rounded-xl p-5"
          style={{
            backgroundColor: "var(--bg-surface)",
            border: "1px solid var(--border-subtle)",
          }}
        >
          <div className="flex items-center gap-2 text-[14px] font-semibold">
            <KeyRound className="h-4 w-4" style={{ color: "var(--accent)" }} />
            <span>Models & API Keys (BYOK)</span>
          </div>

          <div className="space-y-2">
            {providers.map((p) => {
              const isEditing = editingId === p.id;
              const status = testMsg[p.id];
              return (
                <div
                  key={p.id}
                  className="rounded-lg p-3"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    border: "1px solid var(--border-subtle)",
                  }}
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="min-w-0">
                      <div className="flex items-center gap-2 text-[13px] font-semibold">
                        <span>{p.display_name}</span>
                        <span
                          className="rounded px-1.5 py-0.5 font-mono text-[10.5px]"
                          style={{
                            backgroundColor: "var(--bg-surface)",
                            color: p.has_key ? "var(--status-ok)" : "var(--text-muted)",
                            border: "1px solid var(--border-subtle)",
                          }}
                        >
                          {p.has_key ? p.key_preview : "Not set"}
                        </span>
                      </div>
                      <div className="mt-0.5 truncate font-mono text-[11px]" style={{ color: "var(--text-muted)" }}>
                        {p.base_url}
                      </div>
                    </div>

                    <div className="flex items-center gap-1.5">
                      <button
                        type="button"
                        onClick={() => void handleTest(p.id)}
                        disabled={testingId === p.id}
                        className="inline-flex items-center gap-1 rounded-md px-2.5 py-1 text-[11.5px] font-medium"
                        style={{
                          backgroundColor: "var(--bg-surface)",
                          border: "1px solid var(--border-subtle)",
                          color: "var(--text-secondary)",
                        }}
                      >
                        {testingId === p.id ? <Loader2 className="h-3 w-3 animate-spin" /> : "Test Key"}
                      </button>
                      <button
                        type="button"
                        onClick={() => (isEditing ? setEditingId(null) : startEdit(p))}
                        className="rounded-md px-2.5 py-1 text-[11.5px] font-medium text-white"
                        style={{ backgroundColor: "var(--accent)" }}
                      >
                        {isEditing ? "Close" : p.has_key ? "Edit" : "+ Add Key"}
                      </button>
                      {p.id !== "ollama" && p.has_key && (
                        <button
                          type="button"
                          title="Delete key from vault"
                          onClick={() => {
                            void deleteProviderKey(p.id).then(onProvidersChanged);
                          }}
                          className="rounded-md p-1.5"
                          style={{
                            border: "1px solid var(--border-subtle)",
                            color: "var(--status-err)",
                          }}
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      )}
                    </div>
                  </div>

                  {status && (
                    <div
                      className="mt-2 flex items-center gap-1.5 text-[11.5px]"
                      style={{ color: status.ok ? "var(--status-ok)" : "var(--status-err)" }}
                    >
                      {status.ok ? <CheckCircle2 className="h-3.5 w-3.5" /> : <XCircle className="h-3.5 w-3.5" />}
                      <span className="truncate">{status.text}</span>
                    </div>
                  )}

                  {isEditing && (
                    <div className="mt-3 space-y-2 border-t pt-3" style={{ borderColor: "var(--border-subtle)" }}>
                      <div>
                        <label className="mb-1 block text-[11px]" style={{ color: "var(--text-secondary)" }}>
                          Base URL
                        </label>
                        <input
                          value={urlDraft}
                          onChange={(e) => setUrlDraft(e.target.value)}
                          className="w-full rounded-md px-2.5 py-1.5 font-mono text-[12px] outline-none"
                          style={{
                            backgroundColor: "var(--bg-surface)",
                            border: "1px solid var(--border-strong)",
                            color: "var(--text-primary)",
                          }}
                        />
                      </div>
                      {p.id !== "ollama" && (
                        <div>
                          <label className="mb-1 block text-[11px]" style={{ color: "var(--text-secondary)" }}>
                            API Key (stored encrypted in vault.enc — never plaintext)
                          </label>
                          <input
                            type="password"
                            value={keyDraft}
                            onChange={(e) => setKeyDraft(e.target.value)}
                            placeholder="sk-..."
                            className="w-full rounded-md px-2.5 py-1.5 font-mono text-[12px] outline-none"
                            style={{
                              backgroundColor: "var(--bg-surface)",
                              border: "1px solid var(--border-strong)",
                              color: "var(--text-primary)",
                            }}
                          />
                        </div>
                      )}
                      <div className="flex justify-end gap-2">
                        <button
                          type="button"
                          onClick={() => void handleSave(p)}
                          className="rounded-md px-3 py-1.5 text-[12px] font-semibold text-white"
                          style={{ backgroundColor: "var(--accent)" }}
                        >
                          Save to Vault
                        </button>
                      </div>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        </section>

        {/* Privacy & Safety */}
        <section
          className="space-y-3 rounded-xl p-5"
          style={{
            backgroundColor: "var(--bg-surface)",
            border: "1px solid var(--border-subtle)",
          }}
        >
          <div className="flex items-center gap-2 text-[14px] font-semibold">
            <ShieldCheck className="h-4 w-4" style={{ color: "var(--accent)" }} />
            <span>Privacy, DLP & Effort Defaults</span>
          </div>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <label
              className="flex cursor-pointer items-center justify-between rounded-lg p-3"
              style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}
            >
              <div>
                <div className="text-[12.5px] font-semibold">Pre-send Secret DLP</div>
                <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                  Mask API keys/JWTs before cloud calls
                </div>
              </div>
              <input
                type="checkbox"
                checked={settings.dlp_enabled}
                onChange={(e) => onUpdateSettings({ ...settings, dlp_enabled: e.target.checked })}
              />
            </label>

            <label
              className="flex cursor-pointer items-center justify-between rounded-lg p-3"
              style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}
            >
              <div>
                <div className="flex items-center gap-1.5 text-[12.5px] font-semibold">
                  <Lock className="h-3.5 w-3.5" style={{ color: "var(--accent)" }} />
                  <span>Local-Only Lock</span>
                </div>
                <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                  Block all cloud LLM endpoints
                </div>
              </div>
              <input
                type="checkbox"
                checked={settings.local_only}
                onChange={(e) => onUpdateSettings({ ...settings, local_only: e.target.checked })}
              />
            </label>
          </div>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div>
              <label className="mb-1 block text-[11.5px]" style={{ color: "var(--text-secondary)" }}>
                Default Effort
              </label>
              <select
                value={settings.default_effort}
                onChange={(e) =>
                  onUpdateSettings({ ...settings, default_effort: e.target.value as EffortLevel })
                }
                className="w-full rounded-lg px-3 py-2 text-[12.5px] outline-none"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  border: "1px solid var(--border-subtle)",
                  color: "var(--text-primary)",
                }}
              >
                <option value="off">Off</option>
                <option value="low">Low</option>
                <option value="medium">Medium</option>
                <option value="high">High</option>
                <option value="extra">Extra</option>
              </select>
            </div>
            <div>
              <label className="mb-1 block text-[11.5px]" style={{ color: "var(--text-secondary)" }}>
                Theme
              </label>
              <div className="flex gap-2">
                {(["dark", "light"] as const).map((mode) => (
                  <button
                    key={mode}
                    type="button"
                    onClick={() => onUpdateSettings({ ...settings, theme: mode })}
                    className="inline-flex flex-1 items-center justify-center gap-1.5 rounded-lg px-3 py-2 text-[12px] font-medium"
                    style={{
                      backgroundColor: settings.theme === mode ? "var(--accent-soft)" : "var(--bg-elevated)",
                      border: `1px solid ${settings.theme === mode ? "var(--accent)" : "var(--border-subtle)"}`,
                    }}
                  >
                    <Palette className="h-3.5 w-3.5" />
                    <span>{mode === "dark" ? "Crimson Dark" : "Obsidian Light"}</span>
                  </button>
                ))}
              </div>
            </div>
            <div>
              <label className="mb-1 block text-[11.5px]" style={{ color: "var(--text-secondary)" }}>
                Interface Layout
              </label>
              <div className="flex gap-2">
                {(
                  [
                    ["engineering", "Engineering"],
                    ["knowledge", "Knowledge Work"],
                  ] as const
                ).map(([val, label]) => (
                  <button
                    key={val}
                    type="button"
                    onClick={() => onUpdateSettings({ ...settings, interface_layout: val })}
                    className="flex-1 rounded-lg px-2.5 py-2 text-[12px] font-medium"
                    style={{
                      backgroundColor: settings.interface_layout === val ? "var(--accent-soft)" : "var(--bg-elevated)",
                      border: `1px solid ${settings.interface_layout === val ? "var(--accent)" : "var(--border-subtle)"}`,
                    }}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>
            <div>
              <label className="mb-1 block text-[11.5px]" style={{ color: "var(--text-secondary)" }}>
                Conversation Width
              </label>
              <div className="flex gap-2">
                {(["compact", "default", "wide"] as const).map((w) => (
                  <button
                    key={w}
                    type="button"
                    onClick={() => onUpdateSettings({ ...settings, conversation_width: w })}
                    className="flex-1 rounded-lg px-2 py-2 text-[12px] font-medium capitalize"
                    style={{
                      backgroundColor: settings.conversation_width === w ? "var(--accent-soft)" : "var(--bg-elevated)",
                      border: `1px solid ${settings.conversation_width === w ? "var(--accent)" : "var(--border-subtle)"}`,
                    }}
                  >
                    {w}
                  </button>
                ))}
              </div>
            </div>
          </div>
        </section>

        {/* S4-P1c Isolated Engagements */}
        <section
          className="space-y-3 rounded-xl p-5"
          style={{
            backgroundColor: "var(--bg-surface)",
            border: "1px solid var(--border-subtle)",
          }}
        >
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2 text-[14px] font-semibold">
              <Lock className="h-4 w-4" style={{ color: "var(--accent)" }} />
              <span>Isolated Engagements (Per-Client DB & Scope)</span>
            </div>
            <span
              className="rounded-full px-2 py-0.5 font-mono text-[10.5px]"
              style={{
                backgroundColor: "var(--bg-elevated)",
                border: "1px solid var(--border-subtle)",
                color: "var(--status-ok)",
              }}
            >
              physical isolation
            </span>
          </div>
          <p className="text-[12px]" style={{ color: "var(--text-secondary)" }}>
            Each engagement uses its own separate <code>crenel.db</code>, <code>conversations/</code>,{" "}
            <code>evidence/</code>, and <code>scope.json</code> so client data never mixes.
          </p>

          <div className="space-y-1.5">
            {engagements.map((eng) => (
              <div
                key={eng.id}
                className="flex flex-wrap items-center justify-between gap-2 rounded-lg p-2.5"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  border: `1px solid ${eng.active ? "var(--accent)" : "var(--border-subtle)"}`,
                }}
              >
                <div className="min-w-0">
                  <div className="flex items-center gap-2 text-[12.5px] font-semibold">
                    <span>{eng.name}</span>
                    <span className="font-mono text-[10.5px]" style={{ color: "var(--text-muted)" }}>
                      {eng.id}
                    </span>
                    {eng.active && (
                      <span
                        className="rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase"
                        style={{ backgroundColor: "var(--accent-soft)", color: "var(--accent)" }}
                      >
                        Active
                      </span>
                    )}
                  </div>
                  {eng.description && (
                    <div className="truncate text-[11px]" style={{ color: "var(--text-muted)" }}>
                      {eng.description}
                    </div>
                  )}
                </div>
                {!eng.active && (
                  <button
                    type="button"
                    onClick={() => {
                      setEngErr(null);
                      void activateEngagement(eng.id)
                        .then(() => {
                          refreshEngagements();
                          onProvidersChanged();
                        })
                        .catch((e) => setEngErr(String(e)));
                    }}
                    className="rounded-md px-2.5 py-1 text-[11.5px] font-semibold text-white"
                    style={{ backgroundColor: "var(--accent)" }}
                  >
                    Switch
                  </button>
                )}
              </div>
            ))}
          </div>

          <div className="flex flex-wrap gap-2 pt-1">
            <input
              value={newEngName}
              onChange={(e) => setNewEngName(e.target.value)}
              placeholder="New engagement name (e.g. Client Acme)"
              className="min-w-[180px] flex-1 rounded-lg px-2.5 py-1.5 text-[12px] outline-none"
              style={{
                backgroundColor: "var(--bg-elevated)",
                border: "1px solid var(--border-subtle)",
                color: "var(--text-primary)",
              }}
            />
            <input
              value={newEngDesc}
              onChange={(e) => setNewEngDesc(e.target.value)}
              placeholder="Description (optional)"
              className="min-w-[160px] flex-1 rounded-lg px-2.5 py-1.5 text-[12px] outline-none"
              style={{
                backgroundColor: "var(--bg-elevated)",
                border: "1px solid var(--border-subtle)",
                color: "var(--text-primary)",
              }}
            />
            <button
              type="button"
              onClick={() => {
                if (!newEngName.trim()) return;
                setEngErr(null);
                void createEngagement(newEngName.trim(), newEngDesc.trim())
                  .then(() => {
                    setNewEngName("");
                    setNewEngDesc("");
                    refreshEngagements();
                  })
                  .catch((e) => setEngErr(String(e)));
              }}
              className="rounded-lg px-3 py-1.5 text-[12px] font-semibold text-white"
              style={{ backgroundColor: "var(--accent)" }}
            >
              + Create
            </button>
          </div>
          {engErr && (
            <div className="text-[11.5px]" style={{ color: "var(--status-err)" }}>
              {engErr}
            </div>
          )}
        </section>

        {/* Usage & Budgets */}
        <section
          className="space-y-3 rounded-xl p-5"
          style={{
            backgroundColor: "var(--bg-surface)",
            border: "1px solid var(--border-subtle)",
          }}
        >
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-[14px] font-semibold">
              <BarChart3 className="h-4 w-4" style={{ color: "var(--accent)" }} />
              <span>Usage & Cost Metering</span>
            </div>
            <a
              href={`${DAEMON_URL}/api/usage/csv`}
              className="inline-flex items-center gap-1 rounded-md px-2.5 py-1 text-[11.5px] font-medium"
              style={{
                backgroundColor: "var(--bg-elevated)",
                border: "1px solid var(--border-subtle)",
                color: "var(--text-secondary)",
              }}
            >
              <Download className="h-3 w-3" />
              Export CSV
            </a>
          </div>

          <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
            {[
              ["Requests", usage?.total_requests ?? 0],
              ["Input Tokens", usage?.total_input_tokens ?? 0],
              ["Output Tokens", usage?.total_output_tokens ?? 0],
              ["Est. Spend", `$${(usage?.total_cost_usd ?? 0).toFixed(4)}`],
            ].map(([label, val]) => (
              <div
                key={String(label)}
                className="rounded-lg p-3"
                style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}
              >
                <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                  {label}
                </div>
                <div className="mt-1 font-mono text-base font-bold">{val}</div>
              </div>
            ))}
          </div>
        </section>

        {/* Diagnostics & Stage 2 Seam */}
        {diag && (
          <section
            className="space-y-3 rounded-xl p-5"
            style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}
          >
            <div className="flex items-center gap-2 text-[14px] font-semibold">
              <Activity className="h-4 w-4" style={{ color: "var(--accent)" }} />
              <span>System Diagnostics & Stage 2 Seam</span>
            </div>
            <div className="flex flex-wrap gap-2">
              {Object.entries(diag.checks).map(([k, ok]) => (
                <span
                  key={k}
                  className="inline-flex items-center gap-1 rounded-full px-2.5 py-1 font-mono text-[11px]"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    border: "1px solid var(--border-subtle)",
                    color: ok ? "var(--status-ok)" : "var(--text-muted)",
                  }}
                >
                  {ok ? "✓" : "○"} {k}
                </span>
              ))}
            </div>
            <p className="text-[11.5px]" style={{ color: "var(--text-secondary)" }}>
              Stage 2 Ready: {diag.stage2_seam.note}
            </p>
            {posture && (
              <div className="flex flex-wrap gap-2 pt-1">
                <span className="rounded-full px-2.5 py-0.5 font-mono text-[10.5px]" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: posture.loopback_only ? "var(--status-ok)" : "var(--status-err)" }}>
                  {posture.loopback_only ? "✓" : "!"} loopback_only
                </span>
                <span className="rounded-full px-2.5 py-0.5 font-mono text-[10.5px]" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: posture.catalog_integrity_valid ? "var(--status-ok)" : "var(--status-warn)" }}>
                  {posture.catalog_integrity_valid ? "✓" : "!"} catalog_sha256 ({posture.catalog_verified_files}/{posture.catalog_total_files})
                </span>
                <span className="rounded-full px-2.5 py-0.5 font-mono text-[10.5px]" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: posture.csrf_required ? "var(--status-ok)" : "var(--status-warn)" }}>
                  {posture.csrf_required ? "✓ csrf_strict (default-on)" : "○ csrf_disabled (CRENEL_REQUIRE_CSRF=0)"}
                </span>
                {posture.active_engagement && (
                  <span className="rounded-full px-2.5 py-0.5 font-mono text-[10.5px]" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: posture.engagement_isolation ? "var(--status-ok)" : "var(--text-muted)" }}>
                    {posture.engagement_isolation ? "✓" : "○"} engagement: {posture.active_engagement}
                  </span>
                )}
                {posture.isolation_runtimes?.preferred && (
                  <span className="rounded-full px-2.5 py-0.5 font-mono text-[10.5px]" style={{ backgroundColor: "var(--accent-soft)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}>
                    isolation: {posture.isolation_runtimes.preferred}
                  </span>
                )}
              </div>
            )}
            <div className="pt-2">
              <div className="mb-2 flex items-center gap-1.5 text-[12px] font-semibold">
                <Keyboard className="h-3.5 w-3.5" style={{ color: "var(--accent)" }} />
                Keyboard Shortcuts
              </div>
              <div className="grid grid-cols-1 gap-1.5 text-[11.5px] sm:grid-cols-2">
                {diag.shortcuts.map((s) => (
                  <div key={s.keys} className="flex items-center justify-between rounded px-2.5 py-1" style={{ backgroundColor: "var(--bg-elevated)" }}>
                    <span style={{ color: "var(--text-secondary)" }}>{s.action}</span>
                    <kbd className="font-mono text-[10.5px]" style={{ color: "var(--accent)" }}>{s.keys}</kbd>
                  </div>
                ))}
              </div>
            </div>
          </section>
        )}
      </div>
    </div>
  );
}
