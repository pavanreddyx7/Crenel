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
  ArrowLeftRight,
  Shield,
  GitBranch,
  Bot,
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
  Search,
  Pin,
  Star,
  Archive,
  Trash2,
  Pencil,
  GitFork,
  FolderPlus,
  FileJson,
  Minimize2,
  Paperclip,
  BookmarkPlus,
  Slash,
  AtSign,
  X,
} from "lucide-react";
import {
  compactConversation,
  createArtifact,
  createConversation,
  createProject,
  deleteArtifact,
  deleteConversation,
  forkConversation,
  getHealth,
  getModels,
  getProviders,
  getSettings,
  getUsage,
  listArtifacts,
  listConversations,
  listMessages,
  listProjects,
  patchArtifactStatus,
  patchConversation,
  putSettings,
  stopStream,
  streamChat,
  type AppSettings,
  type ArtifactRecord,
  type AttachmentMeta,
  type Conversation,
  type EffortLevel,
  type HealthStatus,
  type MessageRecord,
  type ModelCatalogItem,
  type Project,
  type ProviderConfig,
  type ProviderId,
  type UsageSummary,
} from "./lib/api";
import { SettingsPanel } from "./components/SettingsPanel";
import { MarkdownView } from "./components/MarkdownView";
import { ArtifactDrawer } from "./components/ArtifactDrawer";
import { TranscriptDrawer } from "./components/TranscriptDrawer";
import { TerminalPanel } from "./components/TerminalPanel";
import { BrowserPanel, FilesPanel, ReviewPanel } from "./components/OverviewPanels";
import { AutomationsPanel, PluginsDrawer, SubagentsPanel, TasksPanel } from "./components/L4Panels";
import { ProxyPanel } from "./components/ProxyPanel";
import { SecurityToolsPanel } from "./components/SecurityToolsPanel";
import { SecurityHubPanel } from "./components/SecurityHubPanel";
import { AgentModePanel } from "./components/AgentModePanel";
import { listSubagents, listTasks } from "./lib/l4Api";

const DEFAULT_SETTINGS: AppSettings = {
  theme: "dark",
  interface_layout: "engineering",
  conversation_width: "default",
  default_provider: "openrouter",
  default_model: "openrouter/free",
  default_effort: "medium",
  dlp_enabled: true,
  local_only: false,
  fallback_chain: ["openrouter", "anthropic", "openai", "gemini", "deepseek", "ollama"],
  daily_budget_warn_usd: 5,
  daily_budget_cap_usd: 20,
};

const SLASH_ITEMS = [
  { cmd: "/compact", desc: "Compact older messages into a summary checkpoint" },
  { cmd: "/plan", desc: "Ask the model to draft a step-by-step plan" },
  { cmd: "/new", desc: "Start a new conversation" },
  { cmd: "/settings", desc: "Open Models & API Keys settings" },
  { cmd: "/theme", desc: "Toggle Dark (Crimson) / Light (Obsidian Teal)" },
];

export function App() {
  const [settings, setSettings] = React.useState<AppSettings>(DEFAULT_SETTINGS);
  const [health, setHealth] = React.useState<HealthStatus | null>(null);
  const [providers, setProviders] = React.useState<ProviderConfig[]>([]);
  const [models, setModels] = React.useState<ModelCatalogItem[]>([]);
  const [usage, setUsage] = React.useState<UsageSummary | null>(null);

  const [projects, setProjects] = React.useState<Project[]>([]);
  const [selectedProjId, setSelectedProjId] = React.useState<string | null>(null);
  const [addingProj, setAddingProj] = React.useState(false);
  const [projName, setProjName] = React.useState("");
  const [projPath, setProjPath] = React.useState("");

  const [conversations, setConversations] = React.useState<Conversation[]>([]);
  const [activeConvId, setActiveConvId] = React.useState<string | null>(() =>
    localStorage.getItem("crenel:lastConvId")
  );
  const [messages, setMessages] = React.useState<MessageRecord[]>([]);
  const [artifacts, setArtifacts] = React.useState<ArtifactRecord[]>([]);
  const [activeArtId, setActiveArtId] = React.useState<string | null>(null);
  const [activePanel, setActivePanel] = React.useState<
    "review" | "files" | "terminal" | "browser" | "proxy" | "security" | "hub" | "agent" | "plugins" | "subagents" | "tasks" | "automations" | null
  >(null);
  const [subagentCount, setSubagentCount] = React.useState(0);
  const [taskCount, setTaskCount] = React.useState(0);
  const [workspaceRoot, setWorkspaceRoot] = React.useState("/home/x7/Desktop/project/Crenel-latest");
  const [transcriptOpen, setTranscriptOpen] = React.useState(false);

  const [searchQ, setSearchQ] = React.useState("");
  const [showArchived, setShowArchived] = React.useState(false);
  const [editingId, setEditingId] = React.useState<string | null>(null);
  const [editTitle, setEditTitle] = React.useState("");
  const [paletteOpen, setPaletteOpen] = React.useState(false);
  const [paletteQ, setPaletteQ] = React.useState("");

  const [sidebarOpen, setSidebarOpen] = React.useState(true);
  const [overviewOpen, setOverviewOpen] = React.useState(true);
  const [view, setView] = React.useState<"chat" | "settings">("chat");
  const [providerId, setProviderId] = React.useState<ProviderId>("openrouter");
  const [model, setModel] = React.useState("");
  const [effort, setEffort] = React.useState<EffortLevel>("medium");
  const [useFallback, setUseFallback] = React.useState(true);

  const connectedModels = React.useMemo(
    () =>
      models.filter(
        (m) => m.connected === true || (m.connected === undefined && m.has_key && !m.is_local)
      ),
    [models]
  );

  const [input, setInput] = React.useState("");
  const [attachments, setAttachments] = React.useState<AttachmentMeta[]>([]);
  const [slashOpen, setSlashOpen] = React.useState(false);
  const [mentionOpen, setMentionOpen] = React.useState(false);
  const [streaming, setStreaming] = React.useState(false);
  const [streamText, setStreamText] = React.useState("");
  const [streamThought, setStreamThought] = React.useState("");
  const [streamErr, setStreamErr] = React.useState<{ code: string; message: string } | null>(null);
  const [streamDlp, setStreamDlp] = React.useState<number>(0);
  const [openThoughts, setOpenThoughts] = React.useState<Record<string, boolean>>({});

  const abortRef = React.useRef<AbortController | null>(null);
  const modelSelectRef = React.useRef<HTMLSelectElement>(null);
  const fileRef = React.useRef<HTMLInputElement>(null);
  const bottomRef = React.useRef<HTMLDivElement>(null);

  const refreshConvs = React.useCallback(async () => {
    try {
      setConversations(
        await listConversations({
          includeArchived: showArchived,
          projectId: selectedProjId,
          q: searchQ,
        })
      );
    } catch {
      // Offline
    }
  }, [showArchived, selectedProjId, searchQ]);

  const loadAll = React.useCallback(async () => {
    try {
      const [h, s, p, m, u, projs] = await Promise.all([
        getHealth(),
        getSettings(),
        getProviders(),
        getModels(),
        getUsage(),
        listProjects(),
      ]);
      setHealth(h);
      setSettings(s);
      setProviders(p);
      setModels(m);
      setUsage(u);
      setProjects(projs);
      const connected = m.filter(
        (item) =>
          item.connected === true || (item.connected === undefined && item.has_key && !item.is_local)
      );
      const defaultMatch = connected.find(
        (item) => item.provider_id === s.default_provider && item.model === s.default_model
      );
      if (defaultMatch) {
        setProviderId(defaultMatch.provider_id);
        setModel(defaultMatch.model);
      } else if (connected.length > 0) {
        setProviderId(connected[0].provider_id);
        setModel(connected[0].model);
      } else {
        setModel("");
      }
      setEffort(s.default_effort);
    } catch {
      setHealth(null);
    }
  }, []);

  const refreshL4Counts = React.useCallback(async () => {
    try {
      const [subs, tks] = await Promise.all([listSubagents(), listTasks()]);
      setSubagentCount(subs.length);
      setTaskCount(tks.filter((t) => t.status === "running").length);
    } catch {
      // Offline
    }
  }, []);

  React.useEffect(() => {
    void loadAll();
    void refreshL4Counts();
  }, [loadAll, refreshL4Counts]);

  // Keep selected provider/model locked to an actually connected model
  React.useEffect(() => {
    if (connectedModels.length === 0) {
      if (model !== "") setModel("");
      return;
    }
    const stillValid = connectedModels.some(
      (item) => item.provider_id === providerId && item.model === model
    );
    if (!stillValid) {
      const def = connectedModels.find(
        (item) =>
          item.provider_id === settings.default_provider && item.model === settings.default_model
      );
      const next = def ?? connectedModels[0];
      setProviderId(next.provider_id);
      setModel(next.model);
    }
  }, [connectedModels, providerId, model, settings.default_provider, settings.default_model]);

  React.useEffect(() => {
    void refreshConvs();
  }, [refreshConvs]);

  React.useEffect(() => {
    document.documentElement.setAttribute(
      "data-theme",
      settings.theme === "light" ? "light" : "dark"
    );
  }, [settings.theme]);

  // Persist & auto-resume active conversation
  React.useEffect(() => {
    if (activeConvId) localStorage.setItem("crenel:lastConvId", activeConvId);
    else localStorage.removeItem("crenel:lastConvId");
    setActiveArtId(null);
    setTranscriptOpen(false);
    setStreamErr(null);
    if (!activeConvId) {
      setMessages([]);
      setArtifacts([]);
      return;
    }
    void listMessages(activeConvId).then(setMessages).catch(() => setMessages([]));
    void listArtifacts(activeConvId).then(setArtifacts).catch(() => setArtifacts([]));
  }, [activeConvId]);

  React.useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages.length, streamText, streamThought]);

  // Shortcuts: Ctrl+B, Ctrl+Alt+O, Ctrl+Shift+T, Ctrl+K, Ctrl+/, Ctrl+,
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
      } else if ((e.ctrlKey || e.metaKey) && (e.key.toLowerCase() === "k" || (e.shiftKey && e.key.toLowerCase() === "p"))) {
        e.preventDefault();
        setPaletteQ("");
        setPaletteOpen((v) => !v);
      } else if ((e.ctrlKey || e.metaKey) && e.key === ",") {
        e.preventDefault();
        setView("settings");
      } else if ((e.ctrlKey || e.metaKey) && e.key === "/") {
        e.preventDefault();
        setView("chat");
        modelSelectRef.current?.focus();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "j") {
        e.preventDefault();
        setOverviewOpen(true);
        setActiveArtId(null);
        setTranscriptOpen(false);
        setActivePanel((p) => (p === "terminal" ? null : "terminal"));
      } else if (e.key === "Escape") {
        setPaletteOpen(false);
        setSlashOpen(false);
        setMentionOpen(false);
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
      // Offline
    }
  };

  const handleCompact = async () => {
    if (!activeConvId) return;
    const res = await compactConversation(activeConvId);
    if (res.compacted) {
      setMessages(await listMessages(activeConvId));
    }
  };

  const handleSend = async (rawOverride?: string) => {
    const text = (rawOverride ?? input).trim();
    if (text === "/compact") {
      setInput("");
      await handleCompact();
      return;
    }
    if (text === "/new") {
      setInput("");
      setActiveConvId(null);
      setView("chat");
      return;
    }
    if (text === "/settings") {
      setInput("");
      setView("settings");
      return;
    }
    if (text === "/theme") {
      setInput("");
      await updateSettings({ ...settings, theme: settings.theme === "dark" ? "light" : "dark" });
      return;
    }
    if (!text || streaming) return;
    if (connectedModels.length === 0 || !model) {
      setStreamErr({
        code: "no_connected_model",
        message: "No connected models available. Add an API key in Settings → Models & API Keys.",
      });
      return;
    }

    let cid = activeConvId;
    if (!cid) {
      try {
        const created = await createConversation({
          title: "New Conversation",
          project_id: selectedProjId,
          provider_id: providerId,
          model_id: model,
          effort,
        });
        cid = created.id;
        setActiveConvId(cid);
        setConversations((prev) => [created, ...prev]);
      } catch (e) {
        setStreamErr({
          code: "create_conv_error",
          message: `Could not create conversation: ${String(e)}`,
        });
        return;
      }
    }

    const usedAttachments = [...attachments];
    setInput("");
    setAttachments([]);
    setSlashOpen(false);
    setMentionOpen(false);
    setView("chat");
    setStreamErr(null);
    setStreamDlp(0);
    setStreamText("");
    setStreamThought("");
    setStreaming(true);

    // Optimistic user bubble
    setMessages((prev) => [
      ...prev,
      {
        id: `tmp-${Date.now()}`,
        conv_id: cid!,
        seq: prev.length,
        role: "user",
        content: text,
        attachments: usedAttachments,
        compacted: false,
        input_tokens: 0,
        output_tokens: 0,
        cost_usd: 0,
        created_at: Date.now(),
      },
    ]);

    const ac = new AbortController();
    abortRef.current = ac;

    try {
      await streamChat(
        {
          conv_id: cid,
          session_id: cid,
          provider_id: providerId,
          model,
          effort,
          messages: [{ role: "user", content: text }],
          attachments: usedAttachments,
          use_fallback: useFallback,
        },
        {
          onDlp: (info) => setStreamDlp(info.redactions),
          onThought: (d) => setStreamThought((p) => p + d),
          onText: (d) => setStreamText((p) => p + d),
          onError: (err) => setStreamErr(err),
        },
        ac.signal
      );
    } catch (e) {
      if (!ac.signal.aborted) {
        setStreamErr({ code: "network_error", message: String(e) });
      }
    } finally {
      setStreaming(false);
      setStreamText("");
      setStreamThought("");
      abortRef.current = null;
      void listMessages(cid).then(setMessages).catch(() => {});
      void refreshConvs();
      void getUsage().then(setUsage).catch(() => {});
    }
  };

  const handleSaveAsArtifact = async (msg: MessageRecord) => {
    if (!activeConvId) return;
    const title = msg.content.split("\n")[0].replace(/^#+\s*/, "").slice(0, 42) || "Saved Artifact";
    const kind = msg.content.includes("```mermaid") ? "mermaid" : "markdown";
    const art = await createArtifact({
      conv_id: activeConvId,
      title,
      kind,
      content: msg.content,
      request_feedback: true,
    });
    setArtifacts((prev) => [art, ...prev]);
    setTranscriptOpen(false);
    setActiveArtId(art.id);
    setOverviewOpen(true);
  };

  const totalTokens = messages.reduce((s, m) => s + m.input_tokens + m.output_tokens, 0);
  const ctxPct = Math.min(100, Math.round((totalTokens / 128_000) * 100));
  const activeArtifact = artifacts.find((a) => a.id === activeArtId) ?? null;
  const logoSrc =
    settings.theme === "light"
      ? "/logos/crenel-light-obsidian-teal.png"
      : "/logos/crenel-dark-crimson-red.png";

  const filteredPalette = conversations.filter((c) =>
    c.title.toLowerCase().includes(paletteQ.toLowerCase())
  );

  return (
    <div
      className="flex h-screen w-screen overflow-hidden"
      style={{ backgroundColor: "var(--bg-base)", color: "var(--text-primary)" }}
    >
      {/* Left Sidebar */}
      {sidebarOpen && (
        <aside
          className="flex h-full w-64 shrink-0 flex-col border-r"
          style={{ backgroundColor: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex h-11 items-center gap-2 border-b px-3" style={{ borderColor: "var(--border-subtle)" }}>
            <img src={logoSrc} alt="Crenel" className="h-6 w-6 rounded-md" />
            <span className="text-[14px] font-bold tracking-tight">Crenel</span>
            <span
              className="ml-auto rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase"
              style={{ backgroundColor: "var(--accent-soft)", color: "var(--accent)" }}
            >
              L2
            </span>
          </div>

          <div className="space-y-1.5 p-2.5">
            <button
              type="button"
              onClick={() => {
                setActiveConvId(null);
                setView("chat");
              }}
              className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-[12.5px] font-semibold text-white"
              style={{ backgroundColor: "var(--accent)" }}
            >
              <Plus className="h-4 w-4" /> New Conversation
            </button>
            <button
              type="button"
              onClick={() => {
                setPaletteQ("");
                setPaletteOpen(true);
              }}
              className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-[12px]"
              style={{
                backgroundColor: "var(--bg-elevated)",
                border: "1px solid var(--border-subtle)",
                color: "var(--text-muted)",
              }}
            >
              <Search className="h-3.5 w-3.5" />
              <span className="flex-1 text-left">Search chats...</span>
              <kbd className="font-mono text-[10px]">Ctrl+K</kbd>
            </button>
          </div>

          {/* Projects */}
          <div className="px-2.5 pb-2">
            <div className="mb-1 flex items-center justify-between px-1">
              <span className="text-[10px] font-semibold uppercase tracking-wider" style={{ color: "var(--text-muted)" }}>
                Projects
              </span>
              <button type="button" onClick={() => setAddingProj((v) => !v)} style={{ color: "var(--text-muted)" }}>
                <FolderPlus className="h-3.5 w-3.5" />
              </button>
            </div>
            {addingProj && (
              <div className="mb-2 space-y-1 rounded-lg p-2" style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}>
                <input
                  value={projName}
                  onChange={(e) => setProjName(e.target.value)}
                  placeholder="Project name"
                  className="w-full rounded px-2 py-1 text-[11.5px] outline-none"
                  style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-primary)" }}
                />
                <input
                  value={projPath}
                  onChange={(e) => setProjPath(e.target.value)}
                  placeholder="/path/to/repo"
                  className="w-full rounded px-2 py-1 font-mono text-[10.5px] outline-none"
                  style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-primary)" }}
                />
                <div className="flex justify-end gap-1">
                  <button type="button" onClick={() => setAddingProj(false)} className="px-2 py-0.5 text-[11px]" style={{ color: "var(--text-muted)" }}>
                    Cancel
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      if (!projName.trim()) return;
                      void createProject(projName.trim(), projPath.trim() || ".").then((p) => {
                        setProjects((prev) => [p, ...prev]);
                        setProjName("");
                        setProjPath("");
                        setAddingProj(false);
                      });
                    }}
                    className="rounded px-2 py-0.5 text-[11px] font-semibold text-white"
                    style={{ backgroundColor: "var(--accent)" }}
                  >
                    Add
                  </button>
                </div>
              </div>
            )}
            <div className="flex flex-wrap gap-1">
              <button
                type="button"
                onClick={() => setSelectedProjId(null)}
                className="rounded px-2 py-0.5 text-[11px]"
                style={{
                  backgroundColor: selectedProjId === null ? "var(--accent-soft)" : "var(--bg-elevated)",
                  color: selectedProjId === null ? "var(--accent)" : "var(--text-secondary)",
                }}
              >
                All
              </button>
              {projects.map((p) => (
                <button
                  key={p.id}
                  type="button"
                  onClick={() => setSelectedProjId(p.id)}
                  className="max-w-[115px] truncate rounded px-2 py-0.5 text-[11px]"
                  style={{
                    backgroundColor: selectedProjId === p.id ? "var(--accent-soft)" : "var(--bg-elevated)",
                    color: selectedProjId === p.id ? "var(--accent)" : "var(--text-secondary)",
                  }}
                >
                  {p.name}
                </button>
              ))}
            </div>
          </div>

          {/* FTS5 Filter */}
          <div className="px-2.5 pb-1">
            <div className="flex items-center gap-1.5 rounded-lg px-2 py-1" style={{ backgroundColor: "var(--bg-elevated)" }}>
              <Search className="h-3 w-3" style={{ color: "var(--text-muted)" }} />
              <input
                value={searchQ}
                onChange={(e) => setSearchQ(e.target.value)}
                placeholder="FTS5 search..."
                className="flex-1 bg-transparent text-[11.5px] outline-none"
                style={{ color: "var(--text-primary)" }}
              />
              <button
                type="button"
                title="Toggle archived"
                onClick={() => setShowArchived((v) => !v)}
                style={{ color: showArchived ? "var(--accent)" : "var(--text-muted)" }}
              >
                <Archive className="h-3 w-3" />
              </button>
            </div>
          </div>

          {/* Conversations CRUD */}
          <div className="flex-1 space-y-0.5 overflow-y-auto px-2 py-1">
            {conversations.length === 0 ? (
              <div className="py-6 text-center text-[12px]" style={{ color: "var(--text-muted)" }}>
                No conversations yet
              </div>
            ) : (
              conversations.map((c) => (
                <div
                  key={c.id}
                  className="group flex items-center gap-1.5 rounded-lg px-2 py-1.5 text-[12.5px]"
                  style={{
                    backgroundColor: c.id === activeConvId && view === "chat" ? "var(--accent-soft)" : "transparent",
                    color: c.id === activeConvId ? "var(--text-primary)" : "var(--text-secondary)",
                  }}
                >
                  <span
                    className="h-1.5 w-1.5 shrink-0 rounded-full"
                    style={{
                      backgroundColor:
                        c.run_state === "running"
                          ? "var(--accent)"
                          : c.pinned
                            ? "var(--status-ok)"
                            : "var(--text-muted)",
                    }}
                  />
                  {editingId === c.id ? (
                    <input
                      autoFocus
                      value={editTitle}
                      onChange={(e) => setEditTitle(e.target.value)}
                      onBlur={() => {
                        if (editTitle.trim()) {
                          void patchConversation(c.id, { title: editTitle.trim() }).then(refreshConvs);
                        }
                        setEditingId(null);
                      }}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") (e.target as HTMLInputElement).blur();
                      }}
                      className="min-w-0 flex-1 bg-transparent text-[12px] outline-none"
                    />
                  ) : (
                    <button
                      type="button"
                      onClick={() => {
                        setActiveConvId(c.id);
                        setView("chat");
                      }}
                      className="min-w-0 flex-1 truncate text-left"
                    >
                      {c.title}
                    </button>
                  )}
                  <div className="hidden shrink-0 items-center gap-0.5 group-hover:flex">
                    <button type="button" title="Pin" onClick={() => void patchConversation(c.id, { pinned: !c.pinned }).then(refreshConvs)}>
                      <Pin className="h-3 w-3" style={{ color: c.pinned ? "var(--accent)" : "var(--text-muted)" }} />
                    </button>
                    <button type="button" title="Star" onClick={() => void patchConversation(c.id, { starred: !c.starred }).then(refreshConvs)}>
                      <Star className="h-3 w-3" style={{ color: c.starred ? "var(--status-warn)" : "var(--text-muted)" }} />
                    </button>
                    <button type="button" title="Rename" onClick={() => { setEditingId(c.id); setEditTitle(c.title); }}>
                      <Pencil className="h-3 w-3" style={{ color: "var(--text-muted)" }} />
                    </button>
                    <button
                      type="button"
                      title="Fork"
                      onClick={() =>
                        void forkConversation(c.id).then((f) => {
                          setConversations((prev) => [f, ...prev]);
                          setActiveConvId(f.id);
                        })
                      }
                    >
                      <GitFork className="h-3 w-3" style={{ color: "var(--text-muted)" }} />
                    </button>
                    <button type="button" title="Archive" onClick={() => void patchConversation(c.id, { archived: !c.archived }).then(refreshConvs)}>
                      <Archive className="h-3 w-3" style={{ color: "var(--text-muted)" }} />
                    </button>
                    <button
                      type="button"
                      title="Delete"
                      onClick={() =>
                        void deleteConversation(c.id).then(() => {
                          if (activeConvId === c.id) setActiveConvId(null);
                          void refreshConvs();
                        })
                      }
                    >
                      <Trash2 className="h-3 w-3" style={{ color: "var(--status-err)" }} />
                    </button>
                  </div>
                </div>
              ))
            )}
          </div>

          <div className="flex items-center justify-between border-t p-2.5" style={{ borderColor: "var(--border-subtle)" }}>
            <button
              type="button"
              onClick={() => setView("settings")}
              className="inline-flex items-center gap-2 rounded-lg px-2.5 py-1.5 text-[12.5px] font-medium"
              style={{
                backgroundColor: view === "settings" ? "var(--accent-soft)" : "transparent",
                color: view === "settings" ? "var(--accent)" : "var(--text-secondary)",
              }}
            >
              <Settings className="h-4 w-4" /> Settings
            </button>
            <button
              type="button"
              title="Toggle Theme (Ctrl+Shift+T)"
              onClick={() => void updateSettings({ ...settings, theme: settings.theme === "dark" ? "light" : "dark" })}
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
          <div className="flex min-w-0 items-center gap-2">
            <button type="button" onClick={() => setSidebarOpen((v) => !v)} className="rounded p-1.5" style={{ color: "var(--text-secondary)" }}>
              <PanelLeft className="h-4 w-4" />
            </button>
            <span className="truncate text-[13px] font-medium" style={{ color: "var(--text-secondary)" }}>
              {view === "settings"
                ? "Settings · Models & API Keys"
                : conversations.find((c) => c.id === activeConvId)?.title ?? "New Conversation"}
            </span>
          </div>

          <div className="flex items-center gap-2">
            {activeConvId && view === "chat" && (
              <button
                type="button"
                onClick={() => {
                  setActiveArtId(null);
                  setTranscriptOpen((v) => !v);
                }}
                className="inline-flex items-center gap-1 rounded-md px-2 py-1 text-[11px] font-medium"
                style={{
                  backgroundColor: transcriptOpen ? "var(--accent-soft)" : "var(--bg-surface)",
                  color: transcriptOpen ? "var(--accent)" : "var(--text-secondary)",
                  border: "1px solid var(--border-subtle)",
                }}
              >
                <FileJson className="h-3.5 w-3.5" /> Transcript
              </button>
            )}
            {settings.local_only && (
              <span className="inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-semibold" style={{ backgroundColor: "var(--accent-soft)", color: "var(--accent)" }}>
                <Lock className="h-3 w-3" /> Local
              </span>
            )}
            <span
              className="hidden rounded-full px-2.5 py-0.5 font-mono text-[11px] sm:inline-block"
              style={{
                backgroundColor: "var(--bg-surface)",
                border: "1px solid var(--border-subtle)",
                color: health?.ok ? "var(--status-ok)" : "var(--status-err)",
              }}
            >
              {health?.ok ? `v${health.version}` : "offline"}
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
            <button type="button" onClick={() => setOverviewOpen((v) => !v)} className="rounded p-1.5" style={{ color: "var(--text-secondary)" }}>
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
            <div className="flex-1 overflow-y-auto px-6 py-6">
              {messages.length === 0 && !streaming ? (
                <div className="flex h-full flex-col items-center justify-center text-center">
                  <img src={logoSrc} alt="Crenel" className="mb-4 h-16 w-16 rounded-2xl" style={{ border: "1px solid var(--border-subtle)" }} />
                  <h1 className="text-2xl font-bold tracking-tight">What should we build?</h1>
                  <p className="mt-1.5 max-w-md text-[13.5px]" style={{ color: "var(--text-secondary)" }}>
                    SQLite WAL + FTS5 search, dual JSONL transcripts, smart <code>/compact</code>,
                    Mermaid & sandboxed HTML Artifacts, and BYOK multi-LLM routing.
                  </p>
                  <div className="mt-5 flex flex-wrap justify-center gap-2">
                    <button
                      type="button"
                      onClick={() => setView("settings")}
                      className="inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-[12.5px] font-medium"
                      style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}
                    >
                      <KeyRound className="h-3.5 w-3.5" style={{ color: "var(--accent)" }} />
                      Configure API Keys
                    </button>
                  </div>
                </div>
              ) : (
                <div
                  className={`mx-auto space-y-5 ${
                    settings.conversation_width === "compact"
                      ? "max-w-xl"
                      : settings.conversation_width === "wide"
                        ? "max-w-5xl"
                        : "max-w-3xl"
                  }`}
                >
                  {messages.map((m) =>
                    m.role === "system" ? (
                      <div
                        key={m.id}
                        className="flex items-start gap-2 rounded-xl px-3.5 py-2 text-[12px]"
                        style={{ backgroundColor: "var(--bg-surface)", border: "1px dashed var(--border-strong)", color: "var(--text-secondary)" }}
                      >
                        <Minimize2 className="mt-0.5 h-3.5 w-3.5 shrink-0" style={{ color: "var(--accent)" }} />
                        <MarkdownView content={m.content} />
                      </div>
                    ) : m.role === "user" ? (
                      <div key={m.id} className="flex justify-end">
                        <div
                          className="max-w-[82%] space-y-1.5 rounded-2xl px-4 py-2.5 text-[13.5px]"
                          style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)" }}
                        >
                          {m.attachments.length > 0 && (
                            <div className="flex flex-wrap gap-1">
                              {m.attachments.map((a) => (
                                <span key={a.id} className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10.5px]" style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-muted)" }}>
                                  <Paperclip className="h-3 w-3" /> {a.name}
                                </span>
                              ))}
                            </div>
                          )}
                          <div className="whitespace-pre-wrap">{m.content}</div>
                        </div>
                      </div>
                    ) : (
                      <div key={m.id} className="group space-y-2">
                        {m.thought && (
                          <div className="overflow-hidden rounded-xl" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
                            <button
                              type="button"
                              onClick={() => setOpenThoughts((p) => ({ ...p, [m.id]: !p[m.id] }))}
                              className="flex w-full items-center gap-1.5 px-3 py-1.5 text-[11.5px] font-medium"
                              style={{ color: "var(--text-secondary)" }}
                            >
                              {openThoughts[m.id] ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronRight className="h-3.5 w-3.5" />}
                              <Brain className="h-3.5 w-3.5" style={{ color: "var(--accent)" }} />
                              Thought
                            </button>
                            {openThoughts[m.id] && (
                              <div className="whitespace-pre-wrap border-t px-3 py-2 text-[12px]" style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}>
                                {m.thought}
                              </div>
                            )}
                          </div>
                        )}
                        <MarkdownView content={m.content} />
                        <div className="flex items-center gap-2 text-[11px]" style={{ color: "var(--text-muted)" }}>
                          <button
                            type="button"
                            onClick={() => void handleSaveAsArtifact(m)}
                            className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 opacity-0 transition-opacity group-hover:opacity-100"
                            style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}
                          >
                            <BookmarkPlus className="h-3 w-3" /> Save as Artifact
                          </button>
                          <span className="ml-auto font-mono">
                            {m.output_tokens > 0 ? `${m.input_tokens}→${m.output_tokens} tok · $${m.cost_usd.toFixed(5)}` : ""}
                          </span>
                        </div>
                      </div>
                    )
                  )}

                  {streaming && (
                    <div className="space-y-2">
                      {streamDlp > 0 && (
                        <span className="inline-flex items-center gap-1 rounded px-2 py-0.5 text-[11px]" style={{ backgroundColor: "var(--accent-soft)", color: "var(--accent)" }}>
                          <ShieldCheck className="h-3 w-3" /> DLP masked {streamDlp} secret(s)
                        </span>
                      )}
                      {streamThought && (
                        <div className="rounded-xl p-3 text-[12px]" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}>
                          {streamThought}
                        </div>
                      )}
                      <MarkdownView content={streamText || "…"} />
                    </div>
                  )}

                  {streamErr && (
                    <div
                      className="flex items-start justify-between gap-3 rounded-xl p-3 text-[12.5px]"
                      style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--status-err)", color: "var(--status-err)" }}
                    >
                      <div className="flex items-start gap-2">
                        <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" />
                        <span>{streamErr.message}</span>
                      </div>
                      <button
                        type="button"
                        onClick={() => setView("settings")}
                        className="shrink-0 rounded-md px-2.5 py-1 text-[11.5px] font-semibold text-white"
                        style={{ backgroundColor: "var(--accent)" }}
                      >
                        Settings
                      </button>
                    </div>
                  )}

                  <div ref={bottomRef} />
                </div>
              )}
            </div>

            {/* Smart Composer */}
            <div className="relative shrink-0 px-6 pb-5">
              <div className="relative mx-auto max-w-3xl">
                {slashOpen && (
                  <div
                    className="absolute bottom-full left-0 z-30 mb-2 w-80 overflow-hidden rounded-xl shadow-xl"
                    style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-strong)" }}
                  >
                    {SLASH_ITEMS.map((it) => (
                      <button
                        key={it.cmd}
                        type="button"
                        onClick={() => {
                          setSlashOpen(false);
                          if (["/compact", "/new", "/settings", "/theme"].includes(it.cmd)) {
                            void handleSend(it.cmd);
                          } else {
                            setInput(`${it.cmd} `);
                          }
                        }}
                        className="flex w-full items-center gap-2 px-3 py-2 text-left text-[12px]"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        <span className="font-mono font-semibold" style={{ color: "var(--accent)" }}>
                          {it.cmd}
                        </span>
                        <span className="truncate">{it.desc}</span>
                      </button>
                    ))}
                  </div>
                )}

                {mentionOpen && (
                  <div
                    className="absolute bottom-full left-0 z-30 mb-2 w-72 overflow-hidden rounded-xl shadow-xl"
                    style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-strong)" }}
                  >
                    {[...artifacts.map((a) => `@artifact:${a.title}`), ...conversations.slice(0, 5).map((c) => `@chat:${c.title}`)].map((label) => (
                      <button
                        key={label}
                        type="button"
                        onClick={() => {
                          setInput((p) => `${p}${label} `);
                          setMentionOpen(false);
                        }}
                        className="block w-full truncate px-3 py-2 text-left text-[12px]"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        {label}
                      </button>
                    ))}
                  </div>
                )}

                <div
                  className="rounded-2xl p-2.5"
                  style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}
                >
                  {attachments.length > 0 && (
                    <div className="mb-1.5 flex flex-wrap gap-1 px-1">
                      {attachments.map((a) => (
                        <span key={a.id} className="inline-flex items-center gap-1 rounded px-2 py-0.5 text-[11px]" style={{ backgroundColor: "var(--bg-elevated)", color: "var(--text-secondary)" }}>
                          <Paperclip className="h-3 w-3" /> {a.name}
                          <button type="button" onClick={() => setAttachments((p) => p.filter((x) => x.id !== a.id))}>
                            <X className="h-2.5 w-2.5" />
                          </button>
                        </span>
                      ))}
                    </div>
                  )}

                  <textarea
                    rows={2}
                    value={input}
                    onChange={(e) => {
                      setInput(e.target.value);
                      setSlashOpen(e.target.value.startsWith("/") && !e.target.value.includes(" "));
                    }}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" && !e.shiftKey) {
                        e.preventDefault();
                        void handleSend();
                      }
                    }}
                    placeholder="Ask anything… (/ commands, @ mention, Enter send, Ctrl+K search)"
                    className="w-full resize-none bg-transparent px-2 py-1 text-[13.5px] outline-none"
                    style={{ color: "var(--text-primary)" }}
                  />

                  <div className="mt-1 flex flex-wrap items-center justify-between gap-2 px-1">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <input
                        ref={fileRef}
                        type="file"
                        multiple
                        className="hidden"
                        onChange={(e) => {
                          if (e.target.files) {
                            const next = Array.from(e.target.files).map((f) => ({
                              id: `${Date.now()}-${f.name}`,
                              name: f.name,
                              mime_type: f.type || "application/octet-stream",
                              size_bytes: f.size,
                            }));
                            setAttachments((p) => [...p, ...next]);
                          }
                          e.target.value = "";
                        }}
                      />
                      <button type="button" title="Attach file" onClick={() => fileRef.current?.click()} className="rounded-md p-1.5" style={{ border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}>
                        <Paperclip className="h-3.5 w-3.5" />
                      </button>
                      <button type="button" title="Slash commands" onClick={() => { setMentionOpen(false); setSlashOpen((v) => !v); }} className="rounded-md p-1.5" style={{ border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}>
                        <Slash className="h-3 w-3" />
                      </button>
                      <button type="button" title="Mention context" onClick={() => { setSlashOpen(false); setMentionOpen((v) => !v); }} className="rounded-md p-1.5" style={{ border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}>
                        <AtSign className="h-3 w-3" />
                      </button>

                      <select
                        ref={modelSelectRef}
                        disabled={connectedModels.length === 0}
                        value={connectedModels.length > 0 ? `${providerId}::${model}` : ""}
                        onChange={(e) => {
                          const [pid, m] = e.target.value.split("::");
                          if (pid && m) {
                            setProviderId(pid as ProviderId);
                            setModel(m);
                          }
                        }}
                        className="max-w-[260px] truncate rounded-lg px-2 py-1 text-[12px] outline-none disabled:opacity-60"
                        style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
                      >
                        {connectedModels.length === 0 ? (
                          <option value="">No connected models — open Settings</option>
                        ) : (
                          connectedModels.map((m) => (
                            <option key={`${m.provider_id}::${m.model}`} value={`${m.provider_id}::${m.model}`}>
                              {m.provider_name} — {m.model}
                            </option>
                          ))
                        )}
                      </select>

                      {connectedModels.length === 0 && (
                        <button
                          type="button"
                          onClick={() => setView("settings")}
                          className="rounded-md px-2 py-1 text-[11px] font-medium"
                          style={{ backgroundColor: "var(--accent-soft)", color: "var(--accent)" }}
                        >
                          Add API Key
                        </button>
                      )}

                      <select
                        value={effort}
                        onChange={(e) => setEffort(e.target.value as EffortLevel)}
                        className="rounded-lg px-2 py-1 text-[12px] outline-none"
                        style={{ backgroundColor: "var(--bg-elevated)", border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}
                      >
                        <option value="off">Off</option>
                        <option value="low">Low</option>
                        <option value="medium">Medium</option>
                        <option value="high">High</option>
                        <option value="extra">Extra</option>
                      </select>

                      <label className="inline-flex cursor-pointer items-center gap-1 text-[11px]" style={{ color: "var(--text-muted)" }}>
                        <input type="checkbox" checked={useFallback} onChange={(e) => setUseFallback(e.target.checked)} />
                        Fallback
                      </label>
                    </div>

                    <div className="flex items-center gap-1.5">
                      <button
                        type="button"
                        onClick={() => void handleCompact()}
                        title="Compact context (/compact)"
                        className="inline-flex items-center gap-1 rounded-md px-2 py-1 font-mono text-[10.5px]"
                        style={{ border: "1px solid var(--border-subtle)", color: "var(--text-muted)" }}
                      >
                        <Minimize2 className="h-3 w-3" /> {ctxPct}%
                      </button>
                      {streaming && (
                        <button
                          type="button"
                          onClick={() => {
                            void stopStream(activeConvId ?? "default");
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
                        disabled={!input.trim() || streaming || connectedModels.length === 0}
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
            </div>
          </>
        )}
      </main>

      {/* Transcript / Artifact Drawers */}
      {transcriptOpen && activeConvId && (
        <TranscriptDrawer convId={activeConvId} onClose={() => setTranscriptOpen(false)} />
      )}
      {overviewOpen && !transcriptOpen && activeArtifact && (
        <ArtifactDrawer
          artifact={activeArtifact}
          onClose={() => setActiveArtId(null)}
          onApprove={(id) => {
            setArtifacts((p) => p.map((a) => (a.id === id ? { ...a, status: "approved" } : a)));
            void patchArtifactStatus(id, "approved");
          }}
          onDelete={(id) => {
            setArtifacts((p) => p.filter((a) => a.id !== id));
            if (activeArtId === id) setActiveArtId(null);
            void deleteArtifact(id);
          }}
        />
      )}

      {/* Level 3 Overview Panel Drawers */}
      {overviewOpen && !transcriptOpen && !activeArtifact && activePanel === "files" && (
        <FilesPanel root={workspaceRoot} onChangeRoot={setWorkspaceRoot} onClose={() => setActivePanel(null)} />
      )}
      {overviewOpen && !transcriptOpen && !activeArtifact && activePanel === "review" && (
        <ReviewPanel root={workspaceRoot} onClose={() => setActivePanel(null)} />
      )}
      {overviewOpen && !transcriptOpen && !activeArtifact && activePanel === "terminal" && (
        <TerminalPanel
          cwd={workspaceRoot}
          bwrapAvailable={Boolean(health?.bwrap_available)}
          onClose={() => setActivePanel(null)}
          onApprovalCreated={() => setActivePanel("review")}
        />
      )}
      {overviewOpen && !transcriptOpen && !activeArtifact && activePanel === "browser" && (
        <BrowserPanel onClose={() => setActivePanel(null)} />
      )}
      {overviewOpen && !transcriptOpen && !activeArtifact && activePanel === "proxy" && (
        <ProxyPanel
          onClose={() => setActivePanel(null)}
          onOpenScope={() => setActivePanel("security")}
          onAskAgent={(prompt) => {
            setView("chat");
            setInput(prompt);
          }}
        />
      )}
      {overviewOpen && !transcriptOpen && !activeArtifact && activePanel === "security" && (
        <SecurityToolsPanel onClose={() => setActivePanel(null)} />
      )}
      {overviewOpen && !transcriptOpen && !activeArtifact && activePanel === "hub" && (
        <SecurityHubPanel
          workspaceRoot={workspaceRoot}
          onClose={() => setActivePanel(null)}
          onSubagentSpawned={() => void refreshL4Counts()}
          onSaveArtifact={(title, kind, content) => {
            if (!activeConvId) {
              void createConversation({ title }).then((c) => {
                setActiveConvId(c.id);
                void createArtifact({ conv_id: c.id, title, kind, content }).then((a) => {
                  setArtifacts((p) => [a, ...p]);
                  setActiveArtId(a.id);
                });
              });
              return;
            }
            void createArtifact({ conv_id: activeConvId, title, kind, content }).then((a) => {
              setArtifacts((p) => [a, ...p]);
              setActiveArtId(a.id);
            });
          }}
        />
      )}
      {overviewOpen && !transcriptOpen && !activeArtifact && activePanel === "agent" && (
        <AgentModePanel
          providerId={providerId}
          model={model}
          workspaceRoot={workspaceRoot}
          onClose={() => setActivePanel(null)}
          onOpenReview={() => setActivePanel("review")}
        />
      )}
      {overviewOpen && !transcriptOpen && !activeArtifact && activePanel === "plugins" && (
        <PluginsDrawer root={workspaceRoot} onClose={() => setActivePanel(null)} />
      )}
      {overviewOpen && !transcriptOpen && !activeArtifact && activePanel === "subagents" && (
        <SubagentsPanel onClose={() => setActivePanel(null)} onChanged={() => void refreshL4Counts()} />
      )}
      {overviewOpen && !transcriptOpen && !activeArtifact && activePanel === "tasks" && (
        <TasksPanel cwd={workspaceRoot} onClose={() => setActivePanel(null)} onChanged={() => void refreshL4Counts()} />
      )}
      {overviewOpen && !transcriptOpen && !activeArtifact && activePanel === "automations" && (
        <AutomationsPanel onClose={() => setActivePanel(null)} />
      )}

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
          <div className="flex-1 space-y-0.5 overflow-y-auto p-2 text-[13px]">
            {(
              [
                [FileDiff, "Review", "review"],
                [FolderOpen, "Files", "files"],
                [Terminal, "Terminal", "terminal"],
                [Globe, "Browser", "browser"],
                [ArrowLeftRight, "Proxy & Repeater", "proxy"],
                [Shield, "Scope & Tools", "security"],
                [GitBranch, "Findings & Graph", "hub"],
                [Bot, "Agent Loop", "agent"],
                [Puzzle, "Plugins", "plugins"],
              ] as const
            )
              .filter(([, , pid]) =>
                settings.interface_layout === "knowledge"
                  ? pid !== "review" && pid !== "terminal" && pid !== "proxy" && pid !== "security" && pid !== "hub"
                  : true
              )
              .map(([Icon, label, pid]) => {
              const isAct = activePanel === pid && !activeArtifact && !transcriptOpen;
              return (
                <button
                  key={label}
                  type="button"
                  onClick={() => {
                    setTranscriptOpen(false);
                    setActiveArtId(null);
                    setActivePanel((cur) => (cur === pid ? null : pid));
                  }}
                  className="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left transition-colors"
                  style={{
                    backgroundColor: isAct ? "var(--accent-soft)" : "transparent",
                    color: isAct ? "var(--text-primary)" : "var(--text-secondary)",
                  }}
                >
                  <Icon className="h-4 w-4" style={{ color: isAct ? "var(--accent)" : "var(--text-muted)" }} />
                  <span className="flex-1">{label}</span>
                  {pid === "plugins" && <ChevronRight className="h-3.5 w-3.5 opacity-60" />}
                </button>
              );
            })}
            <div className="my-2 border-t" style={{ borderColor: "var(--border-subtle)" }} />
            <button
              type="button"
              onClick={() => { setTranscriptOpen(false); setActiveArtId(null); setActivePanel((c) => (c === "subagents" ? null : "subagents")); }}
              className="flex w-full items-center justify-between rounded-lg px-2.5 py-1.5 text-[11.5px] font-semibold"
              style={{ color: activePanel === "subagents" ? "var(--accent)" : "var(--text-muted)" }}
            >
              <span>Subagents</span>
              <span>{subagentCount}</span>
            </button>
            <button
              type="button"
              onClick={() => { setTranscriptOpen(false); setActiveArtId(null); setActivePanel((c) => (c === "tasks" ? null : "tasks")); }}
              className="flex w-full items-center justify-between rounded-lg px-2.5 py-1.5 text-[11.5px] font-semibold"
              style={{ color: activePanel === "tasks" ? "var(--accent)" : "var(--text-muted)" }}
            >
              <span>Background Tasks</span>
              <span>{taskCount}</span>
            </button>
            <button
              type="button"
              onClick={() => { setTranscriptOpen(false); setActiveArtId(null); setActivePanel((c) => (c === "automations" ? null : "automations")); }}
              className="flex w-full items-center justify-between rounded-lg px-2.5 py-1.5 text-[11.5px] font-semibold"
              style={{ color: activePanel === "automations" ? "var(--accent)" : "var(--text-muted)" }}
            >
              <span>Scheduled Tasks</span>
            </button>
            <div className="my-2 border-t" style={{ borderColor: "var(--border-subtle)" }} />
            <div className="px-2.5 py-1 text-[11px] font-semibold" style={{ color: "var(--text-muted)" }}>
              Artifacts · {artifacts.length}
            </div>
            {artifacts.length === 0 ? (
              <div className="px-2.5 py-1 text-[12px]" style={{ color: "var(--text-muted)" }}>
                Hover any reply → Save as Artifact
              </div>
            ) : (
              artifacts.map((art) => (
                <button
                  key={art.id}
                  type="button"
                  onClick={() => {
                    setTranscriptOpen(false);
                    setActiveArtId((cur) => (cur === art.id ? null : art.id));
                  }}
                  className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[12.5px]"
                  style={{
                    backgroundColor: activeArtId === art.id ? "var(--accent-soft)" : "transparent",
                    color: activeArtId === art.id ? "var(--text-primary)" : "var(--text-secondary)",
                  }}
                >
                  <FileText className="h-3.5 w-3.5 shrink-0" style={{ color: "var(--accent)" }} />
                  <span className="truncate">{art.title}</span>
                </button>
              ))
            )}
          </div>
        </aside>
      )}

      {/* Ctrl+K Search Palette */}
      {paletteOpen && (
        <div
          className="fixed inset-0 z-50 flex items-start justify-center bg-black/55 pt-24"
          onClick={() => setPaletteOpen(false)}
        >
          <div
            className="w-full max-w-lg overflow-hidden rounded-xl shadow-2xl"
            style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-strong)" }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center gap-2 border-b px-3.5 py-2.5" style={{ borderColor: "var(--border-subtle)" }}>
              <Search className="h-4 w-4" style={{ color: "var(--text-muted)" }} />
              <input
                autoFocus
                value={paletteQ}
                onChange={(e) => setPaletteQ(e.target.value)}
                placeholder="Jump to conversation..."
                className="flex-1 bg-transparent text-[13px] outline-none"
                style={{ color: "var(--text-primary)" }}
              />
              <button type="button" onClick={() => setPaletteOpen(false)} style={{ color: "var(--text-muted)" }}>
                <X className="h-4 w-4" />
              </button>
            </div>
            <div className="max-h-72 overflow-y-auto p-1.5">
              {(
                [
                  ["New Conversation", () => { setActiveConvId(null); setView("chat"); }],
                  ["Open Settings & Diagnostics", () => setView("settings")],
                  ["Toggle Dark / Light Theme", () => void updateSettings({ ...settings, theme: settings.theme === "dark" ? "light" : "dark" })],
                  ["Toggle Layout (Engineering / Knowledge Work)", () => void updateSettings({ ...settings, interface_layout: settings.interface_layout === "engineering" ? "knowledge" : "engineering" })],
                  ["Open Files", () => { setOverviewOpen(true); setActiveArtId(null); setTranscriptOpen(false); setActivePanel("files"); }],
                  ["Open Review & Audit", () => { setOverviewOpen(true); setActiveArtId(null); setTranscriptOpen(false); setActivePanel("review"); }],
                  ["Open Terminal (PTY)", () => { setOverviewOpen(true); setActiveArtId(null); setTranscriptOpen(false); setActivePanel("terminal"); }],
                  ["Open Proxy & Repeater (Burp-lite)", () => { setOverviewOpen(true); setActiveArtId(null); setTranscriptOpen(false); setActivePanel("proxy"); }],
                  ["Open Scope & Security Tools", () => { setOverviewOpen(true); setActiveArtId(null); setTranscriptOpen(false); setActivePanel("security"); }],
                  ["Open Findings, Graph & Profiles", () => { setOverviewOpen(true); setActiveArtId(null); setTranscriptOpen(false); setActivePanel("hub"); }],
                  ["Open Agent Loop (Autonomous Tools)", () => { setOverviewOpen(true); setActiveArtId(null); setTranscriptOpen(false); setActivePanel("agent"); }],
                  ["Open Plugins & MCP", () => { setOverviewOpen(true); setActiveArtId(null); setTranscriptOpen(false); setActivePanel("plugins"); }],
                  ["Open Scheduled Tasks", () => { setOverviewOpen(true); setActiveArtId(null); setTranscriptOpen(false); setActivePanel("automations"); }],
                ] as const
              )
                .filter(([label]) => label.toLowerCase().includes(paletteQ.toLowerCase()))
                .map(([label, action]) => (
                  <button
                    key={label}
                    type="button"
                    onClick={() => {
                      action();
                      setPaletteOpen(false);
                    }}
                    className="flex w-full items-center justify-between rounded-lg px-3 py-2 text-left text-[12.5px]"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    <span>{label}</span>
                    <span className="font-mono text-[10px]" style={{ color: "var(--accent)" }}>Action</span>
                  </button>
                ))}
              {filteredPalette.map((c) => (
                  <button
                    key={c.id}
                    type="button"
                    onClick={() => {
                      setActiveConvId(c.id);
                      setView("chat");
                      setPaletteOpen(false);
                    }}
                    className="flex w-full items-center justify-between rounded-lg px-3 py-2 text-left text-[13px]"
                    style={{ color: "var(--text-primary)" }}
                  >
                    <span className="truncate">{c.title}</span>
                    <span className="font-mono text-[10.5px]" style={{ color: "var(--text-muted)" }}>
                      {c.provider_id}
                    </span>
                  </button>
              ))}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

export default App;
