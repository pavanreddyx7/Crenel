# Detailed Leveled Development Plan (Level 0 → Level 6)

This builds directly on [architecture-plan.md](./architecture-plan.md), adding **exact Antigravity-style Overview bar UX**, **first-class Linux support**, and **multi-purpose agent feature parity**, broken down into **7 shippable engineering levels**.

![Reference Overview Bar](../assets/references/overview-bar-reference.png)

---

## 1. Target Overview Bar & Workspace UX Spec

Replicate the clean, dark, collapsible **Overview** panel from the screenshot, mapping each row to both **general agent features** and **security workflows**:

```text
┌─────────────────────────────┐
│ Overview                  ⋮ │  ← Overflow: Pin, Float, Layout, Filters
├─────────────────────────────┤
│ [±] Review              (3) │  ← Code/patch diffs + HITL Approval Queue
│ [ ] Files                   │  ← Workspace tree + Evidence Vault browser
│ [>_] Terminal           (2) │  ← Multi-tab PTY (bash/zsh/fish) + Scan logs
│ [◎] Browser                 │  ← Live CDP Chromium pane (pre-wired to Proxy)
│ [⇄] Proxy & Repeater   (14) │  ← Burp-lite: HTTP History, Intercept, Raw Req/Res
│ [⛨] Plugins               > │  ← Expandable: Profiles, Tools, Skills, MCP
├─────────────────────────────┤
│ Subagents                 2 │  ← Live collapsible tree (Running / Idle)
│  ● Web & API Agent          │     (click opens its isolated conversation)
│  ○ SAST Auditor             │
├─────────────────────────────┤
│ Background Tasks          1 │  ← Active scans, builds, cron schedules
│  ↻ Nuclei Fintech Pack 42%  │
├─────────────────────────────┤
│ Artifacts                 1 │  ← Live count badge, clickable deliverables
│  ≡ Security Workbench Plan  │  ← Plans, Reports, Graphs, SARIF exports
└─────────────────────────────┘
```

### Exact Behavior of Every Row
| Row | Primary View | Antigravity-Style Features | Security-Specific Features |
| :--- | :--- | :--- | :--- |
| **Review** | Split Diff & Action Queue | Inline accept/reject code edits, file-by-file change list, review comments | **Approval Gate Queue** for `intrusive` / `exploit_verify` commands, finding triage (Confirm / False Positive / Duplicate), remediation patches |
| **Files** | Virtualized Tree + Viewer | Fuzzy find, preview Markdown/code/images/PDFs, Git status badges | Engagement workspace + read-only encrypted **Evidence Vault** + parsed tool outputs |
| **Terminal** | Multi-tab `xterm.js` + PTY | Persistent interactive shell, agent terminal mirroring, copy/search | Dedicated **live scan stream** tab per running Go worker job + Kali/local tool shell |
| **Browser** | Embedded Controlled Browser | Live agent viewport, click/fill/inspect, screenshots, domain allowlist | Pre-routed through built-in **Proxy** with auto-trusted local CA (zero manual cert setup!) |
| **Proxy & Repeater** | Burp-Lite HTTP Workbench | Clean raw + pretty request/response inspector, search/filter | Local **Go MITM Proxy** (`127.0.0.1:8080`): **HTTP History**, **Intercept** (Pause/Forward/Drop), **Repeater** (edit & resend raw request), **Compare/Diff**, **Decoder** (Base64/URL/JWT/Hex), and **Send to Agent** |
| **Plugins `>`** | Expandable Drawer / View | Marketplace + Installed (`Plugins`, `Skills & Rules`, `Custom Agents`, `MCP`) | **Domain Profile Selector** (Fintech / Web / Cloud / AD / Blue Team) + **200–400 Tool Catalog** browser |
| **Subagents** | Live Agent Tree | Status badges (`running`, `waiting`, `idle`, `error`), click to inspect child transcript | Shows each agent's role, model, **risk tier**, token spend, and scoped target |
| **Background Tasks** | Jobs & Schedules List | Live logs, kill/cancel, cron/one-shot scheduled automations | Concurrent Go scan progress, RPS meter, container CPU/RAM usage |
| **Artifacts** | Deliverables List + Reader | Rich Markdown, Mermaid diagrams, HTML interactive widgets, disk auto-refresh, PDF export | Attack-Path Graph, Findings Matrix, PCI-DSS / OWASP Compliance Report, Threat Model |

---

## 1B. Built-In "Proxy & Repeater" Design (Beginner-Friendly Burp-Lite)

A dedicated **Go MITM Proxy** inside `services/tool-fabric-go` powers a clean, beginner-friendly **Proxy & Repeater** tab right inside the Overview bar — no need to jump out to another tool to inspect raw traffic.

```text
┌───────────────────────────────────────────────────────────────────────────┐
│ Proxy & Repeater  [● Proxy ON :8080] [Intercept: OFF] [In-Scope Only ✓]   │
├───────────────────────────────────────────────────────────────────────────┤
│ Sub-tabs:  [HTTP History (14)]  [Intercept]  [Repeater (2)]  [Decoder]    │
├───────────────────────────┬───────────────────────────────────────────────┤
│ Filter: [method|status|q] │  Raw Request              │ Raw Response      │
│ #   Mtd  Host    Path  St │  ─────────────────────    │ ────────────────  │
│ 14  POST api.ex  /pay 200 │  POST /pay HTTP/1.1       │ HTTP/1.1 200 OK   │
│ 13  GET  api.ex  /me  200 │  Host: api.example.local  │ Content-Type: ... │
│ 12  GET  api.ex  /js  200 │  Authorization: Bearer …  │                   │
│                           │  {"amount": 100}          │ {"status":"ok"}   │
│                           │                           │                   │
│                           │ [Raw | Pretty | Headers]  │ [Raw | Pretty|Hex]│
│                           │ [Send to Repeater] [Copy cURL] [Ask Agent ✨] │
└───────────────────────────┴───────────────────────────────────────────────┘
```

### Beginner-Friendly Features Included
| Sub-Tab | What It Does | Why Beginners Love It |
| :--- | :--- | :--- |
| **HTTP History** | Real-time searchable table of all captured HTTP/1.1, HTTP/2 & WebSocket messages (status color badges, method, host, path, length, time, MIME) | Filter in one click by **In-Scope Only**, hide images/CSS/fonts, click any row to see **exact raw request & response** |
| **Raw Inspector** | Split side-by-side pane: **Raw** (exact wire text with `\r\n`), **Pretty** (formatted JSON/XML/HTML/GraphQL), **Headers/Params/Cookies** table, **Hex**, and **Status Highlighting** | Instantly read messy traffic and spot auth headers, cookies, CSRF tokens, JWTs, and API errors |
| **Intercept** | Toggle **Intercept ON/OFF** to pause matching in-scope requests/responses before they leave/return: edit text directly → **Forward**, **Drop**, or **Forward All** | Classic Burp learning flow with a clean **"Why is this paused?"** hint + auto-timeout safety |
| **Repeater** | Right-click any history item → **Send to Repeater**. Opens a multi-tab manual editor: tweak method/headers/body → click **Send** → compare **previous vs. new response diff** | Easiest way to manually test auth, missing fields, IDOR/BOLA, HTTP verbs, and API edge cases |
| **Decoder / Inspector** | Highlight any string (e.g., JWT, Base64, URL-encoded, HTML entity, Hex, timestamp) → instant inline decoded preview (read-only JWT header/payload viewer with expiry check) | Saves constantly switching to external websites or CLI tools |
| **Agent Bridge (`Ask Agent`)** | One-click actions on any captured request: *Explain this endpoint*, *Generate security checklist*, *Check auth/headers*, *Save as Evidence*, *Copy as cURL* | Bridges manual beginner learning with AI agent help—**respecting DLP redaction** (masks secrets/tokens before sending to cloud LLMs!) |

### Go Proxy Backend Architecture (Fast & Safe)
- **Single Local Port (`127.0.0.1:8080`, configurable):** Binds strictly to loopback (`127.0.0.1`) so nobody on the local network can hit your proxy.
- **Auto-Generated Local Root CA:** On first launch, generates a unique per-machine ECDSA Root CA stored in `~/.local/share/secworkbench/ca/` (private key protected `0600`). The built-in **Browser** sidecar trusts this CA automatically; a one-click **"Export CA Cert"** button lets users install it in Firefox/Burp-style external browsers if desired.
- **Hard Scope Hook:** The proxy checks `scope-policy` (Rust). Out-of-scope traffic can be **passed through unlogged** (default) or **blocked**, keeping third-party noise out of History and Evidence.
- **Raw Wire Persistence:** Stores request/response metadata in SQLite (`proxy_messages`) and large bodies (>64 KB) in the local encrypted blob store — handles 50,000+ captured messages with instant UI scrolling.
- **WebSocket Support:** Upgrades and logs individual WS frames (text/binary/direction/timestamp) in the same inspector.
- **External Proxy Chaining (Optional):** Ability to chain upstream through Burp Suite, OWASP ZAP, or mitmproxy (`127.0.0.1:8081`) if a user already runs them side-by-side.

---

## 2. First-Class Kali Linux Development & Support Plan

**Kali Linux (`x86_64` / `arm64`) is your primary dev & target platform**, with clean portability to Ubuntu/Debian, Fedora, Arch, macOS, and Windows.

### Kali Linux Dev Environment Setup (Day 1 Prerequisites)
```bash
# Core build deps for Tauri v2 (WebKitGTK 4.1) + Rust + Linux sandbox + Chromium
sudo apt update && sudo apt install -y \
  build-essential pkg-config curl git libssl-dev \
  libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev \
  librsvg2-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev \
  libsecret-1-dev bubblewrap podman chromium nodejs npm

# Install Rust (rustup), Go, and pnpm
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
sudo apt install -y golang-go
npm install -g pnpm
```
*(If running inside a Kali VM or NVIDIA GPU on Wayland and WebKitGTK flickers, launch dev mode with `WEBKIT_DISABLE_DMABUF_RENDERER=1 pnpm tauri dev`.)*

### Platform Subsystem Choices

| Subsystem | Linux Engineering Choice | Why / Gotcha Avoided |
| :--- | :--- | :--- |
| **Desktop Shell** | **Tauri v2** (WebKitGTK 4.1 on Linux) | ~30–60 MB RAM, fast native startup, great Wayland & X11 support (`WEBKIT_DISABLE_DMABUF_RENDERER=1` fallback flag for buggy NVIDIA/Wayland drivers). |
| **Embedded Browser Panel** | **Sidecar Chromium + CDP** (Playwright/chromiumoxide) rendered via screencast canvas or dedicated native tab | **Critical catch:** Tauri's Linux WebKitGTK cannot provide Chrome DevTools Protocol automation or Burp-style proxy inspection. Running a dedicated **Chromium CDP sidecar** gives identical browser-agent behavior on Linux, Windows, and macOS. |
| **Interactive Terminal** | Rust `portable-pty` + `xterm.js` | Native support for `bash`, `zsh`, `fish`, `sh`, `tmux`, truecolor, Nerd Fonts, resize signals (`SIGWINCH`), and zero Electron node-pty ABI headaches. |
| **Sandboxing (No Docker Required Option)** | **Tiered:** (1) `bubblewrap` (`bwrap`) + Linux namespaces + `cgroups v2` + `seccomp-bpf`, (2) **Rootless Podman**, (3) **Docker**, (4) optional **Firecracker MicroVM** | Many Linux/Kali users don't want a heavy root Docker daemon. Supporting `bwrap` + rootless Podman gives native speed and strong isolation. |
| **Network Scope Enforcement** | **Go local egress proxy** (`HTTP/SOCKS5/DNS`) + optional Linux **nftables / network namespace** | Drops packets to any IP/domain outside `scope.yaml` before they leave the machine. |
| **Native Kali / Parrot Tool Discovery** | Auto-scanner on startup (`PATH` probe + version parser) | If the user already runs **Kali Linux** with 200+ tools preinstalled, map them straight into the Tool Registry without re-downloading gigabytes of container images! |
| **Secret Vault** | **Freedesktop Secret Service** (`libsecret` — GNOME Keyring / KWallet) + **Argon2id + AES-256-GCM** encrypted file fallback | Works on full desktops (GNOME/KDE) *and* minimal window managers (i3/Hyprland/Sway) without a keyring daemon. |
| **XDG Standard Paths** | `~/.config/secworkbench/`, `~/.local/share/secworkbench/`, `~/.cache/secworkbench/` | Clean Linux filesystem hygiene (respects `$XDG_CONFIG_HOME`, `$XDG_DATA_HOME`). |
| **Packages & Auto-Update** | `.deb` (Ubuntu/Debian/Kali), `.rpm` (Fedora), `.AppImage` (universal), `PKGBUILD` (Arch/AUR), plus signed Tauri updater | Build all artifacts in GitHub Actions on Ubuntu runners (`x86_64` + `arm64`). |

---

## 3. Detailed Leveled Development Plan (Level 0 → Level 6)

```mermaid
flowchart LR
    L0["L0: Foundation & Shell"] --> L1["L1: Core Agent + Overview Bar"]
    L1 --> L2["L2: Terminal, Files, Review & Browser"]
    L2 --> L3["L3: Go Tool Fabric + Scope Sandbox"]
    L3 --> L4["L4: Multi-Agent + Plugins + Skills"]
    L4 --> L5["L5: Auto-Profiles + 200-400 Tools"]
    L5 --> L6["L6: Linux Hardening, Blue Team & Scale"]
```

---

### Level 0 — Monorepo, Toolchain & Cross-Platform Linux Shell
**Goal:** A clean, building desktop shell on **Linux (Ubuntu + Kali)** with typed Rust ↔ Go ↔ React IPC, CI builds, and zero UI lag.

- **Repo & Build Setup**
  - Initialize monorepo: `apps/desktop` (Tauri v2 + React 19 + TypeScript + Tailwind v2/v4 + Vite), `crates/` (Rust workspace), `services/tool-fabric-go/` (Go module), `proto/` (Protobuf + `buf`).
  - Set up `buf` codegen generating Rust (`tonic`/`prost`), Go (`connect-go`), and TypeScript client types from one `.proto` source of truth.
- **Desktop Window Skeleton**
  - Implement 3-pane layout matching Antigravity: **Left Sidebar** (New Chat, Projects/Engagements, Scheduled Tasks, Plugins, Settings) | **Center Chat Canvas** | **Right Collapsible Overview Bar** (empty slots for `Review`, `Files`, `Terminal`, `Browser`, `Plugins`, `Artifacts`).
  - Dark theme design tokens matching the screenshot (`#0f0f10` surface, `#1c1c1e` card/border, subtle hairline dividers, crisp badge pills, keyboard shortcuts `Ctrl+B`, `Ctrl+Shift+O`, `Ctrl+K`).
- **Kali Linux–First Baseline (Level 0 Primary Dev Target)**
  - Run the Day-1 `apt install` toolchain on Kali Linux (Rolling), verify `cargo`, `go`, `pnpm`, `bwrap`, `podman`, and `chromium` versions.
  - Test both Kali default **Xfce (X11)** and **GNOME/KDE (Wayland)** sessions (`WEBKIT_DISABLE_DMABUF_RENDERER=1` fallback handled gracefully in wrapper script).
  - XDG directory resolver (`~/.config/secworkbench`, `~/.local/share/secworkbench`, `~/.cache/secworkbench`).
  - Single-instance lock, system tray icon, native notifications (`notify-rust`), and `.deb` (Kali/Debian/Ubuntu) + `.AppImage` GitHub Actions CI pipeline.
- **Definition of Done (Gate):** App launches on Linux (X11 + Wayland) in `< 1s`, uses `< 80 MB` idle RAM, opens/collapses all 3 panes smoothly, and Rust daemon ↔ Go worker ↔ UI complete a typed `Ping/StreamEvents` health check.

---

### Level 1 — Single-Agent Core, BYOK Multi-LLM Router & Artifacts
**Goal:** A genuinely useful single-agent desktop chat app with **all LLM API keys**, **local persistence**, **5-layer memory basics**, and live **Artifacts** in the Overview Bar.

- **Rust `vault-crypto` Crate**
  - OS Keychain integration (`keyring`: Secret Service on Linux, Credential Manager on Windows, Keychain on macOS) + encrypted `vault.enc` fallback.
- **Rust `llm-router` Crate**
  - Unified `LlmProvider` trait with streaming text, reasoning/thought deltas, and normalized tool calls.
  - Native adapters: **Anthropic, OpenAI, Google Gemini, Azure OpenAI, AWS Bedrock, Vertex AI**.
  - Universal **OpenAI-compatible** adapter (OpenRouter, DeepSeek, Groq, Together, Mistral, xAI, LiteLLM, **Ollama, LM Studio, vLLM**).
  - **Pre-LLM DLP redactor** (regex + entropy scanner masking API keys, JWTs, private keys, PANs before cloud egress) + per-project **"Local-Only Mode"** toggle.
  - Token/cost counter + fallback chain (`primary → secondary → local`).
- **Rust `memory-graph` & Storage**
  - SQLite (WAL mode + FTS5) for `projects`, `conversations`, `messages`, `artifacts`, `llm_usage`.
  - Append-only `transcript.jsonl` + `transcript_full.jsonl` per conversation.
  - Automatic context compaction (`/compact` + threshold trigger).
  - Local Connect-RPC / HTTP+JSON control API (`ConversationService` with random CSRF token) mirroring Antigravity's automation API.
- **Frontend Features**
  - Streaming Chat Canvas with Markdown, syntax highlighting, collapsible reasoning blocks, `@` file mentions, `/` slash commands, drag-and-drop file/image attachments.
  - Live **Overview → Artifacts** section with count badge (`Artifacts 1`), slide-over/split Markdown + Mermaid viewer, auto-refresh on file change, and PDF/HTML export.
  - Settings page: Model selector, API key manager (BYOK), Global vs. Project permission overrides, Appearance, Privacy mode.
- **Definition of Done (Gate):** User can plug in Gemini + OpenAI + Anthropic + local Ollama keys, chat with streaming + tool calls, create/view/export a Markdown Artifact from the Overview Bar, restart the app with full history intact, and verify zero plaintext API keys on disk.

---

### Level 2 — Interactive Overview Bar: Files, Terminal, Review, Browser & Proxy (Burp-Lite)
**Goal:** Every single primary row in the screenshot's **Overview** bar (`Review`, `Files`, `Terminal`, `Browser`, `Proxy & Repeater`, `Artifacts`) is fully live and wired to the agent on Kali Linux.

- **`Files` Panel**
  - Fast Rust directory walker (`ignore` crate, respects `.gitignore`), file watcher (`notify` crate), virtualized tree view, Monaco/CodeMirror read/edit viewer, image/PDF preview, and **Git status** indicators.
  - Separate read-only tab for the **Evidence Vault** (encrypted SHA-256 blobs).
- **`Terminal` Panel**
  - Rust `portable-pty` backend supporting multiple concurrent shell sessions (`bash`/`zsh`/`fish` on Linux, PowerShell on Windows).
  - Frontend `xterm.js` with WebGL renderer, search, split panes, copy/paste, and **agent-mirrored command output tabs**.
  - Streaming ANSI log tail viewer for background tasks.
- **`Review` Panel (Dual Mode: Code Diffs + Approval Queue)**
  - Git/file unified & side-by-side diff viewer with inline **Accept / Reject / Revert** per hunk and inline commenting back to the agent.
  - **HITL Approval Queue**: pauses risky tool commands (`intrusive` / `exploit_verify` / non-sandboxed commands), showing exact command, target, risk tier, and `Approve Once / Deny / Always Allow in Scope` controls.
- **`Browser` Panel (True Cross-Platform + Kali Linux)**
  - Spawn a managed **Chromium / Playwright CDP sidecar** (works identically on Kali Linux X11/Wayland, macOS, Windows), **automatically launched with `--proxy-server=http://127.0.0.1:8080`** and our local Root CA pre-trusted.
  - Stream live viewport into the Overview `Browser` tab with interactive mouse/keyboard forwarding, URL bar, screenshot capture, console/network log panel.
  - Expose browser agent tools (`navigate`, `click`, `type`, `screenshot`, `capture_har`, `get_dom`) to a dedicated **Browser Subagent**.
- **`Proxy & Repeater` Panel (Burp-Lite Manual HTTP Workbench)**
  - **Go MITM Proxy** (`services/tool-fabric-go/proxy`): loopback-only `127.0.0.1:8080`, auto-generated local ECDSA Root CA (`0600`), HTTP/1.1 + HTTP/2 + WebSocket capture, optional upstream proxy chain (Burp/ZAP/mitmproxy), scope-aware logging.
  - **SQLite + Encrypted Blob Storage:** `proxy_messages` table with instant FTS/host/status/MIME filtering and >64 KB body offloading.
  - **Overview UI Sub-tabs:**
    - `HTTP History`: live streaming table + split **Raw / Pretty / Headers / Hex** Request & Response inspector.
    - `Intercept`: toggle pause → edit raw request/response → Forward / Drop / Forward All.
    - `Repeater`: multi-tab manual request editor + send + **side-by-side response diff** (previous vs. latest).
    - `Decoder`: quick inline Base64 / URL / HTML / Hex / JWT (header/payload/expiry) decoder.
    - `Ask Agent` bridge: sends selected request (after **DLP secret redaction**) to the active agent for explanation, header/auth review, or evidence saving; plus `Copy as cURL`.
- **Definition of Done (Gate):** On Kali Linux, open a local lab app (e.g., OWASP Juice Shop in Docker/Podman) inside **Browser** → traffic appears live in **Proxy & Repeater** with raw req/res (no manual cert install!) → pause & modify one request in **Intercept** → send another to **Repeater** and diff two responses → click **Ask Agent** to explain the endpoint (with `Authorization` redacted for cloud LLMs) → edit code in **Review** and run commands in **Terminal**.

---

### Level 3 — Go Tool Execution Fabric, Scope Gatekeeper & Linux Sandboxing
**Goal:** Safe, fast, parallel execution of security tools with **hard non-LLM scope enforcement** and **unified Finding normalization**.

- **Rust `scope-policy` & `audit-log` Crates**
  - Signed `scope.yaml` schema: allowed CIDRs/domains/URLs/repos/cloud accounts, excluded paths (e.g. `/payments/live-charge`), time windows, max RPS, allowed risk tiers.
  - Every tool request MUST pass `scope-policy` in Rust before reaching Go.
  - Immutable **SHA-256 hash-chained audit log** capturing every prompt, command, target, operator approval, and output digest.
- **Go Tool Execution Fabric (`services/tool-fabric-go`)**
  - Concurrent worker pool (goroutines) with per-target token-bucket rate limiter, cancellation, retries, timeouts, and live progress streaming back to Rust/UI.
  - **Tiered Isolation Runner:**
    - Linux native: `bubblewrap` (`bwrap`) + `cgroups v2` CPU/RAM limits + `seccomp-bpf`.
    - Containerized: **Rootless Podman** or **Docker** (ephemeral containers, read-only rootfs, dropped Linux caps).
    - **Local Egress Proxy** (HTTP/SOCKS5/DNS in Go) enforcing `scope.yaml` so tools cannot contact out-of-scope hosts even under SSRF/redirect/prompt injection.
  - **Local Kali/Host Tool Detector:** Discovers already-installed Linux binaries, verifies versions, and offers one-click fallback to containers.
- **Declarative Tool Manifest + Unified Normalization**
  - Freeze `tool.yaml` manifest spec and **unified data schema** (`Asset`, `Service`, `Endpoint`, `Identity`, `Finding`, `Evidence`).
  - Build Go/WASM parsers for **JSON, JSONL, XML, and SARIF v2.1.0** + SHA-256 fingerprint deduplication + CVSS v3.1/v4.0 calculator.
  - Ship **First Vertical Slice: 15 Core Tools** across Recon, Web, API, SAST, Secrets, and Cloud.
- **Definition of Done (Gate):** Running a scan against an authorized local target (e.g., OWASP Juice Shop / crAPI) stores normalized deduplicated Findings in SQLite, blocks an intentionally out-of-scope target inside the Go egress proxy (proving enforcement works outside the LLM), logs every action in the hash-chained audit log, and streams progress to **Background Tasks** in the Overview Bar.

---

### Level 4 — Multi-Purpose Agents, Plugins, Skills, Rules & Hooks
**Goal:** Full Antigravity-grade **agent ecosystem**—parallel specialized agents, expandable **Plugins `>`** panel, progressive-disclosure **Skills**, hierarchical **Rules**, **Hooks**, **MCP**, and **Scheduled Tasks**.

- **Multi-Agent Orchestrator (`crates/core-engine`)**
  - Subagent lifecycle: `invoke_subagent`, `send_message`, `list`, `kill`, **reactive wakeups** (no polling), parent/child tree, and workspace modes (`inherit`, `share` git worktree, `branch` clone).
  - Live **Subagents** section in the Overview Bar (click any agent to open its isolated transcript without polluting the main chat).
  - Built-in specialized agent definitions (declarative YAML/TOML so users can create custom agents too!):
    1. **Orchestrator / Engagement Lead**
    2. **Recon & ASM Agent**
    3. **Web & API Agent**
    4. **Business Logic & Fintech Agent**
    5. **SAST / SCA / Secrets Agent**
    6. **Cloud / IaC / K8s Agent**
    7. **Exploit Verification Agent** (always HITL)
    8. **Defensive / Blue Team & Hardening Agent**
    9. **Triage & Attack-Chain Correlation Agent**
    10. **Report & Compliance Agent**
    11. **Browser Automation Agent**
- **Expandable `Plugins >` Drawer in Overview Bar**
  - Tabs: **Marketplace**, **Installed**, **Skills & Rules**, **Custom Agents**, **MCP Servers**, **Tool Catalog**.
  - Support **Ed25519 signature verification** + **WASM (`wasmtime`)** sandboxed parser/hook plugins + explicit permission prompts.
  - Full **MCP client** (stdio + Streamable HTTP/SSE) with per-tool risk tagging and prompt-injection defense (untrusted MCP output wrapped as data).
- **Rules, Skills & Hooks Engine**
  - Hierarchical discovery (`.secapp/` walking up to repo root → Profile → Global `~/.config/secworkbench/`).
  - Progressive disclosure for `SKILL.md` (inject name+description only until activated).
  - Context budgets (24 KB per rule file, 20k-token aggregate rules budget, path deduplication).
  - Deterministic hooks: `PreToolExecute`, `PostToolOutput`, `PreLLMEgress`, `OnFindingCreated`.
- **Scheduled Tasks**
  - Built-in cron & one-shot timer scheduler for recurring ASM diffs, dependency/CVE scans, compliance drift checks, and automated notifications.
- **Definition of Done (Gate):** User triggers an engagement → Lead spawns 3 parallel subagents (Recon, API, SAST) visible live in Overview → Subagents share zero raw-log clutter with main chat → Findings flow into unified DB → User adds a custom `SKILL.md` and an MCP server from `Plugins >` and sees them activate immediately.

---

### Level 5 — Auto-Selection Profiles, Asset Graph & Scaling to 200–400 Tools
**Goal:** One-click **domain auto-selection** (Fintech, Web App, API, Cloud, AD, Mobile, AI/LLM, Blue Team), **3-tier dynamic tool router**, **interactive Asset/Attack-Path Graph**, and scaling the catalog from 15 → **200–400 tools**.

- **3-Tier Dynamic Tool Router**
  - Tier 1: Compact category index.
  - Tier 2: Rust BM25 + `sqlite-vec` semantic + profile + risk-tier filter.
  - Tier 3: Top **8–20 tool schemas** injected per turn + `search_tools` meta-tool.
  - Benchmark suite verifying >90% tool-selection accuracy at 300+ tools while keeping prompt overhead low.
- **Auto-Selection Profile Engine**
  - Passive target/repo fingerprinter (OpenAPI, headers, JS bundles, `package.json`/`pom.xml`/`go.mod`/Terraform, APK/IPA) → suggests profile with confidence score + user confirmation card.
  - Complete profile packs:
    - **Fintech / Banking** (PCI-DSS v4, ASVS L2/L3, API Top 10, idempotency/race/ledger skills, low-RPS & no-destructive guardrails)
    - **SaaS Web App**, **API-First**, **Cloud & K8s**, **Enterprise AD / Internal**, **Mobile (Android/iOS)**, **AI/LLM Security**, **Web3 / Smart Contracts**, **Blue Team / IR & Hardening**, **Full Purple Team**
- **Asset & Attack-Path Knowledge Graph**
  - Graph tables (`assets`, `services`, `endpoints`, `identities`, `findings`, `edges`) in SQLite + interactive **`React Flow` graph view** inside Artifacts/Auxiliary pane showing multi-step attack paths (*Exposed Endpoint → Weak JWT → Admin API → Sensitive Data*).
- **Catalog Expansion (15 → 200–400 Tools in Batches)**
  - Batch A (→ 80): Recon, Web, API, Fintech logic helpers.
  - Batch B (→ 160): SAST, SCA, Secrets, Supply Chain, Cloud/IaC/K8s.
  - Batch C (→ 260): Network, AD/Identity, Mobile, Binary/Fuzzing.
  - Batch D (→ 400): AI/LLM Red Team, Web3, IoT/Firmware, DFIR, Sigma/YARA, CIS Hardening, Purple Team validation.
  - Automated CI **manifest linter + parser contract tests** (sample fixture per tool) so all 400 integrations stay reliable.
- **Compliance & Executive Report Engine**
  - One-click artifacts: Executive Summary, Technical PoC Report, Remediation Diff Pack, SARIF v2.1.0, CSV/JSON, and compliance crosswalk (OWASP Top 10 / ASVS / API / LLM, PCI-DSS v4, SOC 2, ISO 27001, CIS, MITRE ATT&CK & D3FEND).
- **Definition of Done (Gate):** Pointing the app at a sample Fintech demo app auto-suggests the **Fintech** profile, selects ~50 relevant tools out of 300+ cleanly, maps an attack path across auth/API/logic findings, proposes code fixes in **Review**, and exports a PCI-DSS/ASVS report artifact.

---

### Level 6 — Enterprise Scale, Hardening & Ecosystem Polish
**Goal:** Production-ready security posture, team collaboration, distribution, and self-red-teaming.

- **Self-Security Red Team Audit**
  - Test the platform itself against: indirect prompt injection (malicious HTTP header/repo README trying to hijack agents), scope bypass/DNS rebinding, container escape, plugin privilege escalation, vault/key leakage, and XSS in Artifact HTML widgets (sandboxed iframes + strict CSP).
- **Optional Team Server Mode**
  - Swappable storage adapter: **PostgreSQL + `pgvector`** + S3/MinIO encrypted evidence storage, RBAC (Admin / Lead / Tester / Read-Only Viewer), SSO (OIDC/SAML), centralized signed audit logs.
- **Ultra-Isolation Option**
  - **Firecracker MicroVM** backend on Linux KVM for running untrusted exploit PoCs or hostile malware/DFIR samples safely.
- **Distribution & Ecosystem**
  - Signed Linux packages (`.deb`, `.rpm`, `.AppImage`, AUR `PKGBUILD`), macOS notarized `.dmg`, Windows signed `.msi`/`.exe`.
  - Headless **CLI companion** (`secctl`) sharing the same Rust engine for CI/CD pipelines.
  - Plugin/Skill SDK templates + docs so users can author and sign new tools, profiles, and custom agents in minutes.
- **Definition of Done (Gate):** Passes internal prompt-injection & egress-bypass test suite with 0 escapes, installs cleanly on fresh Ubuntu/Fedora/Kali machines, handles 10k+ findings with sub-200ms UI filtering, and passes automated end-to-end regression suite.

---

## 4. Recommended Build Order Summary

| Level | Primary Focus | Rough Effort (Solo / Small Team 2–3) |
| :--- | :--- | :--- |
| **L0** | Monorepo + Linux Tauri v2 shell + Protobuf IPC | 1–2 weeks / 1 week |
| **L1** | Rust Core + Universal BYOK LLM Router + Artifacts + Transcripts | 3–4 weeks / 2 weeks |
| **L2** | Full Overview Bar (`Files`, `Terminal`, `Review`, `Browser`, **`Proxy & Repeater` Burp-lite**) | 5–7 weeks / 3–4 weeks |
| **L3** | Go Tool Fabric + Scope/Egress Firewall + Linux Sandboxes + 15 Tools | 4–6 weeks / 2–3 weeks |
| **L4** | Multi-Agents + `Plugins >` + Skills/Rules/Hooks + MCP + Cron | 4–6 weeks / 2–3 weeks |
| **L5** | Auto-Profiles + Asset Graph + 3-Tier Router + 200–400 Tool Catalog | 8–12 weeks / 4–6 weeks |
| **L6** | Self-Red-Team + Team Server/RBAC + MicroVMs + Signed Releases | 6–10 weeks / 3–5 weeks |

> [!TIP]
> **Smartest Starting Move:** Build **L0 → L1 → L2 → L3** first with **15 killer tools** (plus Kali Linux native binary detection). That already gives you a fast, daily-usable Linux desktop workbench with the exact **Overview** bar and multi-LLM support—before scaling out the 200–400 tool catalog in **L5**.
