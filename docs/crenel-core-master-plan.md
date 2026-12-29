# Crenel Core — Master Product, Architecture & UI Design Plan

> **Strategy:** Build an **Antigravity-grade desktop AI agent app** first (**Stage 1: Crenel Core**) powered by **your own LLM API keys** (**OpenAI / Codex, Anthropic Claude, Google Gemini, DeepSeek**, plus any OpenAI-compatible / local model). Keep clean plugin/MCP/tool-runner seams so **Stage 2: Crenel Security Edition** (200–400 offensive & defensive security tools, Burp-lite `Proxy & Repeater`, Fintech/Web/Cloud/AD profiles, specialized security agents) snaps in later **without rewriting the app**.
>
> **Primary Dev & Target OS:** **Kali Linux** (with full Ubuntu/Debian/Fedora/Arch portability, plus Windows & macOS via Tauri v2).
>
> **Official Brand Themes:**
> - **Dark Mode (Default):** **Crimson Red Team** (`#0E080A` · `#F5F0F1` · `#F43F5E`) — [`crenel-dark-crimson-red.png`](../assets/logos/crenel-dark-crimson-red.png)
> - **White / Light Mode:** **Obsidian Teal (Classic)** (`#F8FAFC` · `#0D0E10` · `#0D9488`) — [`crenel-light-obsidian-teal.png`](../assets/logos/crenel-light-obsidian-teal.png)
>
> **Companion Reference:** [`antigravity-research.md`](./antigravity-research.md) (baseline research of Google Antigravity Desktop App).

---

## Table of Contents

1. [Project Aim, Scope & Two-Stage Strategy](#1-project-aim-scope--two-stage-strategy)
2. [Recommended Tech Stack (Kali Linux–First)](#2-recommended-tech-stack-kali-linuxfirst)
3. [System Architecture & Process Boundaries](#3-system-architecture--process-boundaries)
4. [Universal BYOK Multi-LLM Engine (Codex, Claude, Gemini, DeepSeek + Local)](#4-universal-byok-multi-llm-engine)
5. [Stage 1 Complete Feature Specification (Antigravity Parity)](#5-stage-1-complete-feature-specification)
6. [UI Design System, Themes, Wireframes & Settings](#6-ui-design-system-themes-wireframes--settings)
7. [Core User Flows](#7-core-user-flows)
8. [Agent Runtime, Tools, Subagents, Hooks & Sandbox](#8-agent-runtime-tools-subagents-hooks--sandbox)
9. [Storage, SQLite Schema & 5-Layer Memory Engine](#9-storage-sqlite-schema--5-layer-memory-engine)
10. [Communication Protocols & Internal Local API](#10-communication-protocols--internal-local-api)
11. [Security & Privacy Architecture (Built-In from Day 1)](#11-security--privacy-architecture)
12. [Monorepo Structure (Stage 1 Ready for Stage 2)](#12-monorepo-structure)
13. [Step-by-Step Build Roadmap (Level 0 → Level 5 + Stage 2 Handoff)](#13-step-by-step-build-roadmap)
14. [Risks, Traps to Avoid & Locked-In Decisions](#14-risks-traps-to-avoid--locked-in-decisions)

---

## 1. Project Aim, Scope & Two-Stage Strategy

### 1.1 The Aim
Build **Crenel**, a fast, local-first, vendor-independent desktop AI agent workbench that matches the best UX and multi-agent power of the Google Antigravity Desktop App — while giving the user **total control over which AI models run it, where data is stored, and what tools/plugins connect to it**.

### 1.2 Why Two Stages (Smartest Engineering Path)

| Stage | Name | Focus | Outcome |
| :--- | :--- | :--- | :--- |
| **Stage 1 (NOW)** | **Crenel Core (v1.0)** | Antigravity-like desktop app + **BYOK Multi-LLM Engine** (OpenAI/Codex, Claude, Gemini, DeepSeek, Ollama/local) + **Overview Bar** (`Review`, `Files`, `Terminal`, `Browser`, `Plugins >`, `Artifacts`) + Subagents, Skills, Rules, Hooks, MCP, Automations, OS Sandbox | A rock-solid daily-driver AI desktop agent for coding, research, and knowledge work — zero lock-in to one AI provider |
| **Stage 2 (LATER)** | **Crenel Security (v2.0)** | Add the **Go Tool Execution Fabric**, **Burp-lite `Proxy & Repeater`**, **200–400 declarative security tool manifests**, **Auto-Selection Domain Profiles** (Fintech, Web, API, Cloud, AD, Mobile, AI/LLM, Blue Team), **Attack-Path Graph**, **Compliance Reports**, and **specialized Offensive/Defensive Agents** | Transforms Crenel Core into a full cybersecurity platform purely by adding **sidecars, plugins, skills, profiles, and tool adapters** — **0% rewrite** of Stage 1 UI/core |

### 1.3 What Stage 1 Explicitly Does NOT Build Yet
To ship fast and cleanly without getting overwhelmed:
- No 200–400 security tool wrappers or Docker tool images yet (only the **plugin + MCP + tool registry interface**).
- No Burp-lite MITM proxy UI yet (leave a clean **pluggable tab slot** in the Overview bar).
- No cloud SaaS backend, user accounts, or subscription billing (100% local-first single-user desktop app).
- No mobile app yet (keep the local API clean so a paired mobile/web client can connect later).
- No Windows/macOS installer polish during initial dev sprints (build cleanly with Tauri v2 cross-platform crates so Linux builds first and Win/Mac follow easily).

### 1.4 Success Goals for Stage 1 (v1.0)
- Launches on **Kali Linux** (Xfce/X11 & GNOME/KDE Wayland) in **< 1 second**, idle RAM **< 100 MB** (excluding browser sidecar).
- Switch cleanly between **OpenAI/Codex, Anthropic Claude, Google Gemini, DeepSeek, and Ollama** mid-project or per subagent without losing chat history.
- Every primary **Overview** workflow works end-to-end: edit code → **Review** diff → run command → **Terminal** → test live page → **Browser** → inspect output → **Artifacts**.
- Zero plaintext API keys anywhere on disk (stored in OS Keychain / encrypted vault).
- All risky shell commands isolated in an OS-native sandbox (`bubblewrap` / namespaces on Linux) and gated by `Deny > Ask > Allow`.

---

## 2. Recommended Tech Stack (Kali Linux–First)

| Layer | Technology | Key Crates / Packages | Why This Choice |
| :--- | :--- | :--- | :--- |
| **Desktop Shell** | **Tauri v2 (Rust)** | `tauri`, `tauri-plugin-fs`, `tauri-plugin-dialog`, `tauri-plugin-notification`, `tauri-plugin-shell`, `tauri-plugin-single-instance`, `tauri-plugin-updater` | 5–10× lighter than Electron, fast cold start on Kali, native Rust access, strict capability-based IPC permissions. |
| **Frontend UI** | **React 19 + TypeScript + Vite + Tailwind CSS v4** | `lucide-react`, `zustand` (state), `@tanstack/react-virtual` (long chats/lists), `@tanstack/react-query` (async RPC cache), `react-resizable-panels` (3-pane + splits) | Huge polished ecosystem, instant HMR, rock-solid virtual scrolling for long agent logs and huge file trees. |
| **Editors, Diffs, Diagrams & Terminal UI** | Web components inside React | `@monaco-editor/react` (or CodeMirror 6), `diff2html`/Monaco DiffEditor, `@xterm/xterm` + `@xterm/addon-webgl`, `mermaid`, `react-markdown` + `remark-gfm` + `rehype-sanitize` | Native IDE-grade code editing, side-by-side diffs, GPU-accelerated terminal, live rendered artifacts. |
| **Core Backend Daemon** | **Rust** (embedded in Tauri or sibling binary `creneld`) | `tokio`, `axum` / `tonic` (Connect-RPC / HTTP+JSON), `serde`, `serde_json`, `reqwest` (`rustls-tls`, SSE streaming), `sqlx`, `ignore`, `notify`, `portable-pty`, `croner`, `sha2`, `uuid`, `tracing` | Memory-safe, ultra-fast concurrency, rock-solid state machine for agent loop, permissions, vault, compaction, and scheduler. |
| **Secret Vault & Crypto** | **Rust** | `keyring` (Linux Secret Service / `libsecret`, Win CredMan, macOS Keychain), `argon2`, `aes-gcm`, `zeroize`, `rand` | Zero-plaintext API key storage; fallback encrypted vault works on minimal Kali WMs (i3/Sway/Hyprland) with no keyring daemon. |
| **Database & Search** | **SQLite** (WAL mode) | `rusqlite` / `sqlx` + **FTS5** (full-text search) + optional **`sqlite-vec`** (semantic search) | Zero-setup local-first DB; fast concurrent reads + writes; clean repository trait allows future Postgres upgrade. |
| **Browser Automation Sidecar** | **Managed Chromium + CDP** | Rust `chromiumoxide` or small Node/Playwright CDP sidecar | **Critical Linux fix:** Tauri's WebKitGTK cannot provide Chrome DevTools Protocol automation. Running a managed Chromium sidecar gives identical **Browser** subagent power on Linux, Windows, and macOS (and effortlessly chains to Stage 2's Proxy!). |
| **Plugin / Hook / MCP Runtime** | Native + **MCP** + future **WASM** | Stdio JSON-RPC + Streamable HTTP MCP client (`rmcp` or custom Rust client); `wasmtime` hook slot ready | Connects any external MCP tool immediately in Stage 1; ready for signed WASM tool parsers in Stage 2. |
| **Stage 2 Ready Worker** *(stub in S1)* | **Go** (`services/tool-fabric-go` added in S2) | `connect-go`, Docker/Podman SDK, `net/http` MITM proxy | Clean Protobuf boundary means Go tool runners & Burp-lite Proxy drop right in during Stage 2 without touching Rust core or UI. |
| **Python Workflows** *(optional)* | **Python 3.11+ (`uv`)** | Only invoked inside isolated workflows/MCP scripts | Keeps core app 100% compiled & fast; still supports Python MCP servers & workflow scripts. |

### Kali Linux Day-1 Dev Prerequisites
```bash
sudo apt update && sudo apt install -y \
  build-essential pkg-config curl git libssl-dev \
  libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev \
  librsvg2-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev \
  libsecret-1-dev sqlite3 libsqlite3-dev bubblewrap chromium nodejs npm

curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
npm install -g pnpm
```
*(If running inside a Kali VM or NVIDIA/Wayland setup where WebKitGTK flickers: `WEBKIT_DISABLE_DMABUF_RENDERER=1 pnpm tauri dev`.)*

---

## 3. System Architecture & Process Boundaries

### 3.1 Architecture Diagram

```mermaid
flowchart TD
    subgraph UI["Tauri v2 Window — React 19 / TypeScript UI"]
        Left["Left Sidebar (Projects, Chats, Scheduled, Plugins, Settings)"]
        Center["Chat Canvas (Messages, Steps, Composer, Split Panes)"]
        Right["Overview Panel (Review, Files, Terminal, Browser, Plugins, Artifacts)"]
    end

    subgraph IPC["Secure IPC Boundary"]
        Cmd["Tauri Commands & Event Streams"]
        LocalAPI["Loopback HTTP+JSON API (127.0.0.1 + CSRF Token)"]
    end

    subgraph Core["Crenel Core Daemon (creneld — Rust)"]
        Conv["Conversation & Project Service"]
        Loop["Agent Loop Executor (Multi-Turn + Hooks)"]
        Sub["Subagent & Swarm Coordinator (Isolated Contexts)"]
        LLM["Universal BYOK LLM Router (OpenAI/Codex, Claude, Gemini, DeepSeek, Local)"]
        Ctx["Context Assembler & Compaction Engine"]
        Perm["Permission & Sandbox Engine (Deny > Ask > Allow)"]
        Custom["Customization Loader (Rules, Skills, Plugins, Hooks)"]
        MCP["MCP Client (Stdio + Streamable HTTP)"]
        Sched["Automation Scheduler (CRON_TZ Sidecars)"]
        PTY["PTY Manager (portable-pty)"]
        FS["File Watcher & Git Diff Service"]
        Vault["Encrypted Secret Vault (keyring + AES-256-GCM)"]
        Audit["Hash-Chained Audit Log (SHA-256)"]
    end

    subgraph OS["Local OS & Isolated Runtimes"]
        DB["SQLite (WAL + FTS5) + Transcripts (.jsonl)"]
        Artifacts["Artifact Store (Markdown / HTML / Media / Scratch)"]
        Bwrap["OS Sandbox (bubblewrap / namespaces / Seatbelt / AppContainer)"]
        CDP["Chromium CDP Sidecar (Browser Panel & Agent)"]
        MCPProc["External MCP Servers (Stdio / HTTP)"]
        Shell["User Shells (bash / zsh / fish / PowerShell)"]
    end

    subgraph Ext["External Providers (HTTPS Only)"]
        OAI["OpenAI / Codex API"]
        ANT["Anthropic Claude API"]
        GEM["Google Gemini API"]
        DS["DeepSeek API"]
        LOC["Local Ollama / LM Studio / vLLM"]
    end

    subgraph S2["Stage 2 Plug-In Seam (Future — No Rewrite)"]
        GoFab["Go Tool Fabric (200-400 Security Tools)"]
        Proxy["Go MITM Proxy & Repeater (Burp-Lite)"]
        SecProf["Domain Profiles (Fintech, Web, Cloud, AD)"]
    end

    UI <--> Cmd
    UI <-->|"Optional Scripts/Plugins"| LocalAPI
    Cmd <--> Conv
    Cmd <--> PTY
    Cmd <--> FS
    LocalAPI <--> Conv
    Conv --> Loop
    Loop --> Ctx
    Loop --> LLM
    Loop --> Perm
    Loop --> Sub
    Loop --> Custom
    Perm --> Bwrap
    Perm --> MCP
    Perm --> CDP
    Perm --> Audit
    Bwrap --> Shell
    MCP <--> MCPProc
    Ctx <--> DB
    Ctx <--> Artifacts
    Sched --> Conv
    Vault --> LLM
    LLM <--> OAI
    LLM <--> ANT
    LLM <--> GEM
    LLM <--> DS
    LLM <--> LOC
    Perm -.->|"Stage 2 gRPC/Connect"| GoFab
    UI -.->|"Stage 2 Overview Tab"| Proxy
    Custom -.->|"Stage 2 YAML Packs"| SecProf
```

### 3.2 Process Architecture (Why `creneld` Is a Separate Binary)
Even in Stage 1, run the Rust backend as a clean **sibling daemon (`creneld`)** supervised by Tauri (or attached via IPC/loopback):
1. **Crash isolation:** If the WebView/UI ever reloads or crashes, running agents, background tasks, and PTY terminals **survive**.
2. **Future SSH / Headless mode:** You can run the exact same `creneld` binary on a remote Linux server over OpenSSH later (just like Antigravity's SSH mode!).
3. **CLI & Automation ready:** A future `crenel` CLI, scripts, and scheduled automations talk to `creneld` via the same local HTTP+JSON API.
4. **Stage 2 ready:** When Stage 2 adds `tool-fabric-go`, it simply connects to `creneld` over local Unix Domain Socket / loopback gRPC.

---

## 4. Universal BYOK Multi-LLM Engine

This is the **heart of Stage 1**. Every model API speaks slightly different JSON, streaming events, thinking blocks, and tool-calling formats. Crenel normalizes them all behind **one Rust `LlmProvider` trait**.

### 4.1 Unified Rust Provider Contract

```rust
// Conceptual interface (not implementation code)
#[async_trait]
pub trait LlmProvider: Send + Sync {
    fn id(&self) -> ProviderId;
    fn capabilities(&self, model: &str) -> ModelCapabilities;
    async fn list_models(&self) -> Result<Vec<ModelInfo>, LlmError>;
    async fn stream_chat(
        &self,
        req: UnifiedChatRequest,
        cancel: CancellationToken,
    ) -> Result<BoxStream<'static, Result<UnifiedStreamEvent, LlmError>>, LlmError>;
}
```

**Normalized `UnifiedStreamEvent` variants:**
- `ThoughtDelta(String)` — collapsible reasoning/thinking text
- `TextDelta(String)` — visible assistant response text
- `ToolCallStart { id, name }` / `ToolCallArgsDelta { id, json_chunk }` / `ToolCallEnd { id, name, args }`
- `Usage { input_tokens, output_tokens, cached_tokens, reasoning_tokens, estimated_cost_usd }`
- `Finish { reason: Stop | ToolCalls | MaxTokens | ContentFilter | Cancelled }`
- `Error(LlmError)` — typed (`AuthFailed`, `RateLimited(retry_after)`, `ContextExceeded`, `NetworkError`, `InvalidSchema`, `ProviderOverloaded`)

### 4.2 Provider Support Matrix (Stage 1 Day-1)

| Provider | Adapter Type | API Endpoint / Format | Special Features to Handle | Key Name in Vault |
| :--- | :--- | :--- | :--- | :--- |
| **OpenAI & Codex Models** | Native `openai` | Responses API (`/v1/responses`) + Chat Completions fallback (`/v1/chat/completions`) | Coding/Codex models (`codex-*`, `gpt-*`, `o*`), `reasoning.effort` (`low`/`medium`/`high`), strict JSON-schema function calling, prompt caching stats, streaming SSE | `provider.openai.api_key` |
| **Anthropic Claude** | Native `anthropic` | Messages API (`/v1/messages`, `anthropic-version` header) | Extended `thinking` blocks + budget, `tool_use` / `tool_result` blocks, explicit `cache_control` breakpoints (huge cost saver for rules/history!), multimodal image/PDF base64 | `provider.anthropic.api_key` |
| **Google Gemini** | Native `gemini` | Gemini API (`streamGenerateContent?alt=sse`) | `thought` parts / thinking budget (`thinkingConfig`), `functionCall` / `functionResponse` (preserving thought signatures across turns!), native image/PDF/audio/video inline data, large context windows | `provider.gemini.api_key` |
| **DeepSeek** | Native `deepseek` (extends OpenAI-compat) | `https://api.deepseek.com/v1/chat/completions` | Chat + Reasoning models (`deepseek-reasoner` / R-series), maps `reasoning_content` → `ThoughtDelta`, **do not send `reasoning_content` back** in assistant history if API rejects it, handles tool-calling nuances | `provider.deepseek.api_key` |
| **OpenRouter** | Universal `openai_compat` | `https://openrouter.ai/api/v1` | One key unlocks 200+ models; optional `HTTP-Referer` & `X-Title` headers; live pricing lookup | `provider.openrouter.api_key` |
| **Custom OpenAI-Compatible** | Universal `openai_compat` | Any user `base_url` + custom headers | Covers Groq, Together, Fireworks, Mistral, xAI, Perplexity, LiteLLM Proxy, Azure OpenAI, corporate gateways | `provider.custom.<id>.api_key` |
| **Local / Air-Gapped** | Local `ollama` / `openai_compat` | `http://127.0.0.1:11434` (Ollama), `:1234` (LM Studio), `:8000` (vLLM) | Auto-discovers locally pulled models, **zero API key required**, **zero data leaves machine**, skips cloud DLP warnings | *(none)* |

### 4.3 Smart Model Features (Matching & Beating Antigravity)

| Feature | How It Works |
| :--- | :--- |
| **Per-Conversation & Per-Subagent Model** | Run main chat on **Claude** or **OpenAI/Codex**, research subagent on fast **Gemini Flash**, deep debugging on **DeepSeek Reasoner**, and sensitive drafts on local **Ollama**. |
| **Effort / Thinking Depth Selector** | Unified dropdown: `Off`, `Low`, `Medium`, `High`, `Extra` — automatically mapped to each provider's native knob (`reasoning.effort`, `thinking.budget_tokens`, `thinkingConfig.thinkingBudget`). |
| **Orchestrator Mode (Planner + Executor)** | User picks a **Planner model** (e.g., Claude / Gemini Pro / DeepSeek R) and an **Executor model** (e.g., Codex / Gemini Flash / DeepSeek Chat). Planner breaks down tasks and reviews diffs; Executor runs fast edits & tool loops — cuts API cost dramatically! |
| **Fallback Chains** | Configurable list per profile (e.g., `Claude -> OpenAI -> DeepSeek -> Local Ollama`). Automatically retries with exponential backoff on `429`/`5xx`, then fails over cleanly with a subtle UI notice. |
| **Tool-Call Schema Repair** | Smaller/local/some reasoning models occasionally emit slightly broken JSON args. Core runs a **1-shot JSON validation + repair retry** before failing the step. |
| **Real-Time Cost & Token Metering** | Local pricing table (user-editable JSON + optional remote refresh). Tracks input, cached, reasoning, and output tokens + `$` spend per **message**, **conversation**, **project**, **day**, and **month**, with optional **hard budget cap** warning/stop. |
| **Pre-Send DLP / Secret Redactor** | Optional toggle (ON by default for cloud providers) scans outgoing tool results for API keys, JWTs, `.env` secrets, SSH keys, and replaces them with `[REDACTED:SECRET_TYPE]` before sending to OpenAI/Claude/Gemini/DeepSeek. |
| **Connection Tester** | **"Test Key"** button in Settings sends a tiny 1-token ping, verifies key validity, lists available models, and shows latency in ms. |

---

## 5. Stage 1 Complete Feature Specification (Antigravity Parity)

| # | Feature | What It Does | How User Opens It | Key Behavior | Stage 2 Hook |
| :---: | :--- | :--- | :--- | :--- | :--- |
| 1 | **Projects & Workspaces** | Organizes chats, rules, skills, permissions, and files around a folder/repo. | Sidebar → **Projects** → `+ Add Folder` | Auto-discovers `.crenel/`, `AGENTS.md`, `GEMINI.md`; project overrides beat global settings; supports Git worktree isolation. | Attaches `scope.yaml` & Domain Profile (`Fintech`, `Web`, etc.) in S2 |
| 2 | **Chat Canvas & Unlimited History** | Main streaming thread with thoughts, tool rows, inline cards, and auto-resume. | **New Conversation** or `Ctrl/Cmd+K` | Virtualized rendering for huge threads; saves every event to SQLite + `.jsonl`; resumes active state after restart. | Shows normalized finding cards in S2 |
| 3 | **Smart Composer** | Rich prompt box with attachments, mentions, slash commands, model picker, and floating pill. | Bottom of Chat Canvas | `@` attaches files/folders/chats/terminals/rules/MCP; `/` runs workflows; drag-and-drop/paste images & PDFs; configurable send key. | Adds `@finding`, `@request`, `@asset` in S2 |
| 4 | **Model & Effort Picker** | Instant switch across **OpenAI/Codex, Claude, Gemini, DeepSeek, OpenRouter, Ollama** + **Orchestrator**. | `Ctrl/Cmd+/` or composer pill | Shows provider icon, context size, estimated `$/1M` tokens, effort depth (`Off`–`Extra`), and live usage badge. | Adds *"Local-Only / Zero-Egress"* lock per engagement in S2 |
| 5 | **Dual Interface Layouts** | Adapts UI clutter to match the task. | `Settings > General > Interface Layout` | **Software Engineering** (full diffs, worktrees, terminals, subagents) vs **Knowledge Work** (docs, artifacts, uploads, links). | Adds **Security Workbench** layout preset in S2 |
| 6 | **Overview Panel (Right)** | Unified side hub matching Antigravity's clean minimalist bar. | Top-right icon or `Ctrl+Alt+O` / `Cmd+Opt+O` | Fixed rows: **Review**, **Files**, **Terminal**, **Browser**, **Plugins `>`**. Dynamic sections: **Artifacts** (count badge), **Subagents**, **Background Tasks**, **Git PRs** (optional). | Plugs in **Proxy & Repeater** and **Findings / Attack Graph** rows cleanly in S2 |
| 7 | **Review (Diffs + Approvals)** | Inspects proposed edits and approves paused risky actions in one place. | Overview → **Review** | Side-by-side & unified Monaco diff editor, per-hunk Accept/Reject, inline comments sent back to agent, plus **Approval Queue** for commands. | Adds Finding triage + `intrusive` / `exploit_verify` gates in S2 |
| 8 | **Files Panel** | Fast workspace tree + code/markdown/image/PDF viewer. | Overview → **Files**, or `Ctrl/Cmd+P` | Git status badges, fuzzy finder, `.gitignore`-aware walker (`ignore` crate), live file watcher (`notify`). | Adds read-only **Evidence Vault** tab in S2 |
| 9 | **Integrated Terminal** | Multi-tab interactive OS shell inside the side/bottom pane. | Overview → **Terminal**, or `Ctrl/Cmd+J` | `portable-pty` + `xterm.js` WebGL; supports `bash`/`zsh`/`fish`/PowerShell; split tabs; agent command mirror tabs; `@terminal` mention. | Adds live Go scan output stream tabs in S2 |
| 10 | **Built-in Browser** | Live Chromium CDP viewport for previewing & automated testing. | Overview → **Browser**, or `/browser` | Managed Chromium sidecar; click/type/screenshot/console/DOM tools for isolated **Browser Subagent**; domain allowlist + JS policy. | Pre-wires `--proxy-server=127.0.0.1:8080` + auto-trusted CA to Go MITM Proxy in S2 |
| 11 | **Artifacts Viewer** | Rich deliverables saved separately from chat noise. | Overview → **Artifacts** (`count`) | Renders Markdown, Mermaid diagrams, syntax-highlighted code, sandboxed HTML widgets, PDFs; disk auto-refresh; `Ctrl/Cmd+F`; PDF/HTML/MD export. | Adds Threat Models, Attack-Path Graphs, PCI/OWASP reports in S2 |
| 12 | **Split View** | Side-by-side multitasking across chats and panels. | `Ctrl/Cmd+D` (Split Right) or **Split Down** | Monitor 2 conversations, or Chat + Diff + Terminal + Browser simultaneously. | Enables Chat + Burp-lite Repeater + Browser side-by-side in S2 |
| 13 | **Command Palette & Search** | Instant keyboard navigation across the whole app. | `Ctrl/Cmd+K` (chats), `Ctrl/Cmd+P` (files), `Ctrl/Cmd+Shift+P` (commands) | Fuzzy match with recency weighting, keyboard-only navigation, action preview. | Searches 200–400 tools, findings, and profiles in S2 |
| 14 | **Subagents & Swarm (`/swarm`)** | Spawns specialized parallel workers with isolated contexts & reactive wakeups. | Auto by agent, `/swarm`, or `/teamwork` | Modes: `inherit`, `share` (Git worktree), `branch` (clone). Live status tree in Overview; click any child to read its transcript. | Hosts Recon, Web, API, Fintech, SAST, Cloud, Blue Team agents in S2 |
| 15 | **Scheduled Automations** | Cron (`CRON_TZ`) & one-shot delayed agent runs. | Sidebar → **Scheduled Tasks**, or `/automation` / `/schedule` | **Always created DISABLED** until user enables; optional `--reuse-conversation`; records verified `agent_permissions`; shows **Runs** & logs. | Automates recurring ASM diffs & CVE/dependency checks in S2 |
| 16 | **Plugins, Skills, Rules & Hooks** | Full Antigravity-style customization system. | Sidebar → **Plugins**, or Overview → **Plugins `>`** | Progressive-disclosure `SKILL.md`, budgeted `AGENTS.md` / `GEMINI.md` rules, `hooks.json` lifecycle hooks, **Plugins** enable/disable map in `config.json`. | Adds Ed25519 signing, WASM parsers, and 200–400 `tool.yaml` manifests in S2 |
| 17 | **MCP Client** | Connects external tools & data sources (Stdio + Streamable HTTP). | **Plugins > Installed > MCP Servers** | Dynamic tool discovery, namespacing, permission tagging, health indicator, optional interactive MCP App panels. | Mounts security MCP servers seamlessly in S2 |
| 18 | **Dual Themes & Custom Themes** | **Crimson Red Team** (Dark) + **Obsidian Teal** (Light) + `/theme` customizer. | `Settings > Appearance` or `/theme` | Live CSS variable swap without reload; switches official Owl logo PNG automatically (Dark ↔ Light). | Optional auto-tint when *Intrusive/Intercept* mode armed in S2 |
| 19 | **Local Control API** | Programmatic loopback HTTP+JSON API (`ConversationService`, etc.). | Automatic on `127.0.0.1:<port>` | Protected by per-session CSRF token; powers automations, future `crenel` CLI, and scripts. | Powers `crenel` headless CI/CD & Go worker IPC in S2 |
| 20 | **Built-in Slash Commands** | Fast workflow shortcuts inside any chat. | Type `/` in composer | `/plan`, `/compact`, `/goal`, `/schedule`, `/automation`, `/browser`, `/theme`, `/swarm`, `/learn`, `/grill-me`, `/clear`, `/export`, `/cost`. | Adds `/profile`, `/scope`, `/scan`, `/report`, `/proxy` in S2 |

*(Optional Stage 1.5 nice-to-haves: **Voice Mode** via Gemini Live/Whisper, **SSH Remote Linux Host** connecting to remote `creneld` over OpenSSH, **GitHub PR status pills** via `gh`/GitHub token.)*

---

## 6. UI Design System, Themes, Wireframes & Settings

### 6.1 Official Dual Brand Themes (Exact CSS Tokens)

The app switches both **CSS color tokens** AND the **Crenel Owl logo asset** seamlessly between Dark Mode and White/Light Mode.

| Token | Dark Mode — **Crimson Red Team** *(Default)* | White / Light Mode — **Obsidian Teal (Classic)** | Usage |
| :--- | :---: | :---: | :--- |
| **App Logo** | `crenel-dark-crimson-red.png` | `crenel-light-obsidian-teal.png` | Sidebar header, splash screen, tray/dock |
| `--bg-base` | `#0E080A` | `#F8FAFC` | Main window & chat canvas |
| `--bg-surface` | `#161013` | `#FFFFFF` | Sidebar, Overview panel, cards, dialogs |
| `--bg-elevated` | `#1F171A` | `#F1F5F9` | Composer, hover rows, dropdowns, active tab |
| `--border-subtle` | `#2D1F25` | `#E2E8F0` | Hairline 1px dividers |
| `--border-strong` | `#442B35` | `#CBD5E1` | Focused inputs, active modal border |
| `--text-primary` | `#F5F0F1` | `#0D0E10` | Headings, user/assistant prose, icons |
| `--text-secondary` | `#B5A5AB` | `#475569` | Metadata, hints, inactive labels |
| `--text-muted` | `#7A6A70` | `#94A3B8` | Placeholders, disabled text |
| `--accent` | `#F43F5E` | `#0D9488` | Primary buttons, active indicators, Owl eyes |
| `--accent-hover` | `#FB7185` | `#0F766E` | Hover state |
| `--accent-soft` | `rgba(244, 63, 94, 0.14)` | `rgba(13, 148, 136, 0.12)` | Selected row, badge background |
| `--status-ok` | `#10B981` | `#059669` | Passing checks, allowed, completed |
| `--status-warn` | `#F59E0B` | `#D97706` | Pending approval, rate limit warning |
| `--status-err` | `#EF4444` | `#DC2626` | Errors, denied commands, failures |
| `--diff-add-bg` | `rgba(16, 185, 129, 0.13)` | `rgba(16, 185, 129, 0.12)` | Added lines in Review diff |
| `--diff-del-bg` | `rgba(244, 63, 94, 0.15)` | `rgba(239, 68, 68, 0.12)` | Removed lines in Review diff |

**Typography & Geometry:**
- **UI Font:** `Inter` / system sans-serif (`13.5px` body, `12px` sidebar/metadata, `18px–22px` headings).
- **Code / Terminal / Paths:** `JetBrains Mono` (`12.5px`, ligatures optional).
- **Spacing & Radius:** 4px base grid; `6px` small controls, `10px` cards/menus, `14px` composer/modals, crisp `1px` borders instead of heavy drop shadows.

### 6.2 Wireframe — Main 3-Pane Desktop Workspace

```text
+---------------------------------------------------------------------------------------------------+
| [=] [Owl] Crenel  |  Project: my-api-app  /  Refactor Auth Token Flow       [Split] [Search] [◫] |
+---------------------+---------------------------------------------------+-------------------------+
| + New Conversation  |  ● Focus: Inspecting JWT middleware (2/5 steps)   | Overview              ⋮ |
|                     |                                                   +-------------------------+
| PINNED              |  [You]                                            | [±] Review          (2) |
|  ★ System Prompts   |  Refactor auth middleware to use RS256 and add    | [ ] Files               |
|                     |  unit tests.                                      | [>_] Terminal       (1) |
| PROJECTS            |                                                   | [◎] Browser             |
| ▾ my-api-app    ⚙   |  [Crenel · Claude 4.x · High]                     | [⛨] Plugins           > |
|   ● Refactor Auth   |  ▸ Thought (1.8s)                                 +-------------------------+
|   ○ Fix SQL Query   |  ▸ read_file  src/auth/jwt.ts  (142 lines)        | Subagents             1 |
| ▸ docs-site     ⚙   |  ▸ edit_file  src/auth/jwt.ts  (+38 / -14)        |  ● Test Runner (Gemini) |
|                     |  ▸ run_command  npm test  [Sandboxed ✓]           +-------------------------+
| Scheduled Tasks     |                                                   | Background Tasks      1 |
| Plugins             |  Updated `src/auth/jwt.ts` and verified all 18    |  ↻ Build Watch          |
|                     |  unit tests pass. Review the diff in Overview.    +-------------------------+
|                     |                                                   | Artifacts             1 |
|                     |  ┌─────────────────────────────────────────────┐  |  ≡ Auth Refactor Plan   |
|                     |  │ Ask anything, @ to mention, / for commands  │  |                         |
|                     |  │                                             │  |                         |
|                     |  │ [@] [/] [📎]  [Claude ▾ High] [$0.04]  [↑]  │  | (Stage 2 adds: Proxy,   |
| ⚙ Settings  ☀/☾     |  └─────────────────────────────────────────────┘  |  Findings, Profiles)    |
+---------------------+---------------------------------------------------+-------------------------+
```

### 6.3 Wireframe — Welcome / Empty State (New Chat)

```text
+---------------------------------------------------------------------------------------------------+
|                     [Owl Logo — Dark Crimson / Light Obsidian Teal]                               |
|                                  What should we build?                                            |
|                    Local-first multi-model agent workspace • Project: none                        |
|                                                                                                   |
|         ┌─────────────────────────────────────────────────────────────────────────┐               |
|         │ Describe a task, paste a screenshot, @ a file, or / for a workflow...  │               |
|         │ [@] [/] [📎]  [Codex ▾ Medium]  [Sandbox: On ✓]                    [↑] │               |
|         └─────────────────────────────────────────────────────────────────────────┘               |
|                                                                                                   |
|      [+ Open Folder]     [/plan Plan Feature]     [Configure API Keys]     [Browse Plugins]       |
+---------------------------------------------------------------------------------------------------+
```

### 6.4 Wireframe — Overview Panel Sub-Views (Right Side Tabs)

| Sub-View | Key Visual Layout |
| :--- | :--- |
| **`Review`** | Top switcher: `[Changes (2)] [Approvals (1)]`. Changes shows file list + Monaco side-by-side diff with `[Accept Hunk]` `[Reject]` `[Comment]`. Approvals shows paused command card (`Command`, `CWD`, `Reason`, `Risk`, `[Approve Once]` `[Always Allow]` `[Deny]`). |
| **`Files`** | Search bar → collapsible tree with Git badges (`M`, `A`, `U`) → click opens code/Markdown/image preview tab with `[Edit]` and `[@ Mention in Chat]`. |
| **`Terminal`** | Tab bar (`bash 1`, `agent: npm test`, `+`) + split icon + `xterm.js` canvas + `[Send output to chat]` button. |
| **`Browser`** | Toolbar (`←`, `→`, `↻`, URL bar, `Allowlist badge`, `Screenshot`, `Stop Agent`) + live CDP Chromium viewport + collapsible Console/Network drawer. |
| **`Plugins >`** | Opens drawer/view with tabs: `Installed` \| `Marketplace` \| `Skills & Rules` \| `Custom Agents` \| `MCP Servers`. Toggle switches, health dots (`● Connected` / `○ Disabled`), `+ Add MCP`, `Reload`. |
| **`Artifacts`** | Clickable list with badge count (`Artifacts 1`). Opening shows rich Markdown/Mermaid/HTML sandboxed tab with header actions: `[Refresh]`, `[Find Ctrl+F]`, `[Copy MD]`, `[Export PDF]`, and `[Proceed]` button on executable plans. |

### 6.5 Wireframe — Settings Window (`Ctrl/Cmd + ,`)

```text
+-----------------------------------------------------------------------------------+
| Settings   [Search settings...]                              [Global | Project ▾] |
+----------------------+------------------------------------------------------------+
| PREFERENCES          | Models & API Keys (BYOK)                                   |
|  General             |                                                            |
|  Appearance          |  OpenAI / Codex      [sk-...8a2f]  [Test ✓ 240ms] [Edit]  |
|  Shortcuts           |  Anthropic Claude    [sk-ant...9c] [Test ✓ 180ms] [Edit]  |
|                      |  Google Gemini       [AIza...4k]   [Test ✓ 150ms] [Edit]  |
| AGENT                |  DeepSeek            [Not set]     [+ Add Key]            |
| > Models & API Keys  |  OpenRouter          [Not set]     [+ Add Key]            |
|  Orchestrator        |  Ollama (Local)      [http://127.0.0.1:11434] [● 3 models]|
|  Usage & Budgets     |                                                            |
|  Permissions         |  Default Model:      [Claude Sonnet / High ▾]             |
|  Browser             |  Fallback Chain:     [Claude -> Codex -> DeepSeek -> Local]|
|                      |  Pre-send Secret DLP:[● ON]  Mask keys before cloud calls  |
| SYSTEM               |                                                            |
|  Notifications       |  [+ Add Custom OpenAI-Compatible Provider]                 |
|  Storage & Backups   |                                                            |
|  Privacy & Audit     |                                                            |
+----------------------+------------------------------------------------------------+
```

### 6.6 Complete Settings Pages & Controls Table

| Category / Page | Controls | Project Override? |
| :--- | :--- | :---: |
| **Preferences > General** | Interface Layout (`Software Engineering` / `Knowledge Work`), Composer Send Key (`Enter` / `Ctrl+Enter`), Plan Review Policy (`Always Ask` / `Always Proceed`), Default Workspace Behavior, Language | Policy only |
| **Preferences > Appearance** | Theme (`Dark — Crimson Red Team`, `Light — Obsidian Teal`, `System`, custom `/theme` plugins), Conversation Width (`Compact` / `Default` / `Wide`), Font Size (UI & Code), Show/Hide Thought Blocks by Default | No |
| **Preferences > Shortcuts** | View & rebind all keyboard shortcuts + Reset to Defaults | No |
| **Agent > Models & API Keys** | Add/Edit/Delete/Test keys for **OpenAI/Codex**, **Anthropic Claude**, **Google Gemini**, **DeepSeek**, **OpenRouter**, **Custom OpenAI-Compatible** (`base_url`, headers, model list), **Ollama / LM Studio / vLLM** endpoints; Default Model & Default Effort (`Off`/`Low`/`Medium`/`High`/`Extra`) | Yes (default model) |
| **Agent > Orchestrator** | Enable Orchestrator toggle, Planner Model selector, Executor Model selector, Research Subagent default model, Fallback Chain order | Yes |
| **Agent > Usage & Budgets** | Live charts (spend by provider / model / project / day), editable `$/1M` pricing table, Monthly/Per-Project spend warning & hard stop cap, Export usage CSV | Yes (cap) |
| **Agent > Permissions** | Preset (`Request Review`, `Auto`, `Turbo`), Terminal Sandbox (`ON`/`OFF`), Auto-Execution (`always-proceed`, `proceed-in-sandbox`, `request-review`, `strict`), Non-Workspace File Access (`allow`/`ask`/`deny`), Internet Access (`allow`/`ask`/`deny`), Custom `Deny > Ask > Allow` rules table, Command Allowlist/Denylist | **Yes (all)** |
| **Agent > Browser** | Chromium path/auto-download, Headless vs visible viewport, JS Execution Policy (`Disabled`/`Request review`/`Allow`), Domain Allowlist, Clear Cookies/Cache, Custom Proxy URL *(prepares Stage 2!)* | Yes |
| **System > Notifications** | Desktop notification on Task Complete, Approval Needed, Automation Finished/Failed, Sound alert toggle | No |
| **System > Storage & Backups** | Data directory path (XDG), DB size, Transcript retention (`Unlimited` default / optional days), Vacuum/Compact DB, Export/Import workspace backup | No |
| **System > Privacy & Audit** | Pre-send DLP Secret Redaction (`ON` default), **Local-Only Mode** (blocks all cloud LLM endpoints), View/Verify **SHA-256 Audit Log**, Clear API Logs | Yes (Local-Only) |
| **System > App & Advanced** | Keep computer awake during runs, Run in background / tray, Auto-check updates, Local API port & copy token, Diagnostics log viewer (`tracing`) | No |

### 6.7 Keyboard Shortcuts (Linux / Windows / macOS)

| Action | Linux / Windows | macOS |
| :--- | :--- | :--- |
| New Conversation | `Ctrl + N` | `Cmd + N` |
| Search Conversations | `Ctrl + K` | `Cmd + K` |
| Quick Open File | `Ctrl + P` | `Cmd + P` |
| Command Palette | `Ctrl + Shift + P` | `Cmd + Shift + P` |
| Split Pane Right | `Ctrl + D` | `Cmd + D` |
| Toggle Left Sidebar | `Ctrl + B` | `Cmd + B` |
| Toggle Overview Panel | `Ctrl + Alt + O` | `Cmd + Option + O` |
| Toggle Terminal | `Ctrl + J` | `Cmd + J` |
| Open Model / Effort Picker | `Ctrl + /` | `Cmd + /` |
| Open Settings | `Ctrl + ,` | `Cmd + ,` |
| Search Settings | `Ctrl + Alt + ,` | `Option + Cmd + ,` |
| Toggle Dark ↔ Light Theme | `Ctrl + Shift + T` | `Cmd + Shift + T` |
| Cancel Running Agent Turn | `Esc` (twice or button) | `Esc` (twice or button) |
| Find inside Artifact / Chat | `Ctrl + F` | `Cmd + F` |
| Reorder Sidebar Items | `Alt + Shift + ↑/↓` | `Option + Shift + ↑/↓` |

### 6.8 Loading, Empty, Error & Offline States
- **Loading / Streaming:** Pulsing **accent dot** (`#F43F5E` dark / `#0D9488` light) next to live step, smooth skeleton shimmer on file trees & plugin lists, streaming token cursor, live elapsed timer + token ticker.
- **Empty States:** Helpful one-click action pills (never a blank dead screen) — e.g., no API key configured → *"Add OpenAI, Claude, Gemini, DeepSeek, or Ollama to get started"*; no artifacts → *"Plans and reports generated by the agent appear here"*; no scheduled tasks → *"Create your first scheduled task"*.
- **Error States:** Clear human message + **one-click fix button**:
  - `401 Invalid API Key` → `[Update Key]`
  - `429 Rate Limit` → live countdown retry + `[Switch to Fallback Model]`
  - `Context Too Long` → `[Compact History (/compact)]`
  - `Ollama Unreachable` → `[Check http://127.0.0.1:11434]` + start instructions
  - `Sandbox Missing (bwrap)` → exact `sudo apt install bubblewrap` hint
  - `Network Offline` → auto-suggests **Local Ollama** model seamlessly!

---

## 7. Core User Flows

### 7.1 First Launch & Adding LLM API Keys
1. Launch **Crenel** on Kali Linux → sleek dark **Crimson Red Team** welcome screen with the Owl logo (toggleable to **Obsidian Teal** light mode anytime).
2. Onboarding card prompts: *"Connect at least one model provider"* (OpenAI/Codex, Anthropic Claude, Google Gemini, DeepSeek, OpenRouter, or **Local Ollama**).
3. User pastes API key → Rust saves it directly into **Linux Secret Service (`libsecret`)** (or `vault.enc` fallback if no keyring exists) — never stored in SQLite or logs.
4. Clicks **Test Key** → `creneld` calls the provider's lightweight check, discovers available models, displays green check + latency, and sets default model + effort.

### 7.2 Creating a Project & Auto-Discovery
1. Click **Projects → `+ Add Folder`** and select a repository/folder.
2. `creneld` walks upward to repo root, loading `.crenel/` (rules, skills, plugins, `hooks.json`, `mcp_config.json`), `AGENTS.md`, and `GEMINI.md`.
3. User optionally clicks the project **⚙ gear icon** to override default model (e.g., Codex for coding repo, Gemini for research folder), `Local-Only Mode`, sandbox setting, or permission preset.

### 7.3 Running a Task (End-to-End)
1. Click **New Conversation** → type prompt (with optional `@file`, `/plan`, or pasted image).
2. `ContextAssembler` builds prompt (system instructions + budgeted rules + skill metadata + transcript + attachments).
3. `LlmRouter` checks DLP redactor (if cloud provider) → streams `ThoughtDelta`, `TextDelta`, and `ToolCall`s from the selected provider.
4. Agent updates `update_focus` / `update_steps` in the UI → executes tools → loops until finished or needs user input.
5. Costs, tokens, transcripts, and artifacts save immediately to disk. Restarting mid-chat resumes right where it stopped.

### 7.4 Approving a Command (Permission Gate)
1. Agent emits `run_command` (e.g., `rm -rf dist && npm run build`).
2. `PreToolUse` hooks run first (`allow` / `deny` / `ask` / `force_ask` / `overwrite`).
3. Permission Engine evaluates **`Deny > Ask > Allow`** + active preset (`Request Review`, `Auto`, `Turbo`).
4. If approval is required:
   - The step pauses and increments the **Overview → Review → Approvals** badge.
   - Modal/inline card shows **exact command**, **working directory**, **sandbox status**, and **why it paused**.
   - Buttons: **`Approve Once`**, **`Always Allow This Prefix`**, **`Deny (Send Reason)`**.
5. Every decision writes an entry to the **SHA-256 hash-chained audit log**.

### 7.5 Reviewing Changes & Artifacts
1. File edits produced by `edit_file` / `write_file` show live in **Overview → Review → Changes** (plus inline summary pills in chat).
2. User opens the side-by-side diff, reviews hunks, accepts/rejects, or leaves an inline comment → clicking **"Send Comments"** returns structured feedback directly to the agent.
3. Plans written to **Artifacts** include an optional **Proceed** button so the user approves the blueprint before any code changes happen.

### 7.6 Spawning Subagents & Split View
1. User asks a large task or runs `/swarm`.
2. Coordinator spawns child subagents (each with its own `conversationId`, optional different model like Gemini Flash for research, and optional `share` Git worktree).
3. **Overview → Subagents** updates live with status dots. User clicks a child to inspect it in a **Split Right** (`Ctrl+D`) pane without losing sight of the main chat.
4. Subagents send back concise final results via reactive wakeup — no raw noise pollutes the parent thread.

### 7.7 Scheduling an Automation
1. User opens **Scheduled Tasks** or types `/automation`.
2. Picks cadence (`Hourly` / `Daily` / `Weekly` / custom cron with `CRON_TZ`), model (e.g., cheap DeepSeek/Gemini Flash), optional `--reuse-conversation`, and self-contained task prompt.
3. `creneld` writes `~/.config/crenel/sidecars/<id>/sidecar.json` — **created DISABLED by default**.
4. User optionally clicks **Test Run Now** to verify exact `agent_permissions.access_grants`.
5. User reviews permissions and explicitly clicks **Enable** → scheduler fires on cron ticks and records run transcripts under **Runs**.

---

## 8. Agent Runtime, Tools, Subagents, Hooks & Sandbox

### 8.1 Agent Execution Loop (Deterministic State Machine)

```mermaid
stateDiagram-v2
    [*] --> SessionStart: New conversation
    SessionStart --> Idle
    Idle --> PreInvocation: User message / wakeup
    PreInvocation --> CallingModel: invocationNum++
    CallingModel --> StreamingResponse: HTTPS SSE
    StreamingResponse --> StopCheck: No tool calls
    StreamingResponse --> ToolGate: Tool call(s) emitted
    ToolGate --> ExecutingTool: Allowed / Approved
    ToolGate --> ReturningResult: Denied (reason returned)
    ExecutingTool --> PostToolUse: Tool output
    PostToolUse --> ReturningResult: Optional overwriteResult
    ReturningResult --> PostInvocation: Append to trajectory
    PostInvocation --> PreInvocation: Continue / force_continue
    PostInvocation --> Idle: terminate
    StopCheck --> PreInvocation: Stop hook = "continue"
    StopCheck --> Idle: Completed (NO_TOOL_CALL)
```

**Termination reasons (tracked in DB & audit log):**
`NO_TOOL_CALL`, `MAX_INVOCATIONS` (default configurable, e.g., 50 per turn), `MAX_FORCED_INVOCATIONS`, `MAX_TOKEN_BUDGET_EXCEEDED`, `COST_CAP_EXCEEDED`, `ERROR`, `USER_CANCELED`, `TERMINAL_HOOK`.

### 8.2 Stage 1 Built-In Tool Catalog

| Tool Name | Purpose | Default Sandbox / Risk | Output Handling |
| :--- | :--- | :--- | :--- |
| `read_file` | Reads text (line-range), images, PDFs, docs, spreadsheets | Read workspace; ask outside | Truncated safely (e.g., 800 lines / 46 KB) |
| `write_file` | Creates/overwrites/appends files or Artifacts | Write workspace / artifact dir | Emits Review diff event |
| `edit_file` | Exact search/replace (single or multi-edit atomic) | Write workspace | Emits Review diff event + undo snapshot |
| `list_dir` / `search_files` | Fast `.gitignore`-aware file listing & ripgrep search | Read workspace | Capped matches to avoid token bloat |
| `run_command` | Runs shell command (`bash`/`zsh`/PS), supports backgrounding & timeout | **OS Sandbox ON** (`bwrap`/ns/Seatbelt/AppContainer) | Streams stdout/stderr; caps returned tail |
| `manage_task` | `list`, `status`, `send_input`, `kill` background processes | Local runtime | Returns structured state |
| `web_search` / `fetch_url` | Searches web or fetches clean Markdown page | Internet policy + URL allowlist | Strips scripts; marks content as untrusted data |
| `browser_*` | Controlled Chromium CDP (`navigate`, `click`, `type`, `screenshot`, `dom`, `console`) | Isolated `browser` subagent + domain allowlist + JS policy | Returns screenshot + compact DOM snapshot |
| `invoke_subagent` / `send_message` / `manage_subagents` | Spawns, messages, lists, or kills isolated child agents | Inherits capped permissions | Reactive wakeup message |
| `update_focus` / `update_steps` | Updates live progress pill & step checklist in UI | UI-only | No side effects |
| `ask_question` | Shows clean interactive multiple-choice card to user | UI-only | Waits for user answer |
| `schedule` | One-shot timers & cron wakeups inside/across sessions | Disabled-by-default for persistent cron | Fires wakeup prompt |
| `call_mcp_tool` / `list_mcp_resources` | Calls discovered tools/resources from connected MCP servers | Per-server trust & permission rules | Namespaced `<server>__<tool>` |
| *(Stage 2 seam)* `search_tools` / `exec_security_tool` | **Dynamic 3-tier router for 200–400 tools** | Disabled until Stage 2 plugin enabled | Unified `Finding`/`Asset` schema |

### 8.3 Lifecycle Hooks (`hooks.json`)
Compatible with Antigravity's clean JSON stdin/stdout contract (camelCase keys):
- **Events:** `SessionStart`, `PreInvocation`, `PostInvocation`, `PreToolUse`, `PostToolUse`, `Stop`.
- **Matcher:** Regex on tool name for `PreToolUse` / `PostToolUse` (e.g., `"run_command|edit_file"`, `"browser_.*"`).
- **Decisions (`PreToolUse`):** `"allow"`, `"deny"`, `"ask"`, `"force_ask"`, optional `"overwrite"` (shallow arg patch), optional `"reason"`.
- **Result Patch (`PostToolUse`):** optional `"overwriteResult"` (great for redacting/filtering noisy output).
- **Error Policy:** User/workspace hook errors **fail open** (logged clearly); policy/org/sandbox hooks **fail closed**.
- **Timeouts:** Default `30s`, synchronous shell execution (`sh -c` on Unix, `cmd /c` on Windows).

### 8.4 OS-Native Terminal Sandbox (Kali Linux First)
| OS | Mechanism | Default Allowed | Default Blocked |
| :--- | :--- | :--- | :--- |
| **Linux (Kali / Ubuntu / Fedora / Arch)** | **`bubblewrap` (`bwrap`)** mount/PID/IPC/net namespaces + optional `rlimit`/cgroups | Project folder (RW), `/tmp` (RW), build caches (RW), `/usr`, `/lib`, `/etc` (RO) | `~/.ssh`, `~/.aws`, `~/.gnupg`, `~/.config/crenel`, `.env`, `~/.git-credentials`, outbound net unless allowed |
| **macOS** | Seatbelt (`sandbox-exec` profile) | Project folder, temp, caches, system libs | Keychains, `~/.ssh`, `.env`, unapproved hosts |
| **Windows** | AppContainer / Restricted Job Object | Project folder, temp, caches | User profile secrets, unapproved hosts |

**Permission Presets:**
- **`Request Review` (Default):** Sandboxed commands run automatically; unsandboxed/outside-workspace/network writes pause for approval.
- **`Auto`:** Runs safe reversible commands automatically; prompts on destructive/external/unsandboxed ops.
- **`Turbo`:** Disables sandbox & skips most prompts (only for disposable trusted sandboxes — clear warning banner in UI!).

---

## 9. Storage, SQLite Schema & 5-Layer Memory Engine

### 9.1 XDG Local Paths (Kali Linux / Linux Default)
*(Windows uses `%APPDATA%\crenel` / `%LOCALAPPDATA%\crenel`; macOS uses `~/Library/Application Support/crenel`.)*

```text
~/.config/crenel/                         # User config (portable / dotfile-friendly)
├── config.json                           # Global UI, theme, plugin enable/disable map
├── mcp_config.json                       # Global MCP servers (Stdio + Streamable HTTP)
├── pricing.json                          # Editable per-model $/1M token pricing table
├── rules/                                # Global always-on rules (AGENTS.md)
├── skills/                               # Global reusable skills (<name>/SKILL.md)
├── plugins/                              # Installed plugins (plugin.json, skills, rules, hooks, mcp)
└── sidecars/<sidecar-id>/sidecar.json    # Scheduled automations & UI sidecars

~/.local/share/crenel/                    # App data & state
├── crenel.db                             # SQLite (WAL + FTS5 + optional sqlite-vec)
├── vault.enc                             # Fallback Argon2id + AES-256-GCM key vault
├── brains/<conversation-id>/
│   ├── artifacts/                        # Persistent Markdown, Mermaid, HTML, PDFs
│   ├── scratch/                          # Temp scripts & intermediate outputs
│   ├── uploads/                          # Pasted/dragged user media
│   └── logs/
│       ├── transcript.jsonl              # Compact JSON Lines log (truncated_fields flagged)
│       └── transcript_full.jsonl         # Full untruncated event log
├── sidecar_data/<sidecar-id>/
│   ├── events/                           # Automation run history
│   └── logs/sidecar.log                  # Rolling scheduler logs
└── audit/audit.log.jsonl                 # Append-only SHA-256 hash-chained audit log

~/.cache/crenel/                          # Disposable caches (browser cache, thumbnails, temp)

<project-root>/.crenel/                   # Workspace-scoped (safe to commit to Git)
├── settings.json                         # Project overrides (no secrets!)
├── rules/ | AGENTS.md                    # Repo-specific rules
├── skills/                               # Repo-specific skills
├── plugins/                              # Repo-specific plugins
├── hooks.json                            # Repo lifecycle hooks
└── mcp_config.json                       # Repo MCP servers
```

### 9.2 Core SQLite Schema (`crenel.db`, WAL + Foreign Keys + FTS5)

```sql
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE projects (
    id              TEXT PRIMARY KEY,          -- UUID
    name            TEXT NOT NULL,
    root_path       TEXT NOT NULL UNIQUE,
    interface_mode  TEXT DEFAULT 'engineering',-- engineering | knowledge
    settings_json   TEXT NOT NULL DEFAULT '{}',-- project overrides (sandbox, model, local_only)
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL
);

CREATE TABLE conversations (
    id                   TEXT PRIMARY KEY,     -- UUID
    project_id           TEXT REFERENCES projects(id) ON DELETE SET NULL,
    parent_conv_id       TEXT REFERENCES conversations(id) ON DELETE CASCADE,
    root_conv_id         TEXT NOT NULL,
    workspace_mode       TEXT DEFAULT 'inherit', -- inherit | share | branch
    workspace_path       TEXT,
    title                TEXT,
    summary              TEXT,
    provider_id          TEXT,                 -- openai | anthropic | gemini | deepseek | ollama | custom:*
    model_id             TEXT,
    effort               TEXT DEFAULT 'medium',
    run_state            TEXT DEFAULT 'idle',  -- idle | running | cancelling | waiting_approval | error
    pinned               INTEGER DEFAULT 0,
    starred              INTEGER DEFAULT 0,
    archived             INTEGER DEFAULT 0,
    tags_json            TEXT DEFAULT '[]',
    group_id             TEXT,
    created_at           INTEGER NOT NULL,
    updated_at           INTEGER NOT NULL
);

CREATE TABLE messages (
    id              TEXT PRIMARY KEY,
    conv_id         TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    seq             INTEGER NOT NULL,
    role            TEXT NOT NULL,             -- system | user | assistant | tool
    content_json    TEXT NOT NULL,             -- normalized text/thought/media/tool blocks
    compacted_flag  INTEGER DEFAULT 0,         -- 1 if folded into a compaction summary
    created_at      INTEGER NOT NULL
);

CREATE TABLE steps (
    id              TEXT PRIMARY KEY,
    conv_id         TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    step_index      INTEGER NOT NULL,
    kind            TEXT NOT NULL,             -- model_call | tool_call | hook | approval | error
    tool_name       TEXT,
    args_json       TEXT,
    result_summary  TEXT,
    status          TEXT NOT NULL,             -- running | ok | denied | failed | cancelled
    duration_ms     INTEGER,
    created_at      INTEGER NOT NULL
);

CREATE TABLE artifacts (
    id              TEXT PRIMARY KEY,
    conv_id         TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    title           TEXT NOT NULL,
    kind            TEXT NOT NULL,             -- markdown | html | mermaid | diff | pdf | image
    file_path       TEXT NOT NULL,
    summary         TEXT,
    request_feedback INTEGER DEFAULT 0,
    updated_at      INTEGER NOT NULL
);

CREATE TABLE providers (
    id              TEXT PRIMARY KEY,          -- openai | anthropic | gemini | deepseek | custom:*
    display_name    TEXT NOT NULL,
    kind            TEXT NOT NULL,             -- openai | anthropic | gemini | deepseek | openai_compat | ollama
    base_url        TEXT,
    headers_json    TEXT DEFAULT '{}',         -- non-secret custom headers
    enabled         INTEGER DEFAULT 1,
    has_key         INTEGER DEFAULT 0,         -- secret itself lives ONLY in keyring / vault.enc
    last_checked_at INTEGER,
    last_latency_ms INTEGER
);

CREATE TABLE llm_usage (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    conv_id           TEXT,
    project_id        TEXT,
    provider_id       TEXT NOT NULL,
    model_id          TEXT NOT NULL,
    input_tokens      INTEGER NOT NULL DEFAULT 0,
    cached_tokens     INTEGER NOT NULL DEFAULT 0,
    reasoning_tokens  INTEGER NOT NULL DEFAULT 0,
    output_tokens     INTEGER NOT NULL DEFAULT 0,
    estimated_cost_usd REAL NOT NULL DEFAULT 0,
    created_at        INTEGER NOT NULL
);

CREATE TABLE permission_rules (
    id              TEXT PRIMARY KEY,
    project_id      TEXT,                      -- NULL = global
    effect          TEXT NOT NULL,             -- deny | ask | allow
    pattern         TEXT NOT NULL,             -- e.g. command(rm -rf), read_file(/etc), url(*.example.com)
    created_at      INTEGER NOT NULL
);

CREATE TABLE approvals (
    id              TEXT PRIMARY KEY,
    conv_id         TEXT NOT NULL,
    step_id         TEXT NOT NULL,
    tool_name       TEXT NOT NULL,
    payload_json    TEXT NOT NULL,
    decision        TEXT,                      -- allow_once | allow_always | deny
    reason          TEXT,
    created_at      INTEGER NOT NULL,
    decided_at      INTEGER
);

CREATE TABLE automations (
    id              TEXT PRIMARY KEY,
    display_name    TEXT NOT NULL,
    cron_expr       TEXT NOT NULL,             -- includes CRON_TZ=<IANA>
    prompt          TEXT NOT NULL,
    project_id      TEXT,
    model_override  TEXT,
    reuse_conv      INTEGER DEFAULT 0,
    enabled         INTEGER DEFAULT 0,         -- ALWAYS starts disabled!
    last_status     TEXT,
    last_run_at     INTEGER,
    next_run_at     INTEGER
);

CREATE TABLE audit_log (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    ts              INTEGER NOT NULL,
    actor           TEXT NOT NULL,             -- user | agent:<id> | hook:<name> | scheduler
    event_type      TEXT NOT NULL,
    payload_json    TEXT NOT NULL,
    prev_hash       TEXT NOT NULL,
    entry_hash      TEXT NOT NULL              -- SHA-256(prev_hash || ts || actor || event_type || payload_json)
);

-- Fast keyword search across all conversation history
CREATE VIRTUAL TABLE messages_fts USING fts5(content, conv_id UNINDEXED, message_id UNINDEXED);

-- Stage 2 tables plug in cleanly via migration v2 (no changes to Stage 1 tables):
--   assets, services, endpoints, identities, edges, findings, evidence_blobs, tool_runs, proxy_messages
```

### 9.3 5-Layer Memory & Context Engine

1. **Working Context (Per Model Call):** System instructions + active tool schemas + budgeted rules + skill metadata + recent uncompacted messages + latest attachments.
2. **Session Transcripts (`transcript.jsonl` + `transcript_full.jsonl`):** Every message/step persisted append-only on disk; survives restarts and powers instant replay/debugging.
3. **Smart Context Compaction (`/compact` + Auto Trigger):**
   - Triggers when estimated prompt tokens reach **~75–80%** of the selected model's context limit (or user runs `/compact`).
   - Calls a fast configured model (or current model) to produce a **structured summary checkpoint**: *Goal, Decisions Made, Key Files Touched, Open Errors/TODOs, Artifact Paths*.
   - Marks old raw messages `compacted_flag = 1`, injects the summary checkpoint, keeps the last N recent turns intact — **zero data deleted** from `transcript_full.jsonl`!
4. **Structured Artifacts & `scratch/`:** Important plans, specs, and outputs live as real files on disk so they survive compaction and can be re-read anytime.
5. **Rules & Progressive-Disclosure Skills:**
   - **Priority (highest → lowest):** Project `.crenel/` (walked up from CWD to repo root) → Project declared JSON → Global `~/.config/crenel/` → Built-in defaults.
   - **Hard Budgets:** Max **24 KB** per rule file (truncated on line boundary), shared **20,000-token** aggregate rules budget (over-budget rules demoted to file-path pointers), deduplicated by resolved path.
   - **Skills (`SKILL.md`):** Injects only `name` + `description` upfront; reads full `SKILL.md` only when relevant.
   - **Cross-Chat Recall:** `/learn` saves durable corrections as rules/skills; `@conversation` pulls older threads; MCP servers can attach vector/notes memory.

---

## 10. Communication Protocols & Internal Local API

### 10.1 End-to-End Sequence Diagram

```mermaid
sequenceDiagram
    participant UI as React UI (Tauri WebView)
    participant Core as creneld (Rust Core)
    participant Vault as OS Keychain / vault.enc
    participant LLM as LLM API (Codex / Claude / Gemini / DeepSeek)
    participant Sandbox as OS Sandbox / Tool / MCP
    participant Sub as Subagent (Own Context)

    UI->>Core: send_message(conv_id, text, attachments)
    Core->>Core: Load Rules, Skill metadata, Transcript
    Core->>Vault: Fetch API key (in-memory only, zeroized after)
    Core->>Core: Run DLP Secret Redactor (if cloud provider)
    Core->>LLM: HTTPS SSE Stream (Normalized Request)
    LLM-->>Core: ThoughtDelta + TextDelta + ToolCall
    Core-->>UI: Live Stream Events (thoughts, text, focus)
    Core->>Core: Run PreToolUse Hooks + Deny>Ask>Allow Check
    alt Needs Approval
        Core-->>UI: Pause + Emit Approval Card
        UI->>Core: approve_step(id, allow_once)
    end
    Core->>Sandbox: Execute (bwrap / MCP Stdio / HTTP / CDP)
    Sandbox-->>Core: Output
    Core->>Core: PostToolUse Hook + Audit Log Hash-Chain
    Core->>Sub: invoke_subagent (if delegated)
    Sub-->>Core: Reactive Wakeup (final summary)
    Core->>LLM: Continue turn with tool results
    LLM-->>Core: Final response
    Core-->>UI: Done + Usage/Cost update + Artifact refresh
```

### 10.2 Internal Local API Surface (Tauri IPC + Loopback Connect-RPC HTTP+JSON)

Binds **strictly to `127.0.0.1:<random-or-configured-port>`** with a per-launch random **`x-crenel-csrf-token`** header:

| Service | Key Methods | Purpose |
| :--- | :--- | :--- |
| **`ConversationService`** | `Create`, `List`, `Get`, `Update`, `Delete`, `SendMessage`, `CancelTurn`, `Compact`, `Fork` | Full conversation lifecycle (also callable by automations & scripts) |
| **`ProjectService`** | `Add`, `List`, `Get`, `UpdateSettings`, `Remove`, `DiscoverCustomizations` | Workspaces & `.crenel/` discovery |
| **`ModelService`** | `ListProviders`, `SetApiKey`, `DeleteApiKey`, `TestProvider`, `ListModels`, `GetUsage`, `SetBudget` | Complete BYOK key & model management |
| **`PermissionService`** | `ListRules`, `UpsertRule`, `DeleteRule`, `ListPendingApprovals`, `DecideApproval`, `VerifyAuditChain` | Permissions, HITL approvals, audit integrity |
| **`ArtifactService`** | `List`, `Read`, `Save`, `ExportPdf`, `Watch` | Artifacts & disk auto-refresh |
| **`FileService`** | `ListTree`, `ReadFile`, `WriteFile`, `GitStatus`, `GitDiff`, `ApplyPatch`, `Watch` | `Files` & `Review` panels |
| **`TerminalService`** | `CreatePty`, `WritePty`, `ResizePty`, `KillPty`, `ListSessions` | `Terminal` panel (`portable-pty`) |
| **`BrowserService`** | `Navigate`, `Click`, `Type`, `Screenshot`, `GetDom`, `GetConsole`, `ClearData` | `Browser` CDP sidecar |
| **`PluginService`** | `ListPlugins`, `TogglePlugin`, `Reload`, `ListMcp`, `AddMcp`, `ListSkills`, `ListRules` | `Plugins >` drawer & MCP control |
| **`AutomationService`** | `List`, `Create` (disabled), `TestRun`, `Enable`, `Disable`, `GetRuns`, `GetLogs` | Scheduled cron tasks |

### 10.3 MCP Client Contract
- **Stdio Transport:** Spawns local subprocess, communicates JSON-RPC over `stdin`/`stdout`, passes `PLUGIN_ROOT` and `PLUGIN_DATA` env vars.
- **Streamable HTTP Transport:** Connects to `https://.../mcp` (rejects plain `http://` for non-localhost unless user explicitly allows).
- **Tool Namespacing:** Prefixes discovered tools as `mcp__<server>__<tool>` to prevent collisions with built-in tools.
- **Untrusted Output Tagging:** Wraps returned MCP/web content with clear data-boundary delimiters to lower indirect prompt-injection risk.

---

## 11. Security & Privacy Architecture (Built-In from Day 1)

Even before Stage 2 adds offensive/defensive security tools, **Crenel Core** executes real shell commands, reads files, drives a browser, and talks to external APIs — so strong security is non-negotiable from Day 1:

| Control | How Crenel Enforces It |
| :--- | :--- |
| **Zero-Plaintext API Keys** | Keys live exclusively in OS Keychain (`keyring` → `libsecret` on Kali) or `vault.enc` (Argon2id + AES-256-GCM). Held in memory wrapped in `zeroize::Zeroizing<String>`; never logged, never stored in SQLite, never passed to agents or `run_command` env. |
| **Pre-Send DLP Redactor** | Scans outgoing cloud LLM payloads (tool outputs & pasted snippets) for OpenAI/Anthropic/Gemini/AWS/GitHub keys, Bearer JWTs, PEM private keys, `.env` secrets, and credit card patterns. Replaces with `[REDACTED:<type>]` before HTTPS egress. |
| **Local-Only Privacy Lock** | One toggle per project physically blocks **all** cloud LLM endpoints so only `127.0.0.1` local models (Ollama/LM Studio/vLLM) can run. |
| **OS-Native Command Sandbox** | `bubblewrap` (`bwrap`) on Linux blocks `~/.ssh`, `~/.gnupg`, `~/.config/crenel`, `.env`, and unapproved network access by default. |
| **Non-LLM Permission Enforcement** | `Deny > Ask > Allow` runs inside **Rust code**, never solely inside system prompts. Prompt-injected files or websites cannot bypass permission gates. |
| **Loopback API + CSRF Token** | `creneld` binds strictly to `127.0.0.1` and requires a random per-launch `x-crenel-csrf-token` header on every HTTP call. |
| **Sandboxed HTML Artifacts** | HTML/JS widgets render inside `iframe sandbox="allow-scripts"` with strict CSP (no parent DOM access, no Tauri IPC access, no unauthorized external requests). |
| **Browser Subagent Isolation** | Browser subagent has zero filesystem/shell tools and obeys domain allowlist + JS execution policy. |
| **Safe Automations** | Every newly created scheduled automation starts **DISABLED** and requires explicit user opt-in after permission review. |
| **Tamper-Evident Audit Chain** | Every command, approval, policy block, and API config change appends a SHA-256 hash-chained row to `audit.log.jsonl` (verifiable via **Settings → Privacy & Audit → Verify Chain**). |
| **Zero Hidden Telemetry** | Crenel Core ships with **zero analytics/phone-home telemetry**. Network calls happen *only* to LLM APIs, MCP servers, or URLs the user explicitly enables. |

---

## 12. Monorepo Structure (Stage 1 Clean, Stage 2 Ready)

```text
Crenel/
├── README.md
├── assets/
│   ├── logos/
│   │   ├── crenel-dark-crimson-red.png       # Dark Mode icon (Crimson Red Team)
│   │   ├── crenel-light-obsidian-teal.png    # Light Mode icon (Obsidian Teal)
│   │   └── crenel-logo-preview.png
│   └── references/
│       └── overview-bar-reference.png
├── docs/
│   ├── crenel-core-master-plan.md            # THIS MASTER PLAN (Stage 1)
│   ├── architecture-plan.md                  # Stage 2 Security Platform vision
│   └── leveled-development-plan.md           # Stage 2 Kali Security roadmap
├── apps/
│   └── desktop/                              # Tauri v2 + React 19 + TS + Tailwind v4
│       ├── src/
│       │   ├── app/                          # Layout shell, theme provider, router
│       │   ├── components/
│       │   │   ├── sidebar/                  # Projects, Chats, Scheduled, Plugins
│       │   │   ├── chat/                     # Messages, thoughts, tool rows, composer
│       │   │   ├── overview/                 # Overview bar + Review/Files/Term/Browser/Artifacts
│       │   │   ├── settings/                 # Global + Project settings pages
│       │   │   └── modals/                   # Approvals, Add Key, Command Palette, Enable Cron
│       │   ├── stores/                       # Zustand stores (ui, chats, models, tasks)
│       │   ├── lib/                          # Typed IPC/RPC client, shortcuts, theme tokens
│       │   └── styles/                       # themes.css (Crimson Dark + Obsidian Teal Light)
│       └── src-tauri/                        # Tauri v2 shell, tray, capabilities, icon bundle
├── crates/                                   # Rust workspace
│   ├── crenel-core/                          # Agent loop, state machine, subagents, swarm
│   ├── crenel-llm/                           # LlmProvider trait + OpenAI/Codex, Claude, Gemini, DeepSeek, compat, Ollama
│   ├── crenel-vault/                         # keyring + Argon2id/AES-256-GCM fallback + Zeroizing
│   ├── crenel-dlp/                           # Pre-send secret/PII redactor
│   ├── crenel-storage/                       # SQLite WAL + FTS5 + transcripts + compaction
│   ├── crenel-policy/                        # Deny>Ask>Allow, bwrap/Seatbelt/AppContainer sandbox
│   ├── crenel-custom/                        # Rules (24KB/20k), Skills, Plugins, Hooks, MCP client
│   ├── crenel-pty/                           # portable-pty shell session manager
│   ├── crenel-browser/                       # Chromium CDP sidecar controller
│   ├── crenel-scheduler/                     # CRON_TZ automation runner
│   ├── crenel-audit/                         # SHA-256 hash-chained audit logger
│   └── creneld/                              # Standalone local daemon binary (Connect-RPC HTTP+JSON)
├── proto/                                    # Shared Protobuf definitions (Rust <-> UI <-> S2 Go)
├── defaults/                                 # Built-in rules, starter skills, default pricing.json
│
│   # ── STAGE 2 ADDITIONS (Not built yet — zero changes to crates/ above) ──
├── services/                                 # (S2) tool-fabric-go (200-400 tools + Burp-lite Proxy)
└── catalog/                                  # (S2) tools/, profiles/ (fintech, web, cloud...), security skills
```

---

## 13. Step-by-Step Build Roadmap (Stage 1: Level 0 → Level 5)

| Level | Focus | Key Engineering Deliverables | Est. Time (Solo) | Definition of Done (Verification Gate) |
| :---: | :--- | :--- | :---: | :--- |
| **L0** | **Foundation & Branded Shell** | Monorepo (`apps/desktop`, `crates/`, `proto/`); Kali Linux build pipeline; Tauri v2 3-pane layout matching **Overview** screenshot; **Crimson Red Team Dark** + **Obsidian Teal Light** themes + Owl logo auto-switch; `creneld` stub + IPC health check; `.deb` / `.AppImage` smoke build | **1–2 weeks** | Launches on Kali (X11 & Wayland) `< 1s`, `< 100 MB` idle RAM, toggles Dark ↔ Light cleanly, all 3 panes resize & collapse smoothly |
| **L1** | **BYOK Multi-LLM Engine & Vault** | `crenel-vault` (`libsecret` + `vault.enc`); `crenel-llm` (**OpenAI/Codex, Claude, Gemini, DeepSeek, OpenRouter, Custom compat, Ollama**); SSE streaming (`ThoughtDelta`, `TextDelta`, `ToolCall`); `crenel-dlp` redactor; Settings → **Models & API Keys** + **Test Key**; real-time token/cost counter; fallback chain | **2–3 weeks** | Paste keys for Codex/Claude/Gemini/DeepSeek + connect local Ollama → send streaming chats in all 5 → verify zero plaintext keys on disk and secrets masked before cloud send |
| **L2** | **Core Chat, Storage, Memory & Artifacts** | `crenel-storage` (SQLite WAL + FTS5 + `transcript.jsonl`/`transcript_full.jsonl`); Chat Canvas (virtualized, thoughts, Markdown, `@file`, `/` menu, attachments); **Artifacts** panel (Markdown/Mermaid/sandboxed HTML/`Ctrl+F`/PDF export); **Context Compaction** (`/compact` + auto trigger); auto-resume after restart; `ConversationService` local API + CSRF | **2–3 weeks** | Long chat compacts cleanly without losing full transcript; app restart resumes exact thread; agent writes & refreshes a Mermaid/HTML Artifact in Overview |
| **L3** | **Full Overview Bar + Sandbox & Approvals** | **Files** panel (tree, Git badges, Monaco viewer, `Ctrl+P`); **Review** panel (side-by-side diffs, inline comments, **Approval Queue**); **Terminal** panel (`portable-pty` + `xterm.js` multi-tab, `Ctrl+J`); **Browser** panel (managed Chromium CDP sidecar + allowlist + JS policy); `crenel-policy` (`bwrap` Linux sandbox + `Deny>Ask>Allow`); `crenel-audit` SHA-256 chain; **Orchestrator Mode** | **3–4 weeks** | Agent edits code (diff in **Review**), runs sandboxed command (`~/.ssh` blocked, visible in **Terminal**), opens local test page in **Browser**, risky command pauses for approval & logs to verified audit chain |
| **L4** | **Subagents, Split View, Plugins, Skills, Hooks & MCP** | `invoke_subagent` / `send_message` / reactive wakeups + `share` Git worktree isolation + `/swarm`; **Overview → Subagents** & **Background Tasks** live sections; **Split View** (`Ctrl+D`); **Plugins `>`** drawer (`Installed`, `Skills & Rules`, `Custom Agents`, `MCP Servers`); **Rules** (24 KB / 20k budget), progressive **Skills**, `hooks.json`; Stdio + Streamable HTTP **MCP Client**; **Scheduled Tasks** (`CRON_TZ`, disabled-by-default); `/theme` customizer | **3–4 weeks** | Main chat spawns 2 parallel subagents (different models!) visible in Overview; split pane shows both live; external MCP tool works; custom `SKILL.md` + `PreToolUse` hook trigger; disabled cron automation runs only after clicking **Enable** |
| **L5** | **Polish, Packaging & Stage 2 Seam Verification** | Full keyboard shortcuts + Command Palette (`Ctrl+K/P/Shift+P`); **Knowledge Work** layout; **Usage & Budgets** charts + CSV export; Backup/Restore; Error/Offline states + Kali `bwrap`/Wayland diagnostics; signed `.deb`/`.AppImage` release; **Stage 2 Seam Test** (verify a mock external Overview tab + Go gRPC worker attaches cleanly) | **2–3 weeks** | Daily-driver ready on Kali Linux; passes self-test (no plaintext keys, DLP active, `bwrap` blocks secrets, HTML artifacts cannot touch IPC, zero hidden telemetry) |

**Total Stage 1 Estimated Effort (Solo focused build):** **~13–19 weeks** *(MVP daily driver with **L0–L2** usable in just **5–8 weeks**!)*

### Stage 2 Handoff — Turning Crenel Core into Crenel Security (v2.0)
Once **L5** is stable, **nothing in Stage 1 gets rewritten**. You plug in:
1. `services/tool-fabric-go` (Go gRPC worker + Docker/Podman/bwrap egress-filtered runner + Kali native binary discovery).
2. **`Proxy & Repeater`** (Burp-lite Go MITM proxy on `127.0.0.1:8080`, wired straight into the Stage 1 **Browser** Chromium sidecar + new Overview tab).
3. `catalog/` (**200–400 `tool.yaml` manifests**, **domain auto-selection profiles** like *Fintech / Web / API / Cloud / AD / Blue Team*, **security skills & compliance templates**).
4. Migration v2 SQLite tables (`assets`, `findings`, `edges`, `evidence_blobs`, `proxy_messages`, `tool_runs`) + **Attack-Path Graph** & **Security Agent** definitions.

---

## 14. Risks, Traps to Avoid & Locked-In Decisions

### 14.1 Top Engineering Traps & Mitigations

| Risk / Trap | Why It Hurts | Exact Mitigation |
| :--- | :--- | :--- |
| **Provider API drift (OpenAI/Claude/Gemini/DeepSeek)** | Models change thinking/tool fields frequently | Isolate every provider behind `LlmProvider` trait + contract test fixtures per provider + OpenAI-compat fallback |
| **DeepSeek `reasoning_content` loop bug** | Passing old reasoning text back can trigger 400 errors | Strip `reasoning_content` automatically on outbound turns where provider spec forbids it |
| **WebKitGTK lacking CDP on Linux** | Can't build an automated Browser panel directly in Tauri WebView | Use a dedicated managed **Chromium CDP sidecar** from Day 1 |
| **Kali VM / Wayland WebKitGTK flicker** | Blank/glitchy window on certain VM/NVIDIA drivers | Document & auto-detect `WEBKIT_DISABLE_DMABUF_RENDERER=1` wrapper flag in `.desktop` launcher |
| **Runaway API bill from infinite agent loops** | One stuck tool loop can burn `$20+` overnight | Hard `MAX_INVOCATIONS` per turn + per-project/daily `$` cap + live cost badge in composer |
| **Prompt injection escaping via tools/HTML** | Untrusted file/web page triggers malicious command or JS | Non-LLM `Deny > Ask > Allow` + `bwrap` sandbox + sandboxed artifact iframes + untrusted data framing |
| **Trying to build Stage 2 too early** | Never finishes core app | Lock Stage 1 (`L0–L5`) first; only keep clean plugin/MCP/tab seams |

### 14.2 Decisions Already Locked In
- **Brand Name:** `Crenel` (`crenel` CLI / `.crenel/` workspace / `creneld` local daemon)
- **Logo:** Geometric Owl with Crenel Battlement Crown
- **Dark Mode Theme:** **Crimson Red Team** (`#0E080A` · `#F5F0F1` · `#F43F5E`)
- **Light / White Mode Theme:** **Obsidian Teal (Classic)** (`#F8FAFC` · `#0D0E10` · `#0D9488`)
- **Primary OS:** **Kali Linux** first (portable to Ubuntu/Fedora/Arch/Windows/macOS)
- **Desktop Stack:** **Tauri v2 (Rust)** + **React 19 / TypeScript / Tailwind v4** + **SQLite (WAL + FTS5)** + **Chromium CDP sidecar**
- **Stage 1 LLMs:** **OpenAI / Codex**, **Anthropic Claude**, **Google Gemini**, **DeepSeek**, **OpenRouter**, **Custom OpenAI-Compatible**, and **Local Ollama / LM Studio / vLLM** (BYOK — zero vendor lock-in)
- **Stage 2 Expansion:** **Go Tool Fabric** + **Burp-lite `Proxy & Repeater`** + **200–400 Security Tools** + **Domain Profiles (Fintech/Web/Cloud/AD/Blue Team)**

### 14.3 Open Decisions Before Writing First Line of Code (Level 0)
1. **GitHub repo layout:** Build **Crenel Core** directly inside your existing `pavanreddyx7/Crenel` repository (recommended) or a separate repo?
2. **Browser sidecar runtime:** Prefer pure **Rust (`chromiumoxide`)** (zero Node dependency at runtime) or a tiny **Node/Playwright** helper sidecar (slightly easier selector stability)?
3. **Default `MAX_INVOCATIONS` & default daily cost alert:** Confirm sensible defaults (suggested: `50` tool steps/turn, `$5/day` soft warning, `$20/day` hard stop unless raised).
4. **Build L0 directly here (Windows) for Kali pull, or directly inside Kali Linux?** *(Best workflow: scaffold & push from here → compile/test live on Kali Linux!)*
