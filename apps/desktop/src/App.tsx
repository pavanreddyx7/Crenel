import React from "react";
import {
  PanelLeft,
  PanelRight,
  Plus,
  Settings,
  Sun,
  Moon,
  FileDiff,
  FolderOpen,
  Terminal,
  Globe,
  Puzzle,
  FileText,
  MoreVertical,
  Send,
  Square,
  Brain,
  ChevronDown,
  ChevronRight,
  ShieldCheck,
  AlertTriangle,
  KeyRound,
  Lock,
} from "lucide-react";
import {
  getHealth,
  getModels,
  getProviders,
  getSettings,
  getUsage,
  putSettings,
  stopStream,
  streamChat,
  type AppSettings,
  type ChatTurn,
  type EffortLevel,
  type HealthStatus,
  type ModelCatalogItem,
  type ProviderConfig,
  type ProviderId,
  type UsageSummary,
} from "./lib/api";
import { SettingsPanel } from "./components/SettingsPanel";

const DEFAULT_SETTINGS: AppSettings = {
  theme: "dark",
  interface_layout: "engineering",
  conversation_width: "default",
  default_provider: "ollama",
  default_model: "llama3.2",
  default_effort: "medium",
  dlp_enabled: true,
  local_only: false,
  fallback_chain: ["anthropic", "openai", "gemini", "deepseek", "ollama"],
  daily_budget_warn_usd: 5,
  daily_budget_cap_usd: 20,
};

export function App() {
  const [settings, setSettings] = React.useState<AppSettings>(DEFAULT_SETTINGS);
  const [health, setHealth] = React.useState<HealthStatus | null>(null);
  const [providers, setProviders] = React.useState<ProviderConfig[]>([]);
  const [models, setModels] = React.useState<ModelCatalogItem[]>([]);
  const [usage, setUsage] = React.useState<UsageSummary | null>(null);

  const [sidebarOpen, setSidebarOpen] = React.useState(true);
  const [overviewOpen, setOverviewOpen] = React.useState(true);
  const [view, setView] = React.useState<"chat" | "settings">("chat");
  const [providerId, setProviderId] = React.useState<ProviderId>("ollama");
  const [model, setModel] = React.useState("llama3.2");
  const [effort, setEffort] = React.useState<EffortLevel>("medium");
  const [useFallback, setUseFallback] = React.useState(true);

  const [turns, setTurns] = React.useState<ChatTurn[]>([]);
  const [input, setInput] = React.useState("");
  const [streaming, setStreaming] = React.useState(false);
  const [openThoughts, setOpenThoughts] = React.useState<Record<string, boolean>>({});
  const abortRef = React.useRef<AbortController | null>(null);
  const modelSelectRef = React.useRef<HTMLSelectElement>(null);
  const bottomRef = React.useRef<HTMLDivElement>(null);

  const loadAll = React.useCallback(async () => {
    try {
      const [h, s, p, m, u] = await Promise.all([
        getHealth(),
        getSettings(),
        getProviders(),
        getModels(),
        getUsage(),
      ]);
      setHealth(h);
      setSettings(s);
      setProviders(p);
      setModels(m);
      setUsage(u);
      setProviderId(s.default_provider);
      setModel(s.default_model);
      setEffort(s.default_effort);
    } catch {
      setHealth(null);
    }
  }, []);

  React.useEffect(() => {
    void loadAll();
  }, [loadAll]);

  React.useEffect(() => {
    document.documentElement.setAttribute("data-theme", settings.theme === "light" ? "light" : "dark");
  }, [settings.theme]);

  React.useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [turns, streaming]);

  // Shortcuts: Ctrl+B, Ctrl+Alt+O, Ctrl+Shift+T, Ctrl+/, Ctrl+,
  React.useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "b") {
        e.preventDefault();
        setSidebarOpen((v) => !v);
      } else if ((e.ctrlKey || e.metaKey) && e.altKey && e.key.toLowerCase() === "o") {
        e.preventDefault();
        setOverviewOpen((v) => !v);
      } else if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key.toLowerCase() === "t") {
        e.preventDefault();
        const next: AppSettings = { ...settings, theme: settings.theme === "dark" ? "light" : "dark" };
        setSettings(next);
        void putSettings(next);
      } else if ((e.ctrlKey || e.metaKey) && e.key === ",") {
        e.preventDefault();
        setView("settings");
      } else if ((e.ctrlKey || e.metaKey) && e.key === "/") {
        e.preventDefault();
        setView("chat");
        modelSelectRef.current?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [settings]);

  const updateSettings = async (next: AppSettings) => {
    setSettings(next);
    try {
      await putSettings(next);
    } catch {
      // Daemon offline
    }
  };

  const handleSend = async () => {
    const text = input.trim();
    if (!text || streaming) return;
    setInput("");
    setView("chat");

    const userTurn: ChatTurn = { id: `u-${Date.now()}`, role: "user", content: text };
    const assistantId = `a-${Date.now()}`;
    const assistantTurn: ChatTurn = {
      id: assistantId,
      role: "assistant",
      content: "",
      thought: "",
      provider_id: providerId,
      model,
    };

    const history = [...turns, userTurn].map((t) => ({ role: t.role, content: t.content }));
    setTurns((prev) => [...prev, userTurn, assistantTurn]);
    setStreaming(true);

    const ac = new AbortController();
    abortRef.current = ac;

    try {
      await streamChat(
        {
          session_id: "default",
          provider_id: providerId,
          model,
          effort,
          messages: history,
          use_fallback: useFallback,
        },
        {
          onDlp: (info) =>
            setTurns((prev) =>
              prev.map((t) => (t.id === assistantId ? { ...t, dlp_redactions: info.redactions } : t))
            ),
          onFallback: (info) =>
            setTurns((prev) =>
              prev.map((t) =>
                t.id === assistantId
                  ? { ...t, fallback_from: t.provider_id, provider_id: info.provider_id, model: info.model }
                  : t
              )
            ),
          onThought: (delta) =>
            setTurns((prev) =>
              prev.map((t) => (t.id === assistantId ? { ...t, thought: (t.thought ?? "") + delta } : t))
            ),
          onText: (delta) =>
            setTurns((prev) =>
              prev.map((t) => (t.id === assistantId ? { ...t, content: t.content + delta } : t))
            ),
          onUsage: (u) =>
            setTurns((prev) =>
              prev.map((t) =>
                t.id === assistantId
                  ? { ...t, cost_usd: u.estimated_cost_usd, tokens: { in: u.input_tokens, out: u.output_tokens } }
                  : t
              )
            ),
          onError: (err) =>
            setTurns((prev) => prev.map((t) => (t.id === assistantId ? { ...t, error: err } : t))),
        },
        ac.signal
      );
    } catch (e) {
      if (!ac.signal.aborted) {
        setTurns((prev) =>
          prev.map((t) =>
            t.id === assistantId ? { ...t, error: { code: "network_error", message: String(e) } } : t
          )
        );
      }
    } finally {
      setStreaming(false);
      abortRef.current = null;
      void getUsage().then(setUsage).catch(() => {});
    }
  };

  const logoSrc =
    settings.theme === "light"
      ? "/logos/crenel-light-obsidian-teal.png"
      : "/logos/crenel-dark-crimson-red.png";

  const selectedKey = `${providerId}::${model}`;

  return (
    <div
      className="flex h-screen w-screen overflow-hidden"
      style={{ backgroundColor: "var(--bg-base)", color: "var(--text-primary)" }}
    >
      {/* Left Sidebar */}
      {sidebarOpen && (
        <aside
          className="flex h-full w-60 shrink-0 flex-col border-r"
          style={{ backgroundColor: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          <div
            className="flex h-11 items-center gap-2 border-b px-3"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <img src={logoSrc} alt="Crenel" className="h-6 w-6 rounded-md" />
            <span className="text-[14px] font-bold tracking-tight">Crenel</span>
            <span
              className="ml-auto rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase"
              style={{ backgroundColor: "var(--accent-soft)", color: "var(--accent)" }}
            >
              L1
            </span>
          </div>

          <div className="p-2.5">
            <button
              type="button"
              onClick={() => {
                setTurns([]);
                setView("chat");
              }}
              className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-[12.5px] font-semibold text-white"
              style={{ backgroundColor: "var(--accent)" }}
            >
              <Plus className="h-4 w-4" />
              <span>New Conversation</span>
            </button>
          </div>

          <div className="flex-1 space-y-1 overflow-y-auto px-2.5 text-[12.5px]">
            <div className="px-2 py-1 text-[10.5px] font-semibold uppercase tracking-wider" style={{ color: "var(--text-muted)" }}>
              Providers
            </div>
            {providers.map((p) => (
              <button
                key={p.id}
                type="button"
                onClick={() => setView("settings")}
                className="flex w-full items-center justify-between rounded-lg px-2 py-1.5 text-left transition-colors"
                style={{ color: "var(--text-secondary)" }}
              >
                <span className="truncate">{p.display_name}</span>
                <span
                  className="h-2 w-2 rounded-full"
                  style={{ backgroundColor: p.has_key ? "var(--status-ok)" : "var(--text-muted)" }}
                />
              </button>
            ))}
          </div>

          <div
            className="flex items-center justify-between border-t p-2.5"
            style={{ borderColor: "var(--border-subtle)" }}
          >
            <button
              type="button"
              onClick={() => setView("settings")}
              className="inline-flex items-center gap-2 rounded-lg px-2.5 py-1.5 text-[12.5px] font-medium"
              style={{
                backgroundColor: view === "settings" ? "var(--accent-soft)" : "transparent",
                color: view === "settings" ? "var(--accent)" : "var(--text-secondary)",
              }}
            >
              <Settings className="h-4 w-4" />
              <span>Settings</span>
            </button>
            <button
              type="button"
              title="Toggle Theme (Ctrl+Shift+T)"
              onClick={() =>
                void updateSettings({ ...settings, theme: settings.theme === "dark" ? "light" : "dark" })
              }
              className="rounded-lg p-1.5"
              style={{ color: "var(--text-secondary)" }}
            >
              {settings.theme === "dark" ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
            </button>
          </div>
        </aside>
      )}

      {/* Center */}
      <main className="flex min-w-0 flex-1 flex-col">
        <header
          className="flex h-11 shrink-0 items-center justify-between border-b px-3"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => setSidebarOpen((v) => !v)}
              className="rounded p-1.5"
              style={{ color: "var(--text-secondary)" }}
            >
              <PanelLeft className="h-4 w-4" />
            </button>
            <span className="text-[13px] font-medium" style={{ color: "var(--text-secondary)" }}>
              {view === "settings" ? "Settings · Models & API Keys" : `${providerId} / ${model}`}
            </span>
          </div>

          <div className="flex items-center gap-2">
            {settings.local_only && (
              <span
                className="inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-semibold"
                style={{ backgroundColor: "var(--accent-soft)", color: "var(--accent)" }}
              >
                <Lock className="h-3 w-3" /> Local-Only
              </span>
            )}
            <span
              className="rounded-full px-2.5 py-0.5 font-mono text-[11px]"
              style={{
                backgroundColor: "var(--bg-surface)",
                border: "1px solid var(--border-subtle)",
                color: health?.ok ? "var(--status-ok)" : "var(--status-err)",
              }}
            >
              {health?.ok ? `creneld v${health.version}` : "daemon offline"}
            </span>
            <span
              className="rounded-full px-2.5 py-0.5 font-mono text-[11px]"
              style={{
                backgroundColor: "var(--bg-surface)",
                border: "1px solid var(--border-subtle)",
                color: "var(--text-secondary)",
              }}
            >
              ${(usage?.total_cost_usd ?? 0).toFixed(4)}
            </span>
            <button
              type="button"
              onClick={() => setOverviewOpen((v) => !v)}
              className="rounded p-1.5"
              style={{ color: "var(--text-secondary)" }}
            >
              <PanelRight className="h-4 w-4" />
            </button>
          </div>
        </header>

        {view === "settings" ? (
          <SettingsPanel
            settings={settings}
            providers={providers}
            usage={usage}
            onUpdateSettings={(next) => void updateSettings(next)}
            onProvidersChanged={() => void loadAll()}
          />
        ) : (
          <>
            <div className="flex-1 overflow-y-auto px-6 py-8">
              {turns.length === 0 ? (
                <div className="flex h-full flex-col items-center justify-center text-center">
                  <img src={logoSrc} alt="Crenel" className="mb-4 h-16 w-16 rounded-2xl" style={{ border: "1px solid var(--border-subtle)" }} />
                  <h1 className="text-2xl font-bold tracking-tight">What should we build?</h1>
                  <p className="mt-1.5 text-[13.5px]" style={{ color: "var(--text-secondary)" }}>
                    Local-first multi-model agent workspace • BYOK (OpenAI/Codex, Claude, Gemini, DeepSeek, OpenRouter, Ollama)
                  </p>
                  <div className="mt-5 flex flex-wrap justify-center gap-2">
                    <button
                      type="button"
                      onClick={() => setView("settings")}
                      className="inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-[12.5px] font-medium"
                      style={{
                        backgroundColor: "var(--bg-surface)",
                        border: "1px solid var(--border-subtle)",
                        color: "var(--text-secondary)",
                      }}
                    >
                      <KeyRound className="h-3.5 w-3.5" style={{ color: "var(--accent)" }} />
                      Configure API Keys
                    </button>
                    <button
                      type="button"
                      onClick={() => setInput("Explain how zero-plaintext secret vaults work in 3 bullets.")}
                      className="rounded-full px-3.5 py-1.5 text-[12.5px] font-medium"
                      style={{
                        backgroundColor: "var(--bg-surface)",
                        border: "1px solid var(--border-subtle)",
                        color: "var(--text-secondary)",
                      }}
                    >
                      Try a prompt
                    </button>
                  </div>
                </div>
              ) : (
                <div className="mx-auto max-w-3xl space-y-5">
                  {turns.map((t) =>
                    t.role === "user" ? (
                      <div key={t.id} className="flex justify-end">
                        <div
                          className="max-w-[82%] whitespace-pre-wrap rounded-2xl px-4 py-2.5 text-[13.5px]"
                          style={{
                            backgroundColor: "var(--bg-elevated)",
                            border: "1px solid var(--border-subtle)",
                          }}
                        >
                          {t.content}
                        </div>
                      </div>
                    ) : (
                      <div key={t.id} className="space-y-2">
                        <div className="flex flex-wrap items-center gap-2 text-[11px]" style={{ color: "var(--text-muted)" }}>
                          <span className="font-semibold" style={{ color: "var(--text-secondary)" }}>
                            {t.provider_id} · {t.model}
                          </span>
                          {t.dlp_redactions ? (
                            <span className="inline-flex items-center gap-1 rounded px-1.5 py-0.5" style={{ backgroundColor: "var(--accent-soft)", color: "var(--accent)" }}>
                              <ShieldCheck className="h-3 w-3" /> DLP masked {t.dlp_redactions} secret(s)
                            </span>
                          ) : null}
                          {t.fallback_from && (
                            <span style={{ color: "var(--status-warn)" }}>
                              (fallback from {t.fallback_from})
                            </span>
                          )}
                          {t.tokens && (
                            <span className="ml-auto font-mono">
                              {t.tokens.in}→{t.tokens.out} tok · ${(t.cost_usd ?? 0).toFixed(5)}
                            </span>
                          )}
                        </div>

                        {t.thought && (
                          <div
                            className="overflow-hidden rounded-xl"
                            style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}
                          >
                            <button
                              type="button"
                              onClick={() => setOpenThoughts((prev) => ({ ...prev, [t.id]: !prev[t.id] }))}
                              className="flex w-full items-center gap-1.5 px-3 py-1.5 text-[11.5px] font-medium"
                              style={{ color: "var(--text-secondary)" }}
                            >
                              {openThoughts[t.id] ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronRight className="h-3.5 w-3.5" />}
                              <Brain className="h-3.5 w-3.5" style={{ color: "var(--accent)" }} />
                              <span>Thought</span>
                            </button>
                            {openThoughts[t.id] && (
                              <div className="whitespace-pre-wrap border-t px-3 py-2 text-[12px]" style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}>
                                {t.thought}
                              </div>
                            )}
                          </div>
                        )}

                        {t.content && (
                          <div className="whitespace-pre-wrap text-[13.5px] leading-relaxed">
                            {t.content}
                          </div>
                        )}

                        {t.error && (
                          <div
                            className="flex items-start justify-between gap-3 rounded-xl p-3 text-[12.5px]"
                            style={{
                              backgroundColor: "var(--bg-surface)",
                              border: "1px solid var(--status-err)",
                              color: "var(--status-err)",
                            }}
                          >
                            <div className="flex items-start gap-2">
                              <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" />
                              <span>{t.error.message}</span>
                            </div>
                            {(t.error.code === "auth_failed" || t.error.code === "missing_key") && (
                              <button
                                type="button"
                                onClick={() => setView("settings")}
                                className="shrink-0 rounded-md px-2.5 py-1 text-[11.5px] font-semibold text-white"
                                style={{ backgroundColor: "var(--accent)" }}
                              >
                                Update Key
                              </button>
                            )}
                          </div>
                        )}
                      </div>
                    )
                  )}
                  <div ref={bottomRef} />
                </div>
              )}
            </div>

            {/* Composer */}
            <div className="shrink-0 px-6 pb-5">
              <div
                className="mx-auto max-w-3xl rounded-2xl p-2.5"
                style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}
              >
                <textarea
                  rows={2}
                  value={input}
                  onChange={(e) => setInput(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && !e.shiftKey) {
                      e.preventDefault();
                      void handleSend();
                    }
                  }}
                  placeholder="Describe a task… (Enter to send, Shift+Enter newline, Ctrl+/ model picker)"
                  className="w-full resize-none bg-transparent px-2 py-1 text-[13.5px] outline-none"
                  style={{ color: "var(--text-primary)" }}
                />
                <div className="mt-1 flex flex-wrap items-center justify-between gap-2 px-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <select
                      ref={modelSelectRef}
                      value={selectedKey}
                      onChange={(e) => {
                        const [pid, m] = e.target.value.split("::");
                        setProviderId(pid as ProviderId);
                        setModel(m);
                      }}
                      className="rounded-lg px-2.5 py-1 text-[12px] outline-none"
                      style={{
                        backgroundColor: "var(--bg-elevated)",
                        border: "1px solid var(--border-subtle)",
                        color: "var(--text-primary)",
                      }}
                    >
                      {models.map((m) => (
                        <option key={`${m.provider_id}::${m.model}`} value={`${m.provider_id}::${m.model}`}>
                          {m.provider_name} — {m.model} {m.has_key || m.is_local ? "" : "(no key)"}
                        </option>
                      ))}
                    </select>

                    <select
                      value={effort}
                      onChange={(e) => setEffort(e.target.value as EffortLevel)}
                      className="rounded-lg px-2 py-1 text-[12px] outline-none"
                      style={{
                        backgroundColor: "var(--bg-elevated)",
                        border: "1px solid var(--border-subtle)",
                        color: "var(--text-secondary)",
                      }}
                    >
                      <option value="off">Effort: Off</option>
                      <option value="low">Effort: Low</option>
                      <option value="medium">Effort: Medium</option>
                      <option value="high">Effort: High</option>
                      <option value="extra">Effort: Extra</option>
                    </select>

                    <label className="inline-flex cursor-pointer items-center gap-1 text-[11.5px]" style={{ color: "var(--text-muted)" }}>
                      <input
                        type="checkbox"
                        checked={useFallback}
                        onChange={(e) => setUseFallback(e.target.checked)}
                      />
                      Fallback
                    </label>
                  </div>

                  <div className="flex items-center gap-1.5">
                    {streaming && (
                      <button
                        type="button"
                        onClick={() => {
                          void stopStream("default");
                          abortRef.current?.abort();
                        }}
                        className="inline-flex items-center gap-1 rounded-lg px-2.5 py-1 text-[12px] font-medium"
                        style={{ border: "1px solid var(--border-subtle)", color: "var(--status-err)" }}
                      >
                        <Square className="h-3 w-3 fill-current" /> Stop
                      </button>
                    )}
                    <button
                      type="button"
                      disabled={!input.trim() || streaming}
                      onClick={() => void handleSend()}
                      className="inline-flex items-center gap-1 rounded-lg px-3 py-1 text-[12px] font-semibold text-white disabled:opacity-40"
                      style={{ backgroundColor: "var(--accent)" }}
                    >
                      <Send className="h-3 w-3" /> Send
                    </button>
                  </div>
                </div>
              </div>
            </div>
          </>
        )}
      </main>

      {/* Right Overview Bar */}
      {overviewOpen && (
        <aside
          className="flex h-full w-60 shrink-0 flex-col border-l"
          style={{ backgroundColor: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex h-11 items-center justify-between border-b px-3.5" style={{ borderColor: "var(--border-subtle)" }}>
            <span className="text-[12px] font-semibold" style={{ color: "var(--text-secondary)" }}>
              Overview
            </span>
            <MoreVertical className="h-3.5 w-3.5" style={{ color: "var(--text-muted)" }} />
          </div>
          <div className="space-y-0.5 p-2 text-[13px]">
            {[
              [FileDiff, "Review"],
              [FolderOpen, "Files"],
              [Terminal, "Terminal"],
              [Globe, "Browser"],
              [Puzzle, "Plugins"],
            ].map(([Icon, label]) => {
              const Cmp = Icon as typeof FileDiff;
              return (
                <div
                  key={String(label)}
                  className="flex items-center gap-2.5 rounded-lg px-2.5 py-2"
                  style={{ color: "var(--text-secondary)" }}
                >
                  <Cmp className="h-4 w-4" style={{ color: "var(--text-muted)" }} />
                  <span className="flex-1">{String(label)}</span>
                </div>
              );
            })}
            <div className="my-2 border-t" style={{ borderColor: "var(--border-subtle)" }} />
            <div className="px-2.5 py-1 text-[11px] font-semibold" style={{ color: "var(--text-muted)" }}>
              Artifacts · 1
            </div>
            <div className="flex items-center gap-2 rounded-lg px-2.5 py-1.5 text-[12.5px]" style={{ color: "var(--text-secondary)" }}>
              <FileText className="h-3.5 w-3.5" style={{ color: "var(--accent)" }} />
              <span className="truncate">Crenel Core Plan</span>
            </div>
          </div>
        </aside>
      )}
    </div>
  );
}

export default App;
