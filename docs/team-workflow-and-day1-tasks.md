# Crenel Core — 2-Person Team Plan, Git Workflow & Day 1 Tasks

> **Team:** 2 developers working in parallel with **zero file overlap** and **Team Lead PR review before every merge into `main`**.
>
> - **Member A (Team Lead / Reviewer):** Owns `crates/`, `proto/`, `apps/desktop/src-tauri/`, CI, architecture contracts, and **approves + merges all PRs**.
> - **Member B (Frontend & UX Engineer):** Owns `apps/desktop/src/` (React 19, TypeScript, Tailwind v4, themes, 3-pane layout, **Overview Bar**, Chat Canvas, Settings, Artifacts/Diff/Terminal/Browser views).
>
> **Companion Docs:** [`crenel-core-master-plan.md`](./crenel-core-master-plan.md) · [`antigravity-research.md`](./antigravity-research.md)

---

## 1. Git Branching & PR Review Workflow

### 1.1 Branch Naming Convention

| Branch | Purpose | Who Creates / Pushes | Who Merges |
| :--- | :--- | :--- | :--- |
| `main` | Always-working, buildable baseline (protected) | Nobody directly (PR only) | **Team Lead only** |
| `feat/l<N>-core-<topic>` | Member A (Team Lead) backend/Rust/Tauri/proto work | Member A | Member A (after self-check + CI green) |
| `feat/l<N>-ui-<topic>` | Member B frontend/React/UI/theme work | Member B | **Member A ONLY (after code review)** |
| `fix/<short-name>` | Bug fixes | Either dev | **Member A** |
| `docs/<short-name>` | Plan/documentation updates | Either dev | **Member A** |

### 1.2 Golden Parallel Rules (Zero Merge Conflicts)
1. **Strict Folder Ownership:**
   - **Member A owns:** `crates/**`, `proto/**`, `apps/desktop/src-tauri/**`, `.github/**`, root `Cargo.toml`.
   - **Member B owns:** `apps/desktop/src/**`, `apps/desktop/index.html`, `apps/desktop/package.json`, `apps/desktop/vite.config.ts`, `apps/desktop/tsconfig.json`.
   - **Shared contract file (`apps/desktop/src/lib/ipc-contract.ts`):** Member A defines & freezes types for each Level first; Member B codes UI against mocked data matching that exact contract, then swaps mocks for live Tauri IPC at Level integration!
2. **Pull & Rebase Daily:** Before opening a PR, always run `git fetch origin && git rebase origin/main`.
3. **Small PRs:** Keep every PR focused (target **< 400 lines changed** where possible, 1 task = 1 PR) so review stays fast.
4. **Never commit secrets:** Zero API keys, tokens, `.env` files, or local `crenel.db` files ever committed.
5. **Squash Merge Only:** Keep `main` history clean (1 PR = 1 clean commit).

### 1.3 Team Lead GitHub Setup (Do Once in GitHub Web UI)
Go to **GitHub → `pavanreddyx7/Crenel` → Settings → Branches → Add branch protection rule** for `main`:
- [x] **Require a pull request before merging** (Required approvals: `1`)
- [x] **Require status checks to pass before merging** (enable once L0 CI workflow is pushed)
- [x] **Require branches to be up to date before merging**
- [x] **Do not allow bypassing** (optional once teammate is added as Collaborator)
- Add Member B under **Settings → Collaborators → Add people** (Write access, NOT Admin).

### 1.4 Team Lead PR Review Checklist (Before Clicking Merge)
- [ ] **Scope check:** PR only touches files owned by that branch (no accidental edits to `crates/` from a UI branch or vice versa).
- [ ] **Build & tests pass:** `cargo check` / `cargo test` (backend) and `pnpm tsc --noEmit` / `pnpm build` (frontend).
- [ ] **Security check:** No hardcoded keys, no unsafe `dangerouslySetInnerHTML` without `rehype-sanitize`, no unsandboxed shell calls, no bypassed permissions.
- [ ] **Theme check (UI PRs):** Uses CSS variables (`--bg-base`, `--accent`, etc.) so **both** Dark (*Crimson Red Team*) and Light (*Obsidian Teal*) modes work — zero hardcoded colors!
- [ ] **UX check (UI PRs):** Loading, empty, and error states handled; matches **Overview** bar layout.
- [ ] **Tested locally** on Kali Linux (or verified build + screenshot attached to PR).

---

## 2. Full Parallel Level Split (Level 0 → Level 5)

| Level | Timeline | Member A — Team Lead (Rust / Core / IPC / Security) | Member B — Frontend / UX (React / TS / Tailwind) | End-of-Level Integration Gate |
| :---: | :---: | :--- | :--- | :--- |
| **L0** | Week 1–2 | Cargo workspace, `creneld` daemon stub, Tauri v2 shell (`src-tauri/`), IPC `Ping`/`Health`/`Theme`, CI workflow, Kali `.deb`/`.AppImage` smoke build, freeze `ipc-contract.ts` | Vite + React 19 + Tailwind v4 setup, **Crimson Red Team Dark** + **Obsidian Teal Light** CSS tokens, Owl logo auto-switch, resizable **3-pane layout** (Sidebar / Chat / **Overview Bar**), empty Welcome screen | Launches on Kali (X11/Wayland) `< 1s`, `< 100 MB` idle RAM, live `creneld` health ping green, Dark ↔ Light toggle works |
| **L1** | Week 3–5 | `crenel-vault` (`libsecret` + `vault.enc`), `crenel-llm` (**OpenAI/Codex, Claude, Gemini, DeepSeek, OpenRouter, Ollama**), SSE streaming, `crenel-dlp` redactor, `Test Key`, token/cost metering, fallback chains | **Settings → Models & API Keys** UI (add/edit/delete/test keys), **Model & Effort Picker** (`Ctrl+/`), **Usage & Cost** badge + charts, onboarding API-key card, error states (`401`/`429`/offline) | Both devs chat live with Codex, Claude, Gemini, DeepSeek & Ollama; zero plaintext keys on disk; DLP masks secrets |
| **L2** | Week 6–8 | `crenel-storage` (SQLite WAL + FTS5 + `transcript.jsonl`/`transcript_full.jsonl`), auto-resume, `/compact` compaction, `ArtifactService`, local Connect-RPC HTTP+JSON API + CSRF token | Virtualized **Chat Canvas** (Markdown, collapsible Thoughts, step checklist, focus pill), **Smart Composer** (`@`, `/`, attachments), **Artifacts** reader (Mermaid, sandboxed HTML iframe, `Ctrl+F`, PDF export), sidebar search (`Ctrl+K`) | Long chat compacts cleanly, restarts resume exact thread, Artifacts render & refresh live |
| **L3** | Week 9–12 | `crenel-policy` (`bwrap` Linux sandbox + `Deny>Ask>Allow`), `crenel-audit` SHA-256 chain, `crenel-pty` (`portable-pty`), `crenel-browser` (Chromium CDP sidecar), built-in tools (`read/write/edit/search/run_command`), **Orchestrator Mode** | **Overview → Files** (tree, Git badges, Monaco viewer, `Ctrl+P`), **Review** (Monaco diff + inline comments + **Approval Queue**), **Terminal** (`xterm.js` multi-tab, `Ctrl+J`), **Browser** viewport + allowlist bar, **Settings → Permissions & Browser** | End-to-end coding task: edit → Review diff → sandboxed Terminal → Browser check → Approval gate → verified audit chain |
| **L4** | Week 13–16 | Subagent coordinator (`inherit`/`share`/`branch`), reactive wakeup, `/swarm`, `crenel-custom` (**Rules** 24KB/20k budget, **Skills**, **Plugins**, `hooks.json`), **MCP client** (Stdio + Streamable HTTP), `crenel-scheduler` (`CRON_TZ`, disabled-by-default) | **Overview → Subagents & Background Tasks** live sections, **Split View** (`Ctrl+D`), **Plugins `>`** drawer (Installed / Skills & Rules / Agents / MCP), **Scheduled Tasks** dashboard + `<automation-card>` + Enable review modal, `/theme` preview | 2 parallel subagents on different models visible in Split View; MCP tool + custom Skill + Hook work; cron stays disabled until approved |
| **L5** | Week 17–19 | Security self-audit, Kali diagnostics (`bwrap`/Wayland check), backup/restore, signed `.deb`/`.AppImage` release, Stage 2 Go gRPC seam test | **Knowledge Work** layout, full **Command Palette** (`Ctrl+Shift+P`), shortcut rebinding UI, polish animations/accessibility/responsive resize, Stage 2 pluggable Overview tab slot | Daily-driver v1.0 release on Kali Linux; ready for **Stage 2: Crenel Security** plug-in |

---

## 3. TODAY'S TASKS — Day 1 (Level 0 Kickoff)

Both branches are **already created from `main`**:
- **Member A (Team Lead):** `feat/l0-core-foundation`
- **Member B (Frontend / UX):** `feat/l0-desktop-ui-shell`

---

### PLAN A — Member A (Team Lead: Architecture, Rust Core & Contracts)

**Branch:** `feat/l0-core-foundation`
```bash
git checkout feat/l0-core-foundation
```

**Goal Today:** Freeze the Day-1 contract between Rust & React, set up the Rust Cargo workspace + Tauri v2 shell skeleton (`src-tauri/`), verify Kali Linux build prerequisites, and set up branch protection + CI skeleton.

#### Today's Detailed Checklist (Member A)
1. **Verify Kali Linux / Dev Toolchain (15 min)**
   - Run the Day-1 `apt install` dependencies from [`crenel-core-master-plan.md` §2](./crenel-core-master-plan.md#kali-linux-day-1-dev-prerequisites).
   - Confirm versions: `rustc --version`, `cargo --version`, `node -v`, `pnpm -v`, `bwrap --version`, `which chromium`.
2. **Initialize Root Workspace & `crates/` Skeleton (45 min)**
   - Create root `Cargo.toml` (workspace) with initial members:
     - `crates/crenel-core` (lib stub)
     - `crates/crenel-llm` (lib stub — define empty `LlmProvider` trait & `ProviderId` enum: `OpenAi`, `Anthropic`, `Gemini`, `DeepSeek`, `OpenRouter`, `Custom`, `Ollama`)
     - `crates/crenel-vault` (lib stub)
     - `crates/crenel-storage` (lib stub)
     - `crates/crenel-policy` (lib stub)
     - `crates/creneld` (binary stub printing version + listening health stub)
   - Verify `cargo check --workspace` passes cleanly with zero errors.
3. **Initialize Tauri v2 Shell (`apps/desktop/src-tauri/`) (45 min)**
   - Create `Cargo.toml`, `tauri.conf.json` (window title `"Crenel"`, dark initial bg `#0E080A`, min size `1024x680`, identifier `dev.crenel.desktop`).
   - Add `src/main.rs` & `src/lib.rs` exposing **3 initial Tauri commands**:
     - `health_check() -> { ok: bool, version: String, os: String, arch: String, bwrap_available: bool }`
     - `get_app_paths() -> { config_dir: String, data_dir: String, cache_dir: String }` *(XDG-compliant)*
     - `set_native_theme(mode: "dark" | "light" | "system")`
   - Generate app icons from `assets/logos/crenel-dark-crimson-red.png` (`pnpm tauri icon ...` — put icons in `src-tauri/icons/`).
4. **Freeze Day-1 IPC Contract (`proto/crenel.md` or `apps/desktop/src/lib/ipc-contract.ts`) (30 min)**
   - Document & commit the exact TypeScript interfaces Member B will code against: `HealthStatus`, `AppPaths`, `ThemeMode`, `ProjectSummary`, `ConversationSummary`, `OverviewTabId`, `ProviderId`.
   - Post message to Member B once pushed: *"Contract frozen on `feat/l0-core-foundation`."*
5. **Create Basic GitHub Actions CI (`.github/workflows/ci.yml`) (30 min)**
   - Job 1 (`rust`): `cargo check --workspace` + `cargo test --workspace` on `ubuntu-latest` (installing Tauri GTK/WebKit deps).
   - Job 2 (`frontend`): `pnpm install` + `pnpm tsc --noEmit` + `pnpm build` (runs once Member B merges `apps/desktop/package.json`).
6. **GitHub Admin Setup (10 min)**
   - Add Member B as Collaborator.
   - Enable branch protection rule on `main` (require 1 PR approval).
7. **End-of-Day Push & PR**
   - `git add . && git commit -m "feat(l0): init Rust workspace, Tauri shell, XDG paths, IPC contract, CI"`
   - `git push origin feat/l0-core-foundation`
   - Open PR → `main`, verify CI passes, merge cleanly!

**Files Member A Touches Today:**
- `Cargo.toml`, `crates/**`, `apps/desktop/src-tauri/**`, `.github/workflows/ci.yml`, `proto/README.md`
- **Do NOT touch:** `apps/desktop/src/**` (except leaving contract doc in `proto/ipc-contract.md` if Member B already started `src/`).

**Member A Done Criteria:**
- [ ] `cargo check --workspace` passes on Kali Linux / dev machine.
- [ ] `health_check`, `get_app_paths`, and `set_native_theme` commands defined.
- [ ] Icons generated from official Crenel Dark Owl logo.
- [ ] IPC contract written & shared with Member B.
- [ ] Branch protection enabled on `main` and PR merged to `main`.

---

### PLAN B — Member B (Frontend / UX Engineer: UI Shell, Themes & Overview Bar)

**Branch:** `feat/l0-desktop-ui-shell`
```bash
git checkout feat/l0-desktop-ui-shell
```

**Goal Today:** Build the pixel-clean **Crenel React 19 + TypeScript + Tailwind v4** desktop UI shell matching the **Overview** bar reference screenshot — with **both official themes**, **Owl logo auto-switching**, **resizable 3-pane layout**, and **Welcome / Empty state** using clean mock data until Member A's Tauri IPC merges.

#### Today's Detailed Checklist (Member B)
1. **Scaffold Frontend App (`apps/desktop/`) (30 min)**
   - Initialize React 19 + TypeScript + Vite + Tailwind CSS v4 inside `apps/desktop/`.
   - Install UI deps: `lucide-react`, `zustand`, `react-resizable-panels`.
   - Copy logos into `apps/desktop/public/logos/`:
     - `crenel-dark-crimson-red.png`
     - `crenel-light-obsidian-teal.png`
   - Verify `pnpm dev` and `pnpm build` run cleanly.
2. **Implement Dual Official Theme Tokens (`src/styles/themes.css`) (30 min)**
   - Add exact CSS variables from [`crenel-core-master-plan.md` §6.1](./crenel-core-master-plan.md#61-official-dual-brand-themes-exact-css-tokens):
     - `[data-theme="dark"]` → **Crimson Red Team** (`#0E080A`, `#161013`, `#F5F0F1`, `#F43F5E`)
     - `[data-theme="light"]` → **Obsidian Teal** (`#F8FAFC`, `#FFFFFF`, `#0D0E10`, `#0D9488`)
   - Create a Zustand `useThemeStore` with `dark` | `light` | `system` persisted to `localStorage`, plus a crisp header/sidebar toggle (`Ctrl+Shift+T`).
   - **Rule:** ZERO hardcoded hex colors inside components — use semantic tokens (`var(--bg-surface)`, `var(--accent)`, etc.) everywhere!
3. **Build Resizable 3-Pane Desktop Shell (`src/app/AppShell.tsx`) (45 min)**
   - **Top slim title/header bar:** Sidebar toggle (`[=]`), **Owl logo** (auto-swaps Dark ↔ Light!) + `Crenel`, active project/chat breadcrumb, right icons (`Split`, `Search`, `Overview toggle`).
   - **Left Sidebar (`src/components/sidebar/Sidebar.tsx`):**
     - `+ New Conversation` button
     - `Projects` list (collapsible mock repos with gear icon)
     - `Scheduled Tasks` & `Plugins` nav items
     - Bottom bar: `Settings` button + Dark/Light toggle button
   - **Center Area (`src/components/chat/WelcomeView.tsx`):**
     - Centered **Owl Logo**, *"What should we build?"* heading, subtitle *"Local-first multi-model agent workspace"*
     - Polished **Composer box** (textarea + `@`, `/`, attach icon, mock model dropdown showing `OpenAI Codex / Claude / Gemini / DeepSeek / Ollama`, send arrow)
     - 4 quick action pills: `[+ Open Folder]`, `[/plan Plan Feature]`, `[Configure API Keys]`, `[Browse Plugins]`
   - **Right Overview Panel (`src/components/overview/OverviewPanel.tsx`):**
     - Match [`assets/references/overview-bar-reference.png`](../assets/references/overview-bar-reference.png) cleanly!
     - Header: `Overview` + `⋮` overflow icon
     - Rows with crisp Lucide icons & optional badge counts:
       - `Review` *(badge `0`)*
       - `Files`
       - `Terminal`
       - `Browser`
       - `Plugins` *(with right chevron `>`)*
     - Divider + `Artifacts` *(count badge `1`)* → mock item `Crenel Core Plan`
     - Collapsible toggle via `Ctrl+Alt+O` / `Cmd+Option+O`.
4. **Build Mock Data & Placeholder Side Tab Panel (30 min)**
   - Create `src/lib/ipc-mock.ts` (cleanly typed so swapping in Tauri `invoke(...)` takes 5 minutes at end of Day 1!).
   - Clicking any row in `Overview` (`Review`, `Files`, `Terminal`, `Browser`, `Plugins`, `Artifacts`) opens a clean placeholder side tab with a descriptive empty state (no broken blank views!).
5. **Keyboard Shortcuts Hook (`src/lib/useShortcuts.ts`) (15 min)**
   - Wire: `Ctrl/Cmd+B` (toggle left sidebar), `Ctrl+Alt+O` / `Cmd+Opt+O` (toggle Overview panel), `Ctrl+Shift+T` (toggle Dark ↔ Light theme).
6. **End-of-Day Push & PR for Team Lead Review**
   - Verify `pnpm tsc --noEmit` and `pnpm build` pass with zero errors.
   - Take **2 screenshots**: (1) Dark Mode (*Crimson Red Team*), (2) Light Mode (*Obsidian Teal*).
   - `git add . && git commit -m "feat(l0-ui): 3-pane shell, dual brand themes, Overview bar, welcome view"`
   - `git push origin feat/l0-desktop-ui-shell`
   - Open PR → `main`, attach both screenshots, and assign **Member A (Team Lead)** as Reviewer! **Do NOT self-merge.**

**Files Member B Touches Today:**
- `apps/desktop/package.json`, `apps/desktop/index.html`, `apps/desktop/vite.config.ts`, `apps/desktop/tsconfig.json`, `apps/desktop/public/logos/**`, `apps/desktop/src/**`
- **Do NOT touch:** `crates/**`, `proto/**`, `apps/desktop/src-tauri/**`, `.github/**`, root `Cargo.toml`.

**Member B Done Criteria:**
- [ ] `pnpm tsc --noEmit && pnpm build` pass with zero warnings/errors.
- [ ] Dark Mode (*Crimson Red Team*) AND Light Mode (*Obsidian Teal*) both look sharp and swap the Owl logo automatically.
- [ ] Left Sidebar, Center Welcome/Composer, and Right **Overview Bar** resize, collapse, and respond to `Ctrl+B` / `Ctrl+Alt+O` / `Ctrl+Shift+T`.
- [ ] Clicking every Overview row shows a clean placeholder empty-state tab.
- [ ] PR opened against `main` with Dark + Light screenshots attached, waiting for Team Lead review.

---

## 4. End-of-Day Sync & Integration (15 min)
1. **Member A** merges `feat/l0-core-foundation` into `main`.
2. **Member A** reviews Member B's PR (`feat/l0-desktop-ui-shell`) using the checklist in §1.4, leaves any inline review comments, and approves/merges once clean.
3. **Quick Wire-Up Check (Tomorrow Start):** Run `pnpm tauri dev` from `main` — confirm the React UI renders inside the native Kali Linux Tauri window and displays live `health_check()` status badge!
4. **Kick off Day 2 (Level 0 Wrap → Level 1 Start):**
   - Branch `feat/l1-core-vault-llm` (Member A)
   - Branch `feat/l1-ui-models-settings` (Member B)
