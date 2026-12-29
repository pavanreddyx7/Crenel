# Google Antigravity Desktop App — Deep Research Report

> **Scope:** This report covers the **Google Antigravity Desktop App** (formerly called *Antigravity 2.0*). Features that belong only to the **CLI (`agy`)**, **standalone Antigravity IDE**, **IDE extensions**, **Web UI**, or **Mobile app** are separated clearly and marked as non-desktop where mentioned.
>
> **Research Date:** December 2026 (covering public docs and bundled official docs up to the `v2.43.x` desktop rollout).

## How Claims Are Labeled

| Label | Meaning |
| :--- | :--- |
| **CONFIRMED** | Directly stated in official Google Antigravity public documentation (`antigravity.google/docs/*`), official bundled reference docs inside this Antigravity installation, or official Google/DeepMind pages — always paired with a source link or local reference path. |
| **INFERRED** | Logically reasoned from observed behavior, API contracts, or standard architecture — always paired with the reason why. |
| **UNKNOWN** | Not publicly documented or could not be verified from authoritative sources; not guessed or invented. |

---

## 1. Overview

### 1.1 Purpose & Target Users

| Topic | Details | Label & Source |
| :--- | :--- | :--- |
| **What the Desktop App is** | A standalone, agent-first desktop application (built with **Electron**, separate from the VS Code-based Antigravity IDE) that lets you launch, watch, and coordinate AI agents across projects on your machine or remote hosts. | **CONFIRMED** — [Antigravity App Docs](https://antigravity.google/docs/features/), bundled `app.md` |
| **Core purpose** | Move beyond single-file autocomplete into multi-step task execution: planning, reading/editing files, running sandboxed commands, driving a browser, managing subagents, generating reviewable artifacts, and running scheduled automations. | **CONFIRMED** — [Antigravity Docs](https://antigravity.google/docs/features/), bundled `app.md` |
| **Primary users** | (1) Software engineers working across repos and Git worktrees; (2) knowledge workers doing research, documents, and reporting (via the dedicated *Knowledge Work* layout); (3) teams/enterprises using Workspace, Cloud PAYG, or Gemini Enterprise. | **CONFIRMED** — [Settings Docs](https://antigravity.google/docs/settings/), [Workspace Docs](https://antigravity.google/docs/workspace.md) |
| **Relationship to other surfaces** | Antigravity shares one underlying agent engine across **Desktop App**, **CLI (`agy`)**, **Standalone IDE**, **IDE Extensions** (VS Code, JetBrains, Android Studio, Visual Studio, Zed, Xcode, Eclipse), **Web (`antigravity.google` / `agy --hub`)**, **Mobile (Android/iOS)**, and **Python SDK**. Standalone IDE does *not* support Google Workspace/Enterprise accounts; the Desktop App does. | **CONFIRMED** — [Antigravity Docs](https://antigravity.google/docs/features/), bundled `ide.md`, `plans-and-billing.md` |
| **Current Desktop version series** | Recent releases cited in the changelog span `v2.33.0` (SSH hosts, PR pills) through `v2.34.0` (Gemini 4 Neon, MCP Apps), `v2.35.x` (auto-resume, Conversation Management API, unlimited local history), and `v2.43.x` (mobile launch alignment). | **CONFIRMED** — [Changelog](https://antigravity.google/docs/changelog.md) |

### 1.2 Supported Desktop Platforms & Packages

| Platform | Architecture / Installer | System Requirements | Auto-Update | Label & Source |
| :--- | :--- | :--- | :--- | :--- |
| **macOS** | Apple Silicon (`.dmg`), Intel (`.dmg`) | macOS 13 (Ventura) or later (some build notes list macOS 12 minimum) | Built-in app auto-check | **CONFIRMED** — [Releases](https://antigravity.google), bundled `app.md` |
| **Windows** | `x64` (`.exe`), `ARM64` (`.exe`) | Windows 10 or later (64-bit) | Built-in app auto-check | **CONFIRMED** — [Releases](https://antigravity.google) |
| **Linux** | `.deb` (Debian/Ubuntu/APT), `.AppImage`, `.tar.gz` (`x64` and `ARM64`) | `glibc >= 2.28`, `glibcxx >= 3.4.25` (e.g., Ubuntu 20+, Debian 10+, Fedora 36+, RHEL 8+) | `.deb`/APT and `.AppImage` auto-update; `.tar.gz` is manual | **CONFIRMED** — [Releases](https://antigravity.google) |
| **Exact RAM / Disk minimum** | Not published as a strict number in the fetched docs snippets. | — | — | **UNKNOWN** |
| **Desktop UI framework** | **Electron** (Chromium + Node.js) with HTML/CSS/TypeScript web UI; bundled compiled native backend binary/language server. | — | — | **CONFIRMED** (Electron + compiled binary) — bundled `app.md`, `sdk.md`; **UNKNOWN** (exact frontend UI library and backend binary source language are not officially published) |

### 1.3 Plans, Pricing & Usage Limits

Personal Google Accounts use **Google One / Google AI** plans; work accounts use **Google Workspace / Team / Google Cloud** billing. The two systems do **not** mix.

| Account / Plan | Who It Is For | Price (USD, public docs) | Quota & Reset Model | Key Model Access | Overages / BYOK | Label & Source |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Free** | Personal `@gmail.com` | `$0 / mo` | Weekly baseline quota (no 5-hour refresh) | Core Gemini models (`Hydrogen`, `Helium`) | No Google One overages; personal Gemini API key (BYOK) allowed for local chats | **CONFIRMED** — [Plans](https://antigravity.google/docs/plans.md), bundled `plans-and-billing.md` |
| **Google AI Plus** | Personal Google Account | Varies by region (~Google One lower tier; exact Antigravity card price not verified) | Weekly baseline quota (no 5-hour refresh) | Core Gemini models (`Hydrogen`, `Helium`) | No Google One overages; BYOK allowed | **CONFIRMED** (quota rules) — bundled `plans-and-billing.md`; **UNKNOWN** (exact current US price across regions) |
| **Google AI Pro** | Personal Google Account | `$19.99 / mo` *(standard paid; trial has lower limits)* | **5-hour rolling refresh** up to a **weekly cap** | `Neon`, `Carbon`, `Helium`, `Hydrogen`, `Orchestrator`, plus paid third-party partner models *(trial excluded from Neon & some tiers)* | Optional **Google One AI credit overages** toggle; BYOK allowed | **CONFIRMED** — [Plans](https://antigravity.google/docs/plans.md), bundled `plans-and-billing.md` |
| **Google AI Ultra** | Heavy individual users | From `$99.99 / mo` (higher tier up to `$199.99 / mo` cited) | Highest **5-hour** & **weekly** limits | Full Gemini frontier + Orchestrator + third-party partner models | Optional Google One AI credit overages; BYOK allowed | **CONFIRMED** — [Plans](https://antigravity.google/docs/plans.md) *(exact tier multipliers vary over time — verify live)* |
| **Antigravity Starter Quota** | Unlicensed Google Workspace accounts | `$0` (included unless admin disables) | Limited starter quota (no consumer AI credits) | Core Gemini (`Hydrogen`) | None; requires admin upgrade or PAYG | **CONFIRMED** — [Workspace Docs](https://antigravity.google/docs/workspace.md), bundled `plans-and-billing.md` |
| **Team Standard** *(Gemini for business)* | Workspace teams (1–200 seats) | Per-seat (exact current price not verified live; third-party sources cite ~$20–$30/seat) | Per-seat baseline (~1× AI Pro), **not pooled**, shared across Gemini for business + Antigravity; **no 5h/weekly consumer resets** | Gemini models; third-party models require org PAYG AI credits (non-Starter editions) | Org **prepaid AI credits** via Gemini Admin Console; **no BYOK** | **CONFIRMED** (quota & rules) — bundled `plans-and-billing.md`; **UNKNOWN** (exact current list price) |
| **Team Premium** *(Gemini for business)* | Workspace teams (1–200 seats) | Per-seat (exact price not verified live) | Per-seat baseline (**5× Team Standard**), not pooled; no 5h/weekly consumer resets | Gemini models; third-party models require org PAYG AI credits | Org prepaid AI credits; **no BYOK** | **CONFIRMED** — bundled `plans-and-billing.md`; **UNKNOWN** (exact current list price) |
| **Workspace Pay-As-You-Go (PAYG)** | Self-serve Workspace orgs (1+ seats) | Per-token API pricing | No included baseline quota | Gemini + third-party (non-Starter editions only, if admin enables) | Prepaid AI credits & spending limits in `gemini.admin.google.com`; **no BYOK** | **CONFIRMED** — [Workspace Docs](https://antigravity.google/docs/workspace.md), bundled `plans-and-billing.md` |
| **Google Cloud Project PAYG** | Developers using own GCP project | Per-token Cloud Billing (Vertex AI API) | No included quota | Gemini + Model Garden third-party models enabled on that project | Billed to GCP Billing; telemetry off | **CONFIRMED** — [PAYG Docs](https://antigravity.google/docs/pay-as-you-go.md), bundled `plans-and-billing.md` |
| **Gemini Enterprise** | Large enterprise deployments | Enterprise seat licenses / PAYG edition | Pooled seat quotas + API-priced overages | Admin-controlled | Centralized enterprise billing & policies | **CONFIRMED** — [Enterprise Docs](https://antigravity.google/docs/enterprise.md), bundled `plans-and-billing.md` |

*How quota is counted:* Quotas measure **actual agent work done** (multi-file refactors, long tool loops, deep reasoning consume much more than simple Q&A), not a flat message count. **CONFIRMED** — [Plans](https://antigravity.google/docs/plans.md). Exact numeric token/request caps per tier are not publicly published. **UNKNOWN**.

---

## 2. Features (Desktop App Only)

### 2.1 Desktop App Feature Table

Every row below describes a **Desktop App** capability. Surface-only features (CLI, IDE, Mobile, Web) are listed separately in Section 2.2 so they are never mixed up.

| Feature | What It Does | How the User Opens It | How It Behaves | Label & Source |
| :--- | :--- | :--- | :--- | :--- |
| **Projects & Workspaces** | Groups conversations, settings overrides, and files around a folder/repository. | Left sidebar → **Projects** (add/switch project) | Project-level settings override global defaults; supports isolated Git worktrees for parallel tasks. | **CONFIRMED** — bundled `app.md`, [Features](https://antigravity.google/docs/features/) |
| **Chat Canvas & Conversations** | Main thread where you prompt the agent, view reasoning/steps, and review tool outputs. | **New Conversation** in left sidebar, or `Ctrl/Cmd+K` search | Streams thoughts, tool calls, diffs, and responses live. Auto-resumes active chats after app restarts/updates (`v2.35+`). Unlimited local history by default (`v2.35+`). | **CONFIRMED** — bundled `app.md`, [Changelog](https://antigravity.google/docs/changelog.md) |
| **`@` Mentions** | Attaches targeted context directly into a prompt. | Type `@` inside the composer | Opens categorized picker: files/folders, previous conversations, terminal sessions, rules, and MCP servers/tools. | **CONFIRMED** — bundled `app.md`, [Features](https://antigravity.google/docs/features/) |
| **Slash Commands (`/`)** | Triggers built-in workflows, planning, or specialized agents. | Type `/` in the composer | Shows autocomplete menu with descriptions (e.g., `/plan`, `/compact`, `/goal`, `/schedule`, `/automation`, `/browser`, `/theme`, `/swarm`, `/grill-me`, `/learn`, `/boost`). | **CONFIRMED** — bundled `app.md`, bundled skills, [Changelog](https://antigravity.google/docs/changelog.md) |
| **Media & File Uploads** | Shares screenshots, images, docs, audio, or video with the agent. | Drag-and-drop or paste into the composer | Saved and included as multimodal context for that message. | **CONFIRMED** — bundled `app.md` |
| **Voice Mode (Gemini Live)** | Real-time two-way spoken conversation with the agent. | Click the Voice Mode control in an empty message box | Lets you talk naturally, interrupt mid-sentence, steer tasks on the fly, and give voice approvals for non-destructive actions. | **CONFIRMED** — [Features](https://antigravity.google/docs/features/) |
| **Model & Thinking Selector** | Switches active model and reasoning depth (`Low`, `Medium`, `High`, `Extra`/`xhigh`). | `Cmd/Ctrl+/` or model dropdown in composer | Also offers **Orchestrator** (pairs planner + faster executor) and **View Usage** link. Eligibility depends on plan/admin rules. | **CONFIRMED** — [Models](https://antigravity.google/docs/models.md), bundled `SKILL.md` |
| **Dual Interface Layouts** | Adapts the UI between technical and non-technical work. | **Settings > General > Interface Layout** | **Software Engineering** shows diffs, worktrees, terminals, subagents. **Knowledge Work** hides heavy coding rows to highlight docs, artifacts, uploads, and links. | **CONFIRMED** — [Settings](https://antigravity.google/docs/settings/), [Features](https://antigravity.google/docs/features/) |
| **Overview Panel (Auxiliary Pane)** | Right-hand control hub aggregating everything the agent produces or uses. | Top-right Overview toggle, or `Cmd+Option+O` (macOS) / `Ctrl+Alt+O` (Win/Linux) | Shows quick rows: **Review**, **Files**, **Terminal**, **Browser**, **Plugins `>`**, plus dynamic sections (**Artifacts** with count badge, **Pull Requests**, **Subagents**, **Background Tasks**). | **CONFIRMED** — [Features](https://antigravity.google/docs/features/), bundled `app.md`, [Changelog](https://antigravity.google/docs/changelog.md) |
| **Review & Diffs** | Shows proposed code/file changes and plans for human inspection. | Overview → **Review**, or inline links in chat | Supports visual diff inspection, commenting, and plan/diff approval policies (`Request review` vs `Always proceed`). | **CONFIRMED** — [Features](https://antigravity.google/docs/features/) |
| **Files Panel** | Workspace file browser and viewer inside the side panel. | Overview → **Files**, or `Cmd/Ctrl+P` quick open | Opens files as tabs next to the chat for quick reading alongside agent output. | **CONFIRMED** — [Features](https://antigravity.google/docs/features/) |
| **Integrated Terminal** | Embedded shell pane next to/below chat. | Overview → **Terminal**, or `Cmd/Ctrl+J` | Runs interactive shells; also lets you reference terminal sessions with `@` mentions. | **CONFIRMED** — [Features](https://antigravity.google/docs/features/), bundled `app.md` |
| **Built-in Browser & Browser Subagent** | Live Chromium browser controlled by a dedicated agent or viewed in a side tab. | Overview → **Browser**, or `/browser` | Navigates live web pages, clicks, fills forms, inspects UI, screenshots, and respects domain allowlists and JS execution policy. | **CONFIRMED** — [Features](https://antigravity.google/docs/features/), bundled `browser` subagent spec |
| **Artifacts** | Persistent rich deliverables separate from noisy chat logs. | Overview → **Artifacts** (count badge) | Supports Markdown plans/reports, Mermaid diagrams, interactive HTML widgets (`generative_ui`), PDFs, screenshots, recordings; auto-refreshes from disk, supports `Cmd/Ctrl+F` search inside full-page HTML artifacts (`v2.35+`), and exports (e.g., PDF). | **CONFIRMED** — [Features](https://antigravity.google/docs/features/), [Changelog](https://antigravity.google/docs/changelog.md) |
| **GitHub PR Status Pills** | Live pull request status inside conversations/Overview. | Overview → **Pull Requests** / PR pill in sidebar (`v2.33+`) | Displays status badges and hover cards for open PRs tied to a workspace/thread. | **CONFIRMED** — [Changelog](https://antigravity.google/docs/changelog.md) |
| **Subagents & Parallelism** | Delegates isolated tasks (research, browser, coding, image generation) without cluttering main chat. | Triggered automatically by agent, `/swarm`, or `/teamwork` | Each subagent gets its own conversation ID, optional isolated workspace (`inherit`, `share` worktree, or `branch`), and wakes parent reactively when done. | **CONFIRMED** — bundled `app.md`, tool specs, [Features](https://antigravity.google/docs/features/) |
| **Swarm Mode (`/swarm`)** | Multi-agent coordinator + parallel worker group sharing a message board. | Type `/swarm` in composer | Splits large jobs across isolated Git worktrees to avoid edit conflicts, with a monitor/verifier pattern. | **CONFIRMED** — [Features](https://antigravity.google/docs/features/), bundled `swarm` tool docs |
| **Scheduled Tasks / Automations** | Recurring cron jobs and one-shot delayed timers that launch fresh or reused conversations. | Left sidebar → **Scheduled Tasks** / Automations dashboard, or `/automation` / `/schedule` | Backed by `"builtin": "schedule"` sidecars. **Always start DISABLED** until the user explicitly clicks **Enable** after reviewing permissions. | **CONFIRMED** — bundled `app.md`, bundled `automation/SKILL.md` |
| **Plugins & Marketplace** | Bundles **Skills**, **Rules**, **Hooks**, **MCP servers**, and **Sidecars**. | Left sidebar → **Plugins** (previously *Customizations*) or Overview → **Plugins `>`** | Browse **Marketplace** & **Installed** tabs; toggle plugins on/off (stored in `config.json`, preserving user choice across updates). | **CONFIRMED** — bundled `app.md`, bundled `plugins.md` |
| **Skills & Rules** | Modular Markdown playbooks (`SKILL.md`) and always-on/scoped constraints (`AGENTS.md`, `GEMINI.md`). | Auto-discovered or managed under **Plugins > Installed > Skills & Rules** | Progressive disclosure keeps context lean (only names/descriptions loaded initially). | **CONFIRMED** — bundled `agy-customizations/SKILL.md` |
| **MCP Servers & MCP Apps** | Connects external tools/data over Stdio or Streamable HTTP; MCP Apps render interactive UI panels. | **Plugins > Installed > MCP Servers**, or `... > MCP Servers` | Discovers tools dynamically; MCP Apps (`v2.34+`) display interactive UI inline, in a side pane, or full-page from sidebar. | **CONFIRMED** — bundled `mcp_servers.md`, `mcp-app-development/SKILL.md`, [Changelog](https://antigravity.google/docs/changelog.md) |
| **Custom Themes (`/theme`)** | User-made light/dark color palettes, syntax highlighting, and optional SVG wallpapers. | Type `/theme` in chat (`v2.42+`) | Scaffolds, previews, and packages a theme plugin. | **CONFIRMED** — [Changelog / Docs](https://antigravity.google/docs/features/) |
| **Connect over SSH** | Runs projects, Git worktrees, and agents directly on a remote 64-bit Linux host over OpenSSH. | Remote / SSH host selector (`v2.33+`) | Opens in its own dedicated window; auto-installs remote server component over OpenSSH; agents keep running if laptop sleeps. | **CONFIRMED** — [SSH Docs](https://antigravity.google), [Changelog](https://antigravity.google/docs/changelog.md) |
| **Remote Control Pairing** | Pairs your local Desktop App to Antigravity Mobile or web browser. | Settings / Remote Control → QR code pairing | Steers local sessions remotely over an encrypted relay without opening public ports. | **CONFIRMED** — [Remote Docs](https://antigravity.google), [Mobile Docs](https://antigravity.google) |
| **Hosted Remote Agents** | Runs agent tasks in Google-managed cloud VMs instead of your laptop. | Remote / cloud agent selection (if enabled on plan/admin) | Continues when local machine is off; **defaults OFF (fail-closed)** for Workspace admins. | **CONFIRMED** — bundled `plans-and-billing.md`, [Remote Docs](https://antigravity.google) |
| **Interactive Sidecars (UI Plugins)** | Adds specialized side-pane apps (e.g., Android Device Hub, Compose Preview, Biomolecular 3D Viewer). | Plugin card / `sidecar://` pill link in chat | Side-pane panels embedded next to chat with one-click toggle. | **CONFIRMED** — bundled `ui-plugin-navigation`, `android-device-hub`, `biomolecular_structure_viewer` skills |
| **Conversation Management API** | Local programmatic control over conversations (`Create`, `List`, `Get`, `Update`, `Delete`). | Local HTTP+JSON Connect-RPC (`v2.35+`) | Used by scripts, plugins, and automations via `ANTIGRAVITY_LS_ADDRESS` + CSRF token. | **CONFIRMED** — bundled `conversations/SKILL.md`, [Changelog](https://antigravity.google/docs/changelog.md) |
| **Split View Panes** | Displays multiple conversations or workspace panes side-by-side. | `Cmd/Ctrl+D` (Split Right) or **Split Down** menu action | Lets you monitor parallel chats, diffs, terminals, or browser previews at once. | **CONFIRMED** — [Features](https://antigravity.google/docs/features/) |

### 2.2 Features That Belong to Other Surfaces (Not Desktop-App Exclusive)

| Surface | Features Specific to That Surface | Label & Source |
| :--- | :--- | :--- |
| **CLI (`agy`)** | Terminal TUI, headless server web hub (`agy --hub`, default `localhost:4400`), `/credits` personal Google One link, `/usage`, `/resume`, `/switch`, `/fork`, `/btw` isolated side-question tab, `~/.gemini/antigravity-cli/settings.json`, non-interactive `-p` print mode. | **CONFIRMED** — bundled `cli.md`, [CLI Docs](https://antigravity.google/docs/cli/reference.md) |
| **Standalone Antigravity IDE** | VS Code-based code editor with **Antigravity Tab** (Autocomplete, Supercomplete, Tab-to-Jump, Tab-to-Import), inline `Cmd/Ctrl+I` edits, inline code lenses, diagnostic auto-fix. **Personal accounts only** (no Workspace/Enterprise). | **CONFIRMED** — bundled `ide.md` |
| **IDE Extensions** | Plugins bringing agent sidebar/editing into VS Code, JetBrains, Android Studio, Visual Studio, Zed, Xcode, Eclipse. | **CONFIRMED** — bundled `ide.md`, `SKILL.md` |
| **Mobile App (Android / iOS)** | One-handed push notifications, QR pairing to Desktop/CLI, mobile-adapted diff approval cards, steering Hosted Remote Agents (`v2.43+`). | **CONFIRMED** — [Mobile Docs](https://antigravity.google), [Changelog](https://antigravity.google/docs/changelog.md) |
| **Web (`antigravity.google`)** | Zero-install browser workspace for Hosted Remote Agents or Remote Control of local/SSH hosts. | **CONFIRMED** — [Remote Docs](https://antigravity.google) |

---

## 3. UI Design (Desktop App)

### 3.1 Window Layout & Pane Structure

The Desktop App uses a **3-zone horizontal workspace** (plus optional bottom/side splits):

```text
+--------------------+---------------------------------+-----------------------+
| Left Sidebar       | Center Chat Canvas              | Right Auxiliary Pane  |
| (Collapsible)      | (Can split right/down)          | ("Overview" Panel)    |
|                    |                                 |                       |
| + New Conversation |  Live step / focus summary      | Overview            : |
| - Projects         |  User & agent messages          | - Review              |
|   (with PR pills & |  Collapsible reasoning/tools    | - Files               |
|    project gear)   |  Inline cards (automation,      | - Terminal            |
| - Scheduled Tasks  |   plugin, sidecar://, UI app)   | - Browser             |
| - Plugins          |                                 | - Plugins           > |
|                    | ------------------------------- | --------------------- |
|                    | [ Composer / Floating Pill ]    | Artifacts (badge #)   |
|                    | [@] [/] [Attach] [Model] [Mic]  | - Plan / Report / ... |
| Settings | Account |                                 | (Subagents / Tasks /  |
|                    |                                 |  PRs appear live)     |
+--------------------+---------------------------------+-----------------------+
```

- **Layout source:** **CONFIRMED** — [Features](https://antigravity.google/docs/features/), [Settings](https://antigravity.google/docs/settings/), bundled `app.md`, and user-observed Overview panel screenshot.

### 3.2 Component-by-Component Breakdown

| UI Area | Design & Behavior Details | Label & Source |
| :--- | :--- | :--- |
| **Left Sidebar** | Collapsible (`Cmd/Ctrl+B`). Lists **New Conversation**, **Projects** (repositories/workspaces), **Scheduled Tasks**, **Plugins** (*Customizations* in older 2.x layouts), and bottom **Settings** + **Account/Marketplace** links. Supports grouping threads by status, pinning, auto-pinning, sorting, activity filters, PR badges, and reordering rows via `Option/Alt + Shift + ↑/↓`. | **CONFIRMED** — [Features](https://antigravity.google/docs/features/), [Settings](https://antigravity.google/docs/settings/), bundled `app.md` |
| **Chat Canvas** | Displays chronological user messages, live agent focus/step checklists, collapsible tool-call/reasoning rows, inline rich cards (`<plugin-card>`, `<automation-card>`, `sidecar://` pills, inline MCP Apps / `generative_ui` widgets), and verification streams. | **CONFIRMED** — [Features](https://antigravity.google/docs/features/), bundled skill specs |
| **Composer & Floating Pill** | Bottom input box with `@` mention menu, `/` slash-command picker, drag-and-drop/paste media attachments, model & thinking-level dropdown (`Cmd/Ctrl+/`), **Voice Mode** mic button (when empty), and a **floating composer pill** that stays accessible while viewing large panels. Configurable send shortcut under `Settings > General`. | **CONFIRMED** — [Features](https://antigravity.google/docs/features/), [Settings](https://antigravity.google/docs/settings/) |
| **Overview Panel (Right)** | Toggle via top-right icon or `Cmd+Option+O` / `Ctrl+Alt+O`. Header has overflow menu (`⋮`). Core launchers in *Software Engineering* layout: **Review**, **Files**, **Terminal**, **Browser**, **Plugins `>`**. Below divider: **Artifacts** with numeric count badge, plus dynamic sections for **Pull Requests**, **Subagents**, and **Background Tasks**. *Knowledge Work* layout simplifies away diff/terminal rows. | **CONFIRMED** — [Features](https://antigravity.google/docs/features/), [Changelog](https://antigravity.google/docs/changelog.md), bundled `app.md` |
| **Side Panel Tabs** | Clicking any artifact, file, diff, terminal, subagent, browser preview, or UI sidecar opens it as a tab next to the conversation stream (full-page HTML artifacts support `Cmd/Ctrl+F`). | **CONFIRMED** — [Features](https://antigravity.google/docs/features/), [Changelog](https://antigravity.google/docs/changelog.md) |
| **Split View** | Split the conversation/workspace pane **Right** (`Cmd/Ctrl+D`) or **Down** to watch multiple chats, diffs, terminals, or browser previews simultaneously. | **CONFIRMED** — [Features](https://antigravity.google/docs/features/) |
| **Menus & Command Palette** | `Cmd/Ctrl+K` searches conversations; `Cmd/Ctrl+P` searches files; `Cmd/Ctrl+Shift+P` opens the command palette. Overflow menu `... > MCP Servers` inspects active MCP servers. Right/overflow menus support archiving, pinning, starring, tagging, and grouping threads. | **CONFIRMED** — [Features](https://antigravity.google/docs/features/), bundled `mcp_servers.md`, `conversations/SKILL.md` |
| **Dialogs & Inline Cards** | Sign-in / **Select plan** screen (with *Use enterprise SSO* and *Other plan options*); **Request access / Request upgrade** prompt for unenabled Workspace accounts; permission/approval prompts (`Allow`, `Deny`, `Always Allow`); **Enable automation** permissions review modal; interactive `ask_question` multiple-choice card in chat; plugin marketplace cards with install/enable actions. | **CONFIRMED** — bundled `plans-and-billing.md`, `automation/SKILL.md`, tool specs |

### 3.3 Settings Pages & Controls

**How to open Settings:**
- Press `Cmd + ,` (macOS) or `Ctrl + ,` (Windows/Linux). If a project is open, opens **Project Settings** by default; otherwise opens **Global Settings**. **CONFIRMED** — [Settings](https://antigravity.google/docs/settings/).
- Search settings directly with **Search settings** input or `Option + Cmd + ,` / `Ctrl + Alt + ,`. **CONFIRMED** — [Settings](https://antigravity.google/docs/settings/).
- Click **Settings** at bottom of left sidebar, or click the **gear icon** beside any project. **CONFIRMED** — [Settings](https://antigravity.google/docs/settings/).
- *Note:* Plugins, MCP servers, skills, rules, and custom agents are managed in **Plugins** in the left sidebar, **not** inside Settings. **CONFIRMED** — [Settings](https://antigravity.google/docs/settings/).

#### Global Settings Table

| Sidebar Group / Page | Control / Setting | Options / Behavior | Project Override? | Label & Source |
| :--- | :--- | :--- | :---: | :--- |
| **Preferences > General** | **Interface Layout** | `Software Engineering` (diffs, worktrees, terminals, subagents) vs `Knowledge Work` (docs, artifacts, links, uploads) | No (global) | **CONFIRMED** — [Settings](https://antigravity.google/docs/settings/) |
| **Preferences > General** | **Composer Send Shortcut** | Configure keyboard shortcut to send messages | No (global) | **CONFIRMED** — [Settings](https://antigravity.google/docs/settings/) |
| **Preferences > General** | **Plan Review Policy** | `Request review` / `Always Ask` vs `Always Proceed` on implementation plans/diffs | Yes (via policy) | **CONFIRMED** — [Features](https://antigravity.google/docs/features/) |
| **Preferences > Appearance** | **Theme Mode** | `Light`, `Dark`, `System` + custom theme plugins from `/theme` | No (global) | **CONFIRMED** — [Settings](https://antigravity.google/docs/settings/), [Features](https://antigravity.google/docs/features/) |
| **Preferences > Appearance** | **Conversation Width** | Controls readable column width of chat thread | No (global) | **CONFIRMED** — bundled `app.md` |
| **Agent > Models** | **Active / Default Model** | Select Gemini (`Neon`, `Carbon`, `Hydrogen`, `Helium`, `Orchestrator`) or eligible partner models | Per conversation | **CONFIRMED** — [Models](https://antigravity.google/docs/models.md), [Settings](https://antigravity.google/docs/settings/) |
| **Agent > Models > API Keys** | **Personal Gemini API Key (BYOK)** | Configure Google AI Studio Gemini API key (personal accounts only; local chats) | No | **CONFIRMED** — bundled `plans-and-billing.md` |
| **Agent > Models & Usage** | **Quota & AI Credits** | Shows 5h/weekly bars (personal), `Gemini Teams Quota` (Team), or `Workspace AI Credits` (PAYG); toggle **Enable AI credit overages** on paid Pro/Ultra | No | **CONFIRMED** — bundled `plans-and-billing.md` |
| **Agent > Permissions** | **Permission Preset** | `Request Review` (default), `Auto`, `Turbo` *(admin may set ceiling on Workspace)* | Yes | **CONFIRMED** — [Permissions](https://antigravity.google/docs/permissions.md), [Settings](https://antigravity.google/docs/settings/) |
| **Agent > Permissions** | **Tool Execution / Auto-Execution Policy** | `always-proceed`, `request-review`, `strict`, `proceed-in-sandbox` | Yes | **CONFIRMED** — bundled `app.md` |
| **Agent > Permissions** | **Terminal Sandbox** | Enable/disable OS-native command sandbox | Yes | **CONFIRMED** — bundled `app.md`, [Sandbox](https://antigravity.google/docs/sandbox.md) |
| **Agent > Permissions** | **Non-Workspace File Access** | `allow`, `ask`, `deny` | Yes | **CONFIRMED** — bundled `app.md` |
| **Agent > Permissions** | **Internet Access Policy** | `allow`, `ask`, `deny` | Yes | **CONFIRMED** — bundled `app.md` |
| **Agent > Permissions** | **Permission Grants / Rules** | Custom `Deny > Ask > Allow` rules for files, commands, and URLs | Yes | **CONFIRMED** — bundled `app.md`, [Permissions](https://antigravity.google/docs/permissions.md) |
| **Agent > Permissions** | **Command Allowlist / Denylist** | Terminal command prefixes always allowed or blocked | Global (+ project grants) | **CONFIRMED** — bundled `app.md` |
| **Agent > Browser** | **JavaScript Execution Policy** | `Disabled`, `Request review`, `Allow` | — | **CONFIRMED** — [Browser Docs](https://antigravity.google/docs/ide/browser.md) |
| **Agent > Browser** | **Browser Allowlist / Allowed URLs** | Restricts domains the browser agent may visit/read/download | — | **CONFIRMED** — bundled `app.md`, [Browser Docs](https://antigravity.google/docs/ide/browser.md) |
| **Agent > Browser** | **Clear Browsing Data / Proxy Target** | Clear cookies/cache; debugging/proxy target config | — | **CONFIRMED** — [Settings](https://antigravity.google/docs/settings/) |
| **System** | **Notifications** | Desktop OS notification toggle on task completion / blocked tasks | No | **CONFIRMED** — bundled `app.md`, [Settings](https://antigravity.google/docs/settings/) |
| **System** | **App Controls** | Keep computer awake, run in background, auto-check for updates | No | **CONFIRMED** — bundled `app.md` |
| **System** | **Remote Control / SSH / Env Vars** | QR pairing, SSH binary/host options (`ANTIGRAVITY_SSH_BIN`), local env/CLI integration | No | **CONFIRMED** — [SSH Docs](https://antigravity.google), [Remote Docs](https://antigravity.google), [Settings](https://antigravity.google/docs/settings/) |
| **Privacy / Telemetry** | **Telemetry / Usage Collection** | User toggle where applicable; **forced OFF** for managed Workspace & Cloud PAYG accounts | No | **CONFIRMED** — bundled `plans-and-billing.md`, [Privacy](https://antigravity.google) |
| **Exact full list of every toggle label inside `System` and `Privacy`** | Some minor sub-toggles may vary between `v2.33`–`v2.43` releases and were not fully returned in search snippets. | — | — | **UNKNOWN** |

### 3.4 Keyboard Shortcuts (Desktop App)

| Action | macOS | Windows / Linux | Label & Source |
| :--- | :--- | :--- | :--- |
| Search conversations | `Cmd + K` | `Ctrl + K` | **CONFIRMED** — [Features](https://antigravity.google/docs/features/) |
| Search files | `Cmd + P` | `Ctrl + P` | **CONFIRMED** — [Features](https://antigravity.google/docs/features/) |
| Command palette | `Cmd + Shift + P` | `Ctrl + Shift + P` | **CONFIRMED** — [Features](https://antigravity.google/docs/features/) |
| Split conversation right | `Cmd + D` | `Ctrl + D` | **CONFIRMED** — [Features](https://antigravity.google/docs/features/) |
| Show / hide left sidebar | `Cmd + B` | `Ctrl + B` | **CONFIRMED** — [Features](https://antigravity.google/docs/features/) |
| Show / hide terminal | `Cmd + J` | `Ctrl + J` | **CONFIRMED** — [Features](https://antigravity.google/docs/features/) |
| Open model selector | `Cmd + /` | `Ctrl + /` | **CONFIRMED** — [Features](https://antigravity.google/docs/features/) |
| Open Settings | `Cmd + ,` | `Ctrl + ,` | **CONFIRMED** — [Settings](https://antigravity.google/docs/settings/) |
| Search Settings | `Option + Cmd + ,` | `Ctrl + Alt + ,` | **CONFIRMED** — [Settings](https://antigravity.google/docs/settings/) |
| Toggle Overview Panel | `Cmd + Option + O` | `Ctrl + Alt + O` | **CONFIRMED** — [Features](https://antigravity.google/docs/features/) |
| Reorder sidebar rows | `Option + Shift + ↑/↓` | `Alt + Shift + ↑/↓` | **CONFIRMED** — [Features](https://antigravity.google/docs/features/) |
| Search inside full-page HTML artifact | `Cmd + F` | `Ctrl + F` | **CONFIRMED** — [Changelog](https://antigravity.google/docs/changelog.md) |

### 3.5 Themes

- **Built-in:** `Light`, `Dark`, and `System` sync under `Settings > Preferences > Appearance`. **CONFIRMED** — [Settings](https://antigravity.google/docs/settings/).
- **Custom Theme Plugins (`/theme`, `v2.42+`):** Users can ask the agent via `/theme` to scaffold, preview, and package custom theme plugins covering UI color palettes, Prism syntax highlighting, and optional CSS-animated SVG Home/Chat wallpapers. **CONFIRMED** — [Features](https://antigravity.google/docs/features/), bundled `theme/SKILL.md`.
- **Exact default hex palette tokens:** Not published on the docs pages fetched (custom theme plugins override them). **UNKNOWN**.

### 3.6 Loading, Empty & Error States

| State Type | Observed / Documented Behavior | Label & Source |
| :--- | :--- | :--- |
| **Loading / Active work** | Live verification stream of file reads/edits and command runs; collapsible **live focus status** pill and step checklist; modal/inline message *"One moment, the agent is currently loading"* during startup/service init; subagent/background task status enums (`RUN_STATE_RUNNING`, `RUN_STATE_CANCELLING`, `SIDECAR_STATUS_STARTING`). | **CONFIRMED** — [Features](https://antigravity.google/docs/features/), bundled `conversations/SKILL.md`, `automation/SKILL.md`, Google help snippets |
| **Empty states** | Bare `@` picker defaults to rules/conversation categories; empty chat composer shows Voice Mode trigger; empty Scheduled Tasks / Automations view prompts creating an automation; blank `GetSidecars` returns `{}`. | **CONFIRMED** — [Features](https://antigravity.google/docs/features/), bundled `automation/SKILL.md` |
| **Error states** | Blank/dark startup screen troubleshooting (antivirus/endpoint security or SSL cert errors); `SIDECAR_STATUS_BACKOFF` / `SIDECAR_STATUS_ERRORED` with `lastError`; Workspace billing errors (*Out of prepaid AI credits*, *Spending limit reached*, *PAYG not enabled*, *Payment issue*); Workspace disabled / *"No plan found"* prompting **Request access**; hook parse failures logged and fail-open for user hooks (fail-closed for org-required hooks). | **CONFIRMED** — [Troubleshooting](https://antigravity.google/support), bundled `plans-and-billing.md`, `hooks.md`, `automation/SKILL.md` |
| **Exact skeleton/shimmer animations & empty-state copy** | Not specified in text documentation. | **UNKNOWN** |

---

## 4. Core User Flows (Desktop App)

### 4.1 Creating a New Project
1. Click **Projects** in the left sidebar and add/select a local folder or repository (or open an SSH host window for a remote Linux folder). **CONFIRMED** — bundled `app.md`, [SSH Docs](https://antigravity.google).
2. Antigravity scans ancestor directories for `.agents/` (or `.agent/`, `_agents/`, `_agent/`), `GEMINI.md`, and `AGENTS.md` rules/skills/plugins. **CONFIRMED** — bundled `agy-customizations/SKILL.md`.
3. Click the **gear icon** next to the project (or `Cmd/Ctrl+,` while open) to override **File Access**, **Internet Access**, **Sandbox Mode**, **Auto-Execution Policy**, or **Permission Grants** for that project only. **CONFIRMED** — [Settings](https://antigravity.google/docs/settings/), bundled `app.md`.

### 4.2 Running a Task
1. Click **New Conversation** inside the project.
2. Pick a model (or **Orchestrator**) and thinking level (`Cmd/Ctrl+/`). **CONFIRMED** — [Models](https://antigravity.google/docs/models.md).
3. Type your request (optionally attaching files via drag-and-drop, `@` mentions, or a `/` workflow like `/plan`), or start **Voice Mode** in an empty composer. **CONFIRMED** — bundled `app.md`, [Features](https://antigravity.google/docs/features/).
4. The agent streams its reasoning, updates live steps/focus, calls tools (and spawns subagents for heavy research/browser work), and produces reviewable **Artifacts** in the Overview panel. **CONFIRMED** — [Features](https://antigravity.google/docs/features/).
5. If the app restarts or updates mid-conversation, active chats auto-resume (`v2.35+`). **CONFIRMED** — [Changelog](https://antigravity.google/docs/changelog.md).

### 4.3 Approving a Command (Permission Gate)
1. Agent proposes a tool call (e.g., `run_command`).
2. Antigravity runs any matching `PreToolUse` hook (which can return `allow`, `deny`, `ask`, `force_ask`, or `overwrite`). **CONFIRMED** — bundled `hooks.md`.
3. Antigravity evaluates the active preset (`Request Review` / `Auto` / `Turbo`) plus custom rules in strict order: **`Deny > Ask > Allow`**. **CONFIRMED** — [Permissions](https://antigravity.google/docs/permissions.md).
4. Under **Request Review** (default), sandboxed commands run automatically, while unsandboxed or outside-workspace commands pause and display an approval prompt in the UI (or push notification / approval card on paired Mobile). **CONFIRMED** — [Sandbox](https://antigravity.google/docs/sandbox.md), [Mobile Docs](https://antigravity.google).
5. The user approves (once / always allow) or denies; the result returns to the agent loop. (In Voice Mode, non-destructive approvals can be spoken.) **CONFIRMED** — [Features](https://antigravity.google/docs/features/).

### 4.4 Reviewing Changes & Artifacts
1. When the agent produces a plan (e.g., `/plan`) or edits files, the **Overview** panel updates **Review** and **Artifacts** (count badge increments). **CONFIRMED** — [Features](https://antigravity.google/docs/features/).
2. Under `Plan Review Policy = Request review`, the agent pauses and waits for approval on the plan artifact (which may include a **Proceed** button / feedback metadata). **CONFIRMED** — [Features](https://antigravity.google/docs/features/), bundled tool specs.
3. Click **Review** to inspect diffs, or open any Artifact in a side tab to read, comment on, search (`Cmd/Ctrl+F` for HTML artifacts), refresh from disk, or export (e.g., PDF). **CONFIRMED** — [Features](https://antigravity.google/docs/features/), [Changelog](https://antigravity.google/docs/changelog.md).

### 4.5 Scheduling an Automation
1. Open **Scheduled Tasks** / Automations dashboard or type `/automation` in chat. **CONFIRMED** — bundled `app.md`, `automation/SKILL.md`.
2. Choose cadence (`Hourly`, `Daily`, `Weekly`, or custom 5-field cron), specific time/day (with `CRON_TZ=<IANA zone>`), and a self-contained task prompt (optional `--reuse-conversation` to keep all runs in one thread). **CONFIRMED** — bundled `automation/SKILL.md`.
3. Antigravity writes `~/.gemini/config/sidecars/<sidecar-id>/sidecar.json` with `"builtin": "schedule"` and `"restart_policy": "always"`. **CONFIRMED** — bundled `automation/SKILL.md`.
4. **Safety gate:** Every new automation is created **DISABLED**. The UI shows an `<automation-card>` with an **Enable** button (after permissions review); the agent is explicitly forbidden from enabling it automatically. **CONFIRMED** — bundled `automation/SKILL.md`.
5. Optionally run a **test run** once so exact verified `agent_permissions.access_grants` (e.g., `command(gh pr list)`) are recorded. **CONFIRMED** — bundled `automation/SKILL.md`.
6. Once the user clicks **Enable**, the scheduler invokes `agentapi new-conversation` (or `send-message --as-user` if reusing) on each cron tick, logging runs in **Runs** (`events/`) and `logs/`. **CONFIRMED** — bundled `automation/SKILL.md`.

---

## 5. Backend and Architecture

> **Transparency note:** Google does not publish the full source code of the closed-source Antigravity Desktop App or its backend binary. Everything below clearly distinguishes documented facts (**CONFIRMED**) from logical deductions (**INFERRED**) and undisclosed internals (**UNKNOWN**).

### 5.1 High-Level Architecture Diagram

```mermaid
flowchart TD
    subgraph Desktop["Antigravity Desktop App (Electron: Chromium + Node.js)"]
        UI["HTML/CSS/TS Renderer UI (Sidebar, Chat, Overview Pane, Split Views)"]
        Node["Node.js / Electron Main Process (Windows, Tray, OS Menus, Updates)"]
    end

    subgraph Runtime["Local Language Server / Agent Runtime (Compiled Binary)"]
        LS["Connect-RPC HTTP+JSON Server (ConversationService, LanguageServerService)"]
        Loop["Agent Loop (PreInvocation -> Model -> PreToolUse -> Tool -> PostToolUse -> Stop)"]
        Policy["Permission & Sandbox Engine (Deny > Ask > Allow + Oversight Checks)"]
        Ctx["Context Assembler (Rules, Skills, Transcripts, Compaction)"]
        Sidecars["SidecarManager (Schedule Cron + UI Sidecars + Logs/Events)"]
        SubMgr["Subagent & Swarm Coordinator (Isolated IDs, Reactive Wakeup)"]
    end

    subgraph LocalOS["Local Machine & OS Sandbox"]
        FS["Workspace Files & Git Worktrees"]
        Term["OS-Native Terminal Sandbox (Seatbelt / Namespaces / AppContainer)"]
        Browser["Chromium Browser Subagent (CDP)"]
        MCP_L["Local MCP Servers (Stdio)"]
        Disk["Local Storage (brain/<id>/, transcript.jsonl, config.json)"]
    end

    subgraph Cloud["External / Cloud Services"]
        LLM["Model APIs (Gemini 4 Neon/Carbon/Hydrogen, Partner Models, Gemini Live)"]
        MCP_R["Remote MCP Servers (Streamable HTTP)"]
        Relay["Encrypted Relay (Mobile / Web Remote Control)"]
        Hosted["Google-Managed Cloud VMs (Hosted Remote Agents)"]
        SSH["Remote 64-bit Linux Host (OpenSSH Server)"]
    end

    UI <--> Node
    Node <-->|"IPC / Local Loopback + CSRF"| LS
    LS --> Loop
    Loop --> Ctx
    Loop --> Policy
    Loop --> SubMgr
    LS --> Sidecars
    Policy --> Term
    Policy --> FS
    Policy --> Browser
    Policy --> MCP_L
    Policy --> MCP_R
    Ctx <--> Disk
    Loop <-->|"HTTPS Streaming"| LLM
    LS <--> Relay
    Node <-->|"OpenSSH"| SSH
    LS -.-> Hosted
```

### 5.2 Processes & Runtime Components

| Component | What It Does | Label & Source |
| :--- | :--- | :--- |
| **Electron Main & Renderer Processes** | Cross-platform desktop shell (Chromium + Node.js) hosting windowing, notifications, auto-updates, and the web-based UI including the Overview/Auxiliary pane. | **CONFIRMED** — bundled `app.md` |
| **Local Language Server / Agent Runtime** | Compiled platform-specific backend binary exposing Connect HTTP+JSON services (`product.v1.ConversationService` and `exa.language_server_pb.LanguageServerService`), managing agent loops, permissions, sidecars, and transcripts. | **CONFIRMED** — bundled `conversations/SKILL.md`, `automation/SKILL.md`, `sdk.md` |
| **Exact source language of the backend binary** | Google's official docs confirm a compiled runtime binary (`localharness` is bundled in the Python SDK), not its internal source language (third-party claims cite Go/Rust without official Google confirmation). | **UNKNOWN** (internal implementation language) |
| **Exact frontend JS library (React, etc.)** | Docs confirm HTML/CSS/TypeScript web UI inside Electron, but do not publish the exact internal UI library. | **UNKNOWN** |
| **SidecarManager & Scheduled Sidecars** | Discovers `sidecar.json` files (polling roughly every 10 seconds), supervises `"builtin": "schedule"` cron processes and UI sidecars, records `events/` and rolling `logs/sidecar.log`. | **CONFIRMED** — bundled `automation/SKILL.md` |
| **Remote Server (SSH Mode)** | Auto-installed on the remote 64-bit Linux host over OpenSSH; keeps agents, terminals, and Git worktrees alive even if the desktop closes. | **CONFIRMED** — [SSH Docs](https://antigravity.google) |

### 5.3 Agent Execution Loop & Lifecycle Hooks

```text
SessionStart hook (once per new conversation)
  └── User sends prompt
        └── PreInvocation hook (runs before EVERY model call; invocationNum = 0, 1, 2...)
              └── Model call (streams thoughts, visible text, tool calls)
                    ├── No tool call? -> Stop hook (can return "continue" to re-enter loop)
                    └── Tool call(s):
                          ├── PreToolUse hook (allow / deny / ask / force_ask / overwrite)
                          ├── Permission Preset + Rules check (Deny > Ask > Allow)
                          ├── Execute tool (inside sandbox if applicable)
                          ├── PostToolUse hook (can overwriteResult)
                          └── PostInvocation hook (can force_continue or terminate)
                                └── Loop back to PreInvocation
```

- **Confirmed hook lifecycle & termination reasons:** `NO_TOOL_CALL`, `MAX_INVOCATIONS`, `MAX_FORCED_INVOCATIONS`, `MAX_TOKEN_BUDGET_EXCEEDED`, `ERROR`, `USER_CANCELED`, `TERMINAL_STEP_TYPE`, `TERMINAL_CUSTOM_HOOK`, `INJECTED_RESPONSE`. **CONFIRMED** — bundled `hooks.md`.
- **Exact numeric cap for `MAX_INVOCATIONS`:** Not published in the docs read. **UNKNOWN**.
- **Hook execution format:** Only `"type": "command"` (synchronous shell command via `sh -c` on Unix, `cmd /c` on Windows; default timeout `30s`) is currently supported. Payloads use camelCase `protojson` over `stdin`/`stdout`. **CONFIRMED** — bundled `hooks.md`.

### 5.4 Tools Available to Agents

| Category | Examples | Label & Source |
| :--- | :--- | :--- |
| **File & Workspace Tools** | `read_file` (supports text, images, PDFs/DOCX, spreadsheets, audio, video), `write_file`, `edit_file` | **CONFIRMED** — active agent tool declarations |
| **Command & Task Tools** | `run_command` (sandboxed by default, supports backgrounding & daemon mode), `manage_task` (`list`/`kill`/`status`/`send_input`) | **CONFIRMED** — active agent tool declarations |
| **Search & Web** | `search_web` (with optional domain filter) | **CONFIRMED** — active agent tool declarations |
| **UI & Progress Controls** | `update_focus`, `update_steps`, `ask_question` | **CONFIRMED** — active agent tool declarations |
| **Orchestration & Scheduling** | `invoke_subagent`, `define_subagent`, `send_message`, `manage_subagents`, `run_workflow` (Python orchestration scripts), `schedule` (timers/cron), `swarm` (only when explicitly invoked) | **CONFIRMED** — active agent tool declarations |
| **Extensions & Integrations** | `search_marketplace`, `list_plugin_accounts`, `call_mcp_tool`, `list_resources`, `read_resource` | **CONFIRMED** — active agent tool declarations |
| **Specialized Built-in Subagents** | `self`, `research` (read-only sandbox, no network), `browser` (Chrome DevTools automation, no shell/fs), `image-generator` | **CONFIRMED** — active subagent declarations |

### 5.5 Subagents & Workspace Isolation

- Each subagent runs in its own **separate conversation context** with its own `conversationId` and transcript, keeping noisy tool calls out of the parent thread. **CONFIRMED** — bundled `conversations/SKILL.md`, `invoke_subagent` spec.
- **Workspace modes:**
  - `inherit`: shares the parent's workspace directly.
  - `share`: creates an isolated working copy sharing the parent's repo storage (Git worktree-style).
  - `branch`: creates an isolated branched/cloned workspace. **CONFIRMED** — `invoke_subagent` / `swarm` specs, [Features](https://antigravity.google/docs/features/).
- **Reactive wakeup (no polling):** When a subagent finishes or a background task ends, the system resumes the parent automatically via an injected message. **CONFIRMED** — bundled runtime messaging docs.

### 5.6 Models

| Model | Role / Capability | Plan Availability | Label & Source |
| :--- | :--- | :--- | :--- |
| **Gemini 4 Neon** | Flagship reasoning model (`Low`, `Medium`, `High`, `Extra`/`xhigh` thinking levels) | Paid AI Pro, AI Ultra, Team Standard/Premium, Workspace PAYG, GCP PAYG, Gemini Enterprise *(not Free, Plus, Pro trials, or Starter)* | **CONFIRMED** — bundled `antigravity_guide/SKILL.md`, [Models](https://antigravity.google/docs/models.md) |
| **Gemini 4 Carbon** | Frontier Gemini model | Paid AI Pro, AI Ultra, Team, Workspace PAYG, GCP PAYG, Enterprise | **CONFIRMED** — bundled `antigravity_guide/SKILL.md`, [Models](https://antigravity.google/docs/models.md) |
| **Gemini 4 Hydrogen** | Fast/baseline Gemini model (default on Free, Plus, trials, Starter) | All plans | **CONFIRMED** — bundled `antigravity_guide/SKILL.md`, [Models](https://antigravity.google/docs/models.md) |
| **Gemini Helium** | Core Gemini model with selectable effort levels (`Low`/`Medium`/`High`/`XHigh`) | Available on core/paid plans (exact matrix checked live) | **CONFIRMED** — [Plans](https://antigravity.google/docs/plans.md), active model selector |
| **Orchestrator** | Pairs a planner model (e.g., Neon or Carbon) with a faster executor model (e.g., Hydrogen) | Paid tiers eligible for constituent models | **CONFIRMED** — bundled `antigravity_guide/SKILL.md` |
| **Gemini Live** | Real-time low-latency voice model powering Voice Mode | Voice Mode enabled surfaces | **CONFIRMED** — [Features](https://antigravity.google/docs/features/) |
| **Third-Party Partner Models** *(e.g., Anthropic Claude)* | Selectable partner models routed through Google/GCP | Paid Pro/Ultra; Workspace Team/PAYG **only** with org PAYG enabled on non-Starter editions; GCP PAYG if enabled in Model Garden | **CONFIRMED** — bundled `plans-and-billing.md` |

### 5.7 Storage Layout on Disk

| Location | What Is Stored There | Format | Label & Source |
| :--- | :--- | :--- | :--- |
| `<appDataDir>/brain/<conversation-id>/` | Per-conversation artifacts, uploaded media (`.user_uploaded/`), `scratch/` temporary scripts/outputs, browser sandbox uploads. | Markdown, PNG/JPG, JSON, scripts | **CONFIRMED** — active system prompt, bundled `hooks.md` |
| `<appDataDir>/brain/<conversation-id>/.system_generated/logs/` | `transcript.jsonl` (compact, with `truncated_fields`) and `transcript_full.jsonl` (complete untruncated log). | JSON Lines (`.jsonl`) | **CONFIRMED** — active system prompt |
| `<appDataDir>/sidecar_data/<sidecar-id>/` | `events/` (run history for dashboard **Runs**) and `logs/` (rolling `sidecar.log`, `<timestamp>_manual.log`). | JSON / text logs | **CONFIRMED** — bundled `automation/SKILL.md` |
| `<appDataDir>/mcp/<serverName>/` | MCP tool schemas (`<toolName>.json`) and optional `instructions.md`. | JSON / Markdown | **CONFIRMED** — active system prompt |
| `~/.gemini/config/` | Global user customizations: `config.json` (plugin enable/disable map), `mcp_config.json`, `plugins/`, `skills/`, `sidecars/<id>/sidecar.json`. | JSON, Markdown | **CONFIRMED** — bundled `agy-customizations/SKILL.md`, `plugins.md`, `automation/SKILL.md` |
| `<project-root>/.agents/` *(also `.agent/`, `_agents/`, `_agent/`)* | Project-scoped rules, skills, plugins, `hooks.json`, `skills.json`, `plugins.json`, `rules.json`. | Markdown, JSON | **CONFIRMED** — bundled `agy-customizations/SKILL.md` |
| **Exact internal DB engine for conversation index** | Some third-party write-ups mention protobuf (`.pb`) files under `~/.gemini/antigravity/conversations/`; not verified against current official docs for `v2.43.x`. | — | **UNKNOWN** |
| **Encryption at rest of local transcripts on disk** | Not documented whether transcripts/artifacts on local disk are encrypted by the app itself (OS disk encryption such as BitLocker/FileVault/LUKS applies). | — | **UNKNOWN** |

### 5.8 Terminal Sandbox & Permissions

- **OS-Native Sandboxing (no Docker/VM required):**
  - **macOS:** Seatbelt (`sandbox-exec`).
  - **Linux:** Kernel namespaces.
  - **Windows:** AppContainer.
  - **CONFIRMED** — [Sandbox Docs](https://antigravity.google/docs/sandbox.md).
- **Default Sandbox Access:**
  - *Allowed:* Writing to project folders, temp directories, build caches; reading standard system paths (`/usr`, `/etc`).
  - *Blocked:* Sensitive credentials (`~/.ssh`, `.env`, `~/.git-credentials`), user config folders (`~/.config`, `AppData\Roaming`), and unapproved network domains.
  - **CONFIRMED** — [Sandbox Docs](https://antigravity.google/docs/sandbox.md).
- **Permission Presets:**
  - **`Request Review` (Default):** Sandboxed commands run automatically; outside-workspace access or unsandboxed commands ask the user.
  - **`Auto`:** Runs safe, reversible commands automatically with background safety checks for riskier tasks.
  - **`Turbo`:** Disables sandbox and bypasses most prompts (intended only for trusted isolated environments).
  - **CONFIRMED** — [Permissions Docs](https://antigravity.google/docs/permissions.md), [Sandbox Docs](https://antigravity.google/docs/sandbox.md).
- **Rule Precedence:** Always evaluated strictly as **`Deny > Ask > Allow`**, overridden only by organization admin ceilings or org-required `PreToolUse` hooks (which fail **closed**). **CONFIRMED** — [Permissions Docs](https://antigravity.google/docs/permissions.md), bundled `hooks.md`.

---

## 6. Memory and Context

Antigravity does **not** retrain LLM weights on your chats (**INFERRED** — standard stateless LLM API architecture + official Workspace privacy guarantees). Instead, "memory" works through layered files and context budgets:

| Layer | Mechanism | Scope | Limits / Behavior | Label & Source |
| :--- | :--- | :--- | :--- | :--- |
| **1. Active Context Window** | System prompt + active rules + skill metadata + recent transcript turns + tool outputs sent on each model call. | Single turn / call | Only tokens placed here are visible to the model for that step. Exact max context token count per model is not fixed in docs (depends on selected model). | **CONFIRMED** (mechanism) — bundled `agy-customizations/SKILL.md`; **UNKNOWN** (exact per-model window enforced by app) |
| **2. Conversation Transcripts** | Saved locally to `transcript.jsonl` (compact) and `transcript_full.jsonl` (complete) inside `<appDataDir>/brain/<conversation-id>/.system_generated/logs/`. | Single conversation | Unlimited local conversation history by default (`v2.35+`). Auto-resumes active chats across restarts. | **CONFIRMED** — active system prompt, [Changelog](https://antigravity.google/docs/changelog.md) |
| **3. Context Compaction** | `/compact` (and automatic long-chat management) summarizes older turns and drops verbose tool noise while keeping decisions, paths, and goals. | Single conversation | Frees context window space without losing progress. Exact automatic compaction trigger threshold is not published. | **CONFIRMED** (feature) — active slash command list, docs; **UNKNOWN** (exact trigger token threshold) |
| **4. Artifacts & `scratch/`** | Persistent Markdown plans, reports, diagrams, and intermediate scripts stored on disk per conversation. | Single conversation (readable across chats via file link) | Survives compaction because the agent can re-read the file from disk anytime. | **CONFIRMED** — bundled `app.md`, active system prompt |
| **5. Rules (Hierarchical & Always-On)** | `GEMINI.md`, `AGENTS.md`, `.agents/rules/*.md` discovered by walking up from CWD to repo root, plus global `~/.gemini/config/`. | Workspace / directory / global | **24 KB (`24,000` bytes)** cap per rule file (after `@[label](path)` expansion, truncated on line boundaries). **20,000-token** aggregate budget (`defaultRulesBudget`) for always-on/global rules; over-budget rules demote to file-path pointers. Built-in plugin rules are exempt. Deduplicated by resolved path. | **CONFIRMED** — bundled `agy-customizations/docs/rules.md`, `SKILL.md` |
| **6. Skills (Progressive Disclosure)** | `skills/<name>/SKILL.md` (+ optional `scripts/`, `references/`, `examples/`, `resources/`). | Workspace / global / built-in | **Only `name` + `description`** are injected initially; full `SKILL.md` is read on demand when relevant. Priority: Workspace → Declared JSON → Global → Built-in → Global Declared. | **CONFIRMED** — bundled `agy-customizations/SKILL.md`, `docs/skills.md` |
| **7. Cross-Chat Persistence & `/learn`** | `/learn` distills corrections/workflows into persistent rule/skill files; `@` mentions pull previous conversations into a new chat; `ConversationService` can list/read metadata; MCP servers can attach external memory/vector stores. | Across conversations | Scheduled automations start a **fresh conversation with zero memory of prior runs** unless configured with `--reuse-conversation`. | **CONFIRMED** — bundled `app.md`, `automation/SKILL.md`, slash command specs |
| **8. Context Isolation (Subagents)** | Heavy exploration, browser clicking, or parallel tasks run inside separate subagent contexts. | Parent vs. child | Only the concise result returns to the parent; raw steps stay in the subagent transcript. | **CONFIRMED** — bundled runtime docs |
| **Built-in automatic hidden cross-chat "Bio/Fact Memory"** | No official Antigravity Desktop App doc confirms a silent background vector-memory store automatically remembering personal facts across unrelated chats (beyond rules/skills/plugins/transcripts/MCP). | — | — | **UNKNOWN** *(likely absent by default unless added via plugin/MCP — **INFERRED** because `automation/SKILL.md` explicitly states each run starts fresh with no memory of prior runs)* |

---

## 7. Communication Paths

### 7.1 Communication Diagram

```mermaid
sequenceDiagram
    participant User as User (Desktop UI)
    participant LS as Local Language Server
    participant Model as Cloud Model API (HTTPS)
    participant Tool as Local Tool / Sandbox / MCP
    participant Sub as Subagent (Own Context)
    participant Mob as Mobile / Web (Remote Control)
    participant SSH as Remote Linux Host (OpenSSH)

    User->>LS: Prompt via IPC / Loopback Connect-RPC (+ CSRF)
    LS->>Model: HTTPS Request (Rules + History + Tool Schemas)
    Model-->>LS: Streamed Thoughts + Text + Tool Calls
    LS->>Tool: Execute (Stdio / OS Sandbox / Streamable HTTP MCP)
    Tool-->>LS: Tool Result
    LS->>Sub: invoke_subagent / send_message (Internal Message Bus)
    Sub-->>LS: Reactive Wakeup Message (Final Result)
    LS-->>User: Live UI Stream (Chat, Overview, Artifacts)
    Mob<<->>LS: Encrypted Relay (QR-Paired Remote Control / WebRTC)
    User<<->>SSH: Managed OpenSSH Tunnel (Dedicated Remote Window)
```

### 7.2 Detailed Channel Breakdown

| Channel | Protocol / Transport | Auth / Security | Notes | Label & Source |
| :--- | :--- | :--- | :--- | :--- |
| **Desktop UI ↔ Local Language Server** | Local loopback HTTP+JSON (**Connect-RPC**, `Connect-Protocol-Version: 1`) | Per-session CSRF header (`x-antigravity-csrf-token` for `ConversationService`, `x-codeium-csrf-token` for `LanguageServerService`) | Also usable by scripts/automations via `$ANTIGRAVITY_LS_ADDRESS`. Streaming RPCs (e.g., `GetSidecarLogs`) use 5-byte Connect envelope framing over `application/connect+json`. | **CONFIRMED** — bundled `conversations/SKILL.md`, `automation/SKILL.md` |
| **App ↔ Model APIs** | HTTPS streaming (Google Cloud / Gemini APIs, Vertex AI for GCP PAYG, or personal AI Studio key for BYOK) | OAuth Google Sign-In, Workforce Identity Federation SSO, IAM (`roles/aiplatform.user`), or personal `GEMINI_API_KEY` | Exact internal wire schema between local binary and Google servers is not publicly documented. | **CONFIRMED** (auth/endpoints) — bundled `plans-and-billing.md`; **UNKNOWN** (internal wire protobuf schema) |
| **App ↔ Local Built-in Tools** | Direct execution inside local runtime / OS sandbox (shell, file I/O, PTY) | Permission presets (`Deny > Ask > Allow`) + OS sandbox + `PreToolUse` hooks | Hooks communicate via JSON (`protojson` camelCase) over `stdin`/`stdout`. | **CONFIRMED** — bundled `hooks.md`, [Sandbox Docs](https://antigravity.google/docs/sandbox.md) |
| **App ↔ Browser Subagent** | Chrome DevTools Protocol (CDP) driving Chromium | Browser allowlist + JS execution policy | Separate `browser` subagent has **no** shell or filesystem tools. | **CONFIRMED** — bundled `browser` subagent declaration, [Browser Docs](https://antigravity.google/docs/ide/browser.md) |
| **App ↔ Local MCP Servers** | **Stdio** (`stdin`/`stdout` spawned subprocess) | Process env vars (`PLUGIN_ROOT`, `PLUGIN_DATA`, configured `env`) | Managed by the Language Server; legacy HTTP+SSE transport (2024-11-05) is **not** supported (use `mcp-remote` stdio bridge if needed). | **CONFIRMED** — bundled `mcp_servers.md` |
| **App ↔ Remote MCP Servers** | **Streamable HTTP** (`https://.../mcp`, legacy `serverUrl` key accepted) | Remote server auth / sign-in via plugin accounts | Discovered tools are injected dynamically and prefixed/namespaced to avoid collisions. | **CONFIRMED** — bundled `mcp_servers.md`, `plugins.md` |
| **Agent ↔ Subagents & Tasks** | Internal reactive messaging bus (`invoke_subagent`, `send_message`) | Parent/child `conversationId` tracking (`parentConversationId`, `rootConversationId`) | Asynchronous push/wakeup—parent never polls in a loop. `swarm` adds a shared message board when explicitly triggered. | **CONFIRMED** — bundled `invoke_subagent`, `send_message`, `swarm` tool specs |
| **Desktop ↔ Mobile App & Web** | **Encrypted relay** (search summaries reference encrypted WebRTC/cloud relay) | **QR code pairing** (Remote Control); no public inbound ports required | Also supports **Hosted Remote Agents** running in Google-managed cloud VMs with zero local machine dependency. *(Note: CLI headless web mode `agy --hub` defaults to `localhost:4400` over `ssh -L` port forward — CLI feature, not Desktop default.)* | **CONFIRMED** (QR pairing + encrypted relay + Hosted Agents) — [Remote Docs](https://antigravity.google), [Mobile Docs](https://antigravity.google); **INFERRED/PARTIAL** (exact WebRTC/relay protocol internals not deeply specified publicly) |
| **Desktop ↔ Remote Linux (SSH)** | **OpenSSH** (`ssh` / `ssh.exe` in `PATH`, or `ANTIGRAVITY_SSH_BIN`) | Standard OpenSSH keys/auth | Targets 64-bit Linux (`glibc >= 2.26` cited on SSH docs, `>= 2.28` for local Linux desktop installer). Automatically provisions remote server; agents persist across laptop sleep/window close. | **CONFIRMED** — [SSH Docs](https://antigravity.google) |
| **Exact mobile push-notification service & E2EE key exchange** | — | — | Not published in detail. | **UNKNOWN** |

---

## 8. Security and Privacy

### 8.1 Data Privacy, Model Training & Telemetry

| Area | Policy / Behavior | Label & Source |
| :--- | :--- | :--- |
| **Work / Enterprise / Workspace accounts — training** | Code, prompts, user inputs, and generated outputs are **NOT** used to train Google generative AI models; organization retains IP ownership. | **CONFIRMED** — [Antigravity Security/Privacy](https://antigravity.google), [Google Workspace Terms](https://google.com) |
| **Work / Enterprise / GCP PAYG — telemetry** | Telemetry and usage/diagnostic data collection are **disabled (OFF) by default** for managed Workspace accounts and GCP PAYG accounts. | **CONFIRMED** — bundled `plans-and-billing.md`, [Google Privacy/Workspace](https://google.com) |
| **Personal Google accounts** | Governed by standard Google Privacy Policy + *Antigravity Additional Terms of Service*. Compressed background diagnostic uploads added in `v2.35+`. Review telemetry toggles in Settings if restricting logging. | **CONFIRMED** — [Changelog](https://antigravity.google/docs/changelog.md), Google Terms |
| **Exact cloud retention period (days) for personal vs. enterprise chats/logs** | Not stated in the retrieved docs snippets; varies by contract/plan (check official Terms & Cloud DPA). | **UNKNOWN** |

### 8.2 Runtime Security Architecture & Protections

| Protection Layer | How It Protects Users | Label & Source |
| :--- | :--- | :--- |
| **OS-Native Terminal Sandbox** | Isolates shell commands using Seatbelt (macOS), Linux namespaces (Linux), and AppContainer (Windows). Blocks `~/.ssh`, `.env`, `~/.git-credentials`, `~/.config`, `AppData\Roaming`, and unapproved hosts by default. | **CONFIRMED** — [Sandbox Docs](https://antigravity.google/docs/sandbox.md) |
| **Permission Hierarchy (`Deny > Ask > Allow`)** | Enforces strict precedence on top of `Request Review` / `Auto` / `Turbo` presets; supports per-project overrides and admin ceilings on Workspace. | **CONFIRMED** — [Permissions Docs](https://antigravity.google/docs/permissions.md), bundled `plans-and-billing.md` |
| **Security Oversight Agent** | Google DeepMind runtime security layer (neuro-symbolic: symbolic rules + selective AI reasoning) inspecting high-risk proposed agent actions (unexpected network calls, unauthorized files, dangerous command flags) *before* execution. | **CONFIRMED** — [DeepMind](https://deepmind.google) / official security write-ups |
| **Fail-Closed Policy Hooks** | While user/workspace `hooks.json` errors fail-open to avoid breaking local work, **organization-required `PreToolUse` hooks, sandbox host-execution refusals, and MCP/SDK policy hooks strictly fail-closed**. | **CONFIRMED** — bundled `hooks.md` |
| **Hardcoded Local File Protections** | Agents cannot directly read `<configDir>/config.json` or raw sidecar logs from disk in normal sessions (must use allowlisted read-only LS RPCs). | **CONFIRMED** — bundled `automation/SKILL.md` |
| **Loopback CSRF Protection** | Local Language Server HTTP+JSON APIs require per-session CSRF tokens (`x-antigravity-csrf-token` / `x-codeium-csrf-token`). | **CONFIRMED** — bundled `conversations/SKILL.md`, `automation/SKILL.md` |
| **Browser Isolation & Allowlist** | Browser subagent lacks shell/filesystem access; domain allowlists and JS execution policies restrict web actions. | **CONFIRMED** — bundled `browser` spec, [Browser Docs](https://antigravity.google/docs/ide/browser.md) |
| **Workspace Admin Fail-Closed Defaults** | **Hosted Remote Agents** default **OFF** for Workspace orgs; third-party models and spending limits require explicit admin enablement in `gemini.admin.google.com`. | **CONFIRMED** — bundled `plans-and-billing.md` |
| **Automation Opt-In Gate** | Newly created scheduled automations start **DISABLED** and require explicit human approval before running unattended. | **CONFIRMED** — bundled `automation/SKILL.md` |
| **Encryption in Transit & At Rest** | Standard TLS in transit and Google Cloud encryption at rest on cloud infrastructure; encrypted relay for Remote Control; OpenSSH for SSH hosts. | **CONFIRMED** (TLS/cloud/OpenSSH/relay) — Google Cloud & [SSH Docs](https://antigravity.google); **UNKNOWN** (local disk transcript encryption by app itself) |

### 8.3 Documented Risks & Threat History (Third-Party Research)

- **Indirect Prompt Injection & Tool-Boundary Risks:** Independent security researchers previously reported edge cases involving indirect prompt injection (via untrusted files/web pages) chained with helper/search flags (such as `find_by_name` / `fd` flags) and browser subagent data handling. Google mitigates these through ongoing tool-boundary patches, OS sandboxing, permission rules, and the Security Oversight Agent. **CONFIRMED** (disclosed third-party reports) — [PromptArmor](https://promptarmor.com), [Rogue Security](https://rogue.security), [CSO Online](https://csoonline.com).
- **MCP / Plugin Trust:** Local Stdio MCP servers and `hooks.json` shell commands execute with host process permissions unless constrained; users should only install trusted plugins/MCP servers. **INFERRED** — directly follows from documented `command` execution in bundled `hooks.md` and `mcp_servers.md`.
- **Risk of `Turbo` Preset:** Turning on `Turbo` disables the terminal sandbox and bypasses most approval prompts—unsafe for untrusted repos or web browsing. **CONFIRMED** — [Sandbox Docs](https://antigravity.google/docs/sandbox.md).

---

## 9. Desktop App Feature Checklist

Use this checklist as a reference when designing or comparing a desktop agentic workbench (like **Crenel**):

- [x] Standalone cross-platform Electron desktop app (macOS, Windows, Linux)
- [x] Dual UI layouts (`Software Engineering` & `Knowledge Work`)
- [x] Collapsible left sidebar (New Conversation, Projects, Scheduled Tasks, Plugins, Settings, Account)
- [x] Project-level settings overrides on top of global settings
- [x] Chat canvas with live focus pill, step checklist, collapsible thoughts/tools, and inline cards
- [x] Composer with `@` mentions, `/` slash commands, drag-and-drop media, floating pill, model/thinking selector
- [x] Voice Mode (Gemini Live two-way voice + non-destructive voice approvals)
- [x] Right-hand **Overview** panel (`Review`, `Files`, `Terminal`, `Browser`, `Plugins >`, `Artifacts` count badge, live `Pull Requests`, `Subagents`, `Background Tasks`)
- [x] Side-panel tabs & **Split View** (Right / Down)
- [x] Command palette (`Cmd/Ctrl+Shift+P`), conversation search (`Cmd/Ctrl+K`), file quick-open (`Cmd/Ctrl+P`)
- [x] Built-in **Review** diffs & plan approval policies (`Request review` vs `Always proceed`)
- [x] Built-in **Terminal** pane + `@` terminal mentions
- [x] Built-in **Browser** + isolated CDP browser subagent + domain allowlist + JS policy
- [x] Persistent **Artifacts** (Markdown, Mermaid, HTML widgets, PDF export, `Cmd/Ctrl+F` search, auto-refresh)
- [x] Subagents (`inherit` / `share` worktree / `branch`) with reactive wakeup & **Swarm** mode (`/swarm`)
- [x] Scheduled cron automations (`CRON_TZ`, disabled by default, test-run permission recording, **Runs** & logs)
- [x] Plugins Marketplace + Installed (`Plugins`, `Skills & Rules`, `Custom Agents`, `MCP Servers`)
- [x] Hierarchical **Rules** (24 KB per-file cap, 20k-token budget, deduplication) & progressive-disclosure **Skills**
- [x] Lifecycle **Hooks** (`SessionStart`, `PreInvocation`, `PostInvocation`, `PreToolUse`, `PostToolUse`, `Stop`)
- [x] MCP support (**Stdio** + **Streamable HTTP**) & interactive **MCP Apps**
- [x] Interactive UI **Sidecars** (`sidecar://` pills)
- [x] Custom **Theme Plugins** (`/theme`, Light / Dark / System)
- [x] Local **Conversation Management API** (Connect-RPC HTTP+JSON + CSRF token)
- [x] Auto-resume active chats after restart/update & unlimited local history
- [x] Context compaction (`/compact`) & `/learn` persistence
- [x] OS-native **Terminal Sandbox** (Seatbelt / Namespaces / AppContainer) + `Deny > Ask > Allow`
- [x] **Security Oversight Agent** runtime checks & fail-closed org hooks
- [x] **Connect over SSH** to 64-bit Linux hosts (dedicated window, persistent server)
- [x] **Remote Control** (QR-paired encrypted relay to Mobile/Web) & **Hosted Remote Agents**
- [x] Multi-tier accounts (Free, AI Plus, Pro, Ultra, Team Standard/Premium, Workspace PAYG, GCP PAYG, Enterprise) + personal Gemini BYOK

---

## 10. What Could Not Be Verified (`UNKNOWN` / Gaps)

1. **Exact backend runtime source language:** Google ships a compiled platform binary (`localharness` in the Python SDK) and does not officially publish whether the desktop backend/language server is written in Go, Rust, C++, or another language.
2. **Exact frontend UI framework inside Electron:** Public docs confirm HTML/CSS/TypeScript rendering inside Electron, not the specific component library (e.g., React vs. internal toolkit).
3. **Exact numeric quotas, token caps, and context-window sizes per plan/model:** Google describes quota as work-based with 5h/weekly cycles (consumer) or per-seat/PAYG pools (Workspace), without publishing hard token numbers per tier.
4. **Exact current regional pricing** for **Google AI Plus**, **Team Standard**, and **Team Premium** (varies by region and promotional rollout; always verify live at `antigravity.google/docs/plans.md` and `workspace.md`).
5. **Exact cloud data retention window (days)** for personal vs. Workspace/Enterprise conversation logs (governed by Google Privacy Policy / Additional Terms / Cloud DPA, not stated in product docs snippets).
6. **Exact internal local database format:** Older/third-party write-ups cite `.pb` files under `~/.gemini/antigravity/conversations/`, which was not confirmed for current `v2.43.x` desktop builds.
7. **Whether local transcripts/artifacts on disk are app-encrypted at rest** (beyond standard OS full-disk encryption).
8. **Exact complete toggle-by-toggle screenshot inventory** of every minor sub-setting inside `System` and `Privacy` (which shifts across `v2.33`–`v2.43` releases), and exact UI skeleton/shimmer/empty-state text strings.
9. **Exact `MAX_INVOCATIONS` / `MAX_FORCED_INVOCATIONS` loop caps** and the exact **automatic compaction token threshold**.
10. **Exact wire-level cryptographic protocol / key-exchange details** for the Mobile/Web Remote Control encrypted relay and mobile push notifications (search summaries note encrypted WebRTC/cloud relay without full protocol specs).
11. **Minimum & recommended RAM/disk hardware specs** for running the Desktop App locally.
12. **Internal protobuf schema** between the local Language Server and Google's cloud model APIs.
13. **Whether any built-in automatic hidden cross-chat vector/fact memory exists** outside explicit Rules, Skills, Plugins, Transcripts, `/learn`, and MCP servers (official automation docs state scheduled runs start with zero memory of prior runs).

---

## 11. Sources Used

### Primary Official Sources
- Features docs: `https://antigravity.google/docs/features/`
- Settings docs: `https://antigravity.google/docs/settings/`
- Changelog: `https://antigravity.google/docs/changelog.md`
- Plans & Billing: `https://antigravity.google/docs/plans.md`, `workspace.md`, `pay-as-you-go.md`, `enterprise.md`
- Models: `https://antigravity.google/docs/models.md`
- Sandbox & Permissions: `https://antigravity.google/docs/sandbox.md`, `permissions.md`
- Browser & Remote/SSH: `https://antigravity.google/docs/ide/browser.md`, `antigravity.google` SSH / Remote / Mobile / Releases pages
- DeepMind Security Oversight references: `https://deepmind.google`
- Bundled official documentation inside this Antigravity installation:
  - `builtin/skills/antigravity_guide/` (`SKILL.md`, `references/app.md`, `ide.md`, `cli.md`, `sdk.md`, `plans-and-billing.md`)
  - `builtin/skills/agy-customizations/` (`SKILL.md`, `docs/rules.md`, `skills.md`, `hooks.md`, `plugins.md`, `mcp_servers.md`)
  - `builtin/skills/conversations/SKILL.md`
  - `builtin/skills/automation/SKILL.md`

### Secondary / Third-Party Sources (Gap-Filling & Threat History Only)
- PromptArmor, Rogue Security, CSO Online (disclosed indirect prompt-injection & tool-boundary research reports)
- CloudZero / Nxcode / ToolColumn / SwapBiswas summaries (consumer pricing/context references; always flagged to double-check against live `antigravity.google` docs)
