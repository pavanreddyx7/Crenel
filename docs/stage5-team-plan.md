# Crenel Stage 5 (`v5.0`) — 3-Member Plan (Goose Deltas + Memory, Plugins & UX Depth)

> **Decision:** Keep **Crenel v4.0** (`main` = `3b6deaa`, **Tauri v2 + Rust + Go**, **44/44 Rust tests**, **11/11 Go `-race` tests**, **400 tools**, **Burp-lite Proxy**, **egress firewall**, **native tool-calling**, **HITL**, **live MCP**, **CSRF + CSP**, **per-engagement isolation**).  
> Instead of rebasing onto Electron-based upstream Goose (which would discard Stages 1–4), Stage 5 folds in the **genuine missing upgrades from `goose-to-crenel-edit-plan.md`** alongside the Stage 5 security-workbench roadmap.

---

## 1. Already Done vs. Adopted From Goose Plan

| Goose Plan Item | Status in Crenel `v4.0` | Stage 5 Action |
| :--- | :--- | :--- |
| Rust agent loop, MCP client, streaming, compaction, dual themes, Owl logos | **Already built** (lighter **Tauri v2**) | Polish only |
| DeepSeek `reasoning_content` outbound strip | **Already built** (`crates/crenel-llm/src/lib.rs:416`) | Keep tested |
| `crenel-dlp`, `bwrap` sandbox, SHA-256 audit chain, strict Artifact CSP | **Already built** | Keep tested |
| Go Tool Fabric, Podman/Docker runner, egress firewall, 400 tools, Burp-lite Proxy | **Already built** | Deepen Proxy & Reporting |
| Native tool-calling, HITL pause/resume, live MCP, parallel subagents | **Already built** | Wire `MAX_INVOCATIONS` + budget cap |
| **Daily `$` budget hard-stop + `MAX_INVOCATIONS=50`** | Fields exist in `crenel-core`, **not enforced** | **Adopt (Pavan — S5-P1a)** |
| **Permission presets (`Request Review` / `Auto` / `Turbo`)** | Not yet wired | **Adopt (Pavan — S5-P1b)** |
| **3-group Settings (`Preferences` / `Agent` / `System`) + `Global \| Project` toggle** | Flat Settings page | **Adopt (Pavan — S5-P1c)** |
| **Apache-2.0 / license audit (`cargo deny` / `CHANGES.md` if porting)** | Not yet in CI | **Adopt (Pavan — S5-P1d)** |
| **Resizable 3-pane layout + Split View (`Ctrl+D`)** | Fixed panes | **Adopt (Divith — S5-P2a)** |
| **Monaco DiffEditor + `notify` file watcher (`Files` & `Review`)** | Basic viewer/diff | **Adopt (Divith — S5-P2b)** |
| **Expanded provider presets (Groq, Mistral, Fireworks, Together, LM Studio, vLLM, Azure OpenAI)** | 7 providers | **Adopt (Chiaythanya — S5-P3a)** |

---

## 2. Team Roster & Zero-Overlap Ownership (Stage 5)

| Member | Role | Planned Branch | Primary Focus |
| :--- | :--- | :--- | :--- |
| **Pavan** | **Team Lead (Policy, Trust & Reports)** | `feat/s5-pavan-governance-trust` | **S5-P1:** Budget hard-stop (`$5` warn / `$20` cap) & `MAX_INVOCATIONS=50`, `Request Review` / `Auto` / `Turbo` presets, 3-group `Global \| Project` Settings reorg, Ed25519 plugin/skill signing + `wasmtime` sandbox, compliance reports (OWASP/PCI-DSS v4/SOC 2), `cargo deny` CI check |
| **Divith** | **Desktop UX, Proxy & Graph Engineer** | `feat/s5-divith-ux-proxy-graph` | **S5-P2:** `react-resizable-panels` 3-pane layout + Split View (`Ctrl+D`), Monaco DiffEditor + `notify` file watcher, Burp-lite WebSocket inspection + Repeater diff + Intruder-lite (scope-gated), Interactive Attack-Path Graph UI (zoom/pan/filter), 10k+ findings virtualized table |
| **Chiaythanya** | **LLM Providers, Memory & Browser Engineer** | `feat/s5-chiaythanya-providers-memory` | **S5-P3:** Extra provider presets (Groq, Mistral, Fireworks, Together, LM Studio, vLLM, Azure OpenAI, optional Bedrock/Vertex), `sqlite-vec` hybrid FTS5+vector memory search, Structured Engagement Graph query tools for agents, CDP screenshot capture → encrypted Evidence Vault, opt-in sanitized Cross-Engagement Learning |

### Strict File Ownership Matrix

| Owner | Exclusive Paths | Do NOT Edit |
| :--- | :--- | :--- |
| **Pavan (Team Lead)** | `crates/crenel-core/**`, `crates/crenel-policy/**`, `crates/crenel-audit/**`, `crates/crenel-plugin/**` *(new)*, `crates/creneld/src/main.rs`, `crates/creneld/src/s3_hardening.rs`, `apps/desktop/src/components/SettingsPanel.tsx`, `.github/workflows/**`, `docs/tasks/s5-pavan.md` | `services/tool-fabric-go/**`, `crates/crenel-llm/**`, `apps/desktop/src/components/ProxyPanel.tsx` |
| **Divith** | `services/tool-fabric-go/**`, `apps/desktop/src/App.tsx`, `apps/desktop/src/components/OverviewPanels.tsx`, `apps/desktop/src/components/ProxyPanel.tsx`, `apps/desktop/src/components/SecurityHubPanel.tsx`, `apps/desktop/package.json`, `docs/tasks/s5-divith.md` | `crates/crenel-llm/**`, `crates/crenel-storage/**`, `crates/creneld/src/main.rs` |
| **Chiaythanya** | `crates/crenel-llm/**`, `crates/crenel-storage/**`, `crates/creneld/src/s3_agent.rs`, `crates/creneld/src/s3_browser.rs`, `apps/desktop/src/components/AgentModePanel.tsx`, `docs/tasks/s5-chiaythanya.md` | `services/tool-fabric-go/**`, `apps/desktop/src/components/SettingsPanel.tsx`, `crates/crenel-plugin/**` |

---

## 3. Detailed Task Breakdown

### 👤 Pavan — Team Lead (`feat/s5-pavan-governance-trust`)
1. **Budget Hard-Stop & Loop Guard (`S5-P1a`)**
   - Enforce `daily_budget_warn_usd` (soft warning SSE event + UI banner) and `daily_budget_cap_usd` (hard stop before outbound cloud call; local Ollama/LM Studio/vLLM unaffected).
   - Enforce `MAX_INVOCATIONS` (default `50`, user-editable in Settings) per autonomous agent run in `creneld`.
2. **Permission Presets (`S5-P1b`)**
   - Add `PermissionPreset`: **`Request Review`** (default), **`Auto`** (safe reversible auto), **`Turbo`** (unsandboxed, requires explicit warning banner confirmation).
   - Preserve strict `Deny > Ask > Allow` invariant in every preset.
3. **3-Group Settings Reorg + `Global | Project` Toggle (`S5-P1c`)**
   - Organize `SettingsPanel.tsx` into **Preferences** (`General`, `Appearance`, `Shortcuts`), **Agent** (`Models & API Keys`, `Orchestrator`, `Usage & Budgets`, `Permissions`, `Browser`), and **System** (`Notifications`, `Engagements`, `Privacy & Audit`, `Diagnostics`).
4. **Ed25519 Signed Plugins & WASM Runtime (`S5-P1d`)**
   - Add `crates/crenel-plugin` for Ed25519 signature verification of plugins/skills/rule packs (reject unsigned/tampered bundles unless explicit dev override enabled).
   - Add `wasmtime` capability-gated host for third-party parsers/plugins (no ambient FS, no unscoped network, fuel/memory limits) + `crenel plugin keygen/sign/verify` CLI helpers.
5. **Compliance Reports & License Audit (`S5-P1e`)**
   - Export HTML/PDF-ready executive + technical reports mapped to **OWASP Top 10, OWASP API Top 10, PCI-DSS v4, SOC 2, CWE** with SHA-256 evidence digests.
   - Add `cargo deny` / license check job to `.github/workflows/ci.yml` (and document Apache-2.0 attribution in `CHANGES.md` if any code is ported from Goose).

### 👤 Divith — Desktop UX, Proxy & Graph (`feat/s5-divith-ux-proxy-graph`)
1. **Resizable 3-Pane Shell & Split View (`S5-P2a`)**
   - Replace fixed pane widths with `react-resizable-panels` (persisted in `localStorage`).
   - Add **Split View (`Ctrl+D`)** so two tabs (e.g., Chat + Review, or two parallel Subagents) sit side-by-side.
   - Add `notify`-based workspace file watcher endpoint hook + live tree refresh in `Files`.
2. **Monaco DiffEditor in `Review` (`S5-P2b`)**
   - Upgrade `Review` to side-by-side & unified diff viewer with inline comment → send to chat + hunk approval.
3. **Deep Burp-Lite Proxy & Repeater (`S5-P2c`)**
   - WebSocket message inspection & replay in `services/tool-fabric-go/proxy.go` + `ProxyPanel.tsx`.
   - Repeater response diff view + scope-gated, rate-limited Intruder-lite.
   - One-click **Send to Repeater / Create Finding / Ask Agent (DLP-redacted)**.
4. **Interactive Attack-Path Graph & 10k+ Findings Table (`S5-P2d`)**
   - Zoom/pan/filter nodes (`asset`, `service`, `endpoint`, `identity`, `finding`) with click-to-inspect linked evidence/traffic.
   - Virtualized findings table + saved filter views + bulk triage achieving `<200 ms` filtering on 10,000 synthetic findings.

### 👤 Chiaythanya — Providers, Hybrid Memory & Browser (`feat/s5-chiaythanya-providers-memory`)
1. **Expanded Provider Presets (`S5-P3a`)**
   - Add first-class presets to `crenel-llm` (all reusing the existing OpenAI-compatible/normalized streaming & native tool-calling pipeline): **Groq, Mistral, Fireworks, Together, LM Studio, vLLM, Azure OpenAI** (plus optional Bedrock/Vertex roadmap notes).
   - Keep `GET /api/models` showing **only connected/keyed or live-reachable local providers** (preserve `c96d6ab` behavior!).
   - Keep DeepSeek `reasoning_content` stripping test-covered across multi-turn tool calls.
2. **Hybrid FTS5 + `sqlite-vec` Memory (`S5-P3b`)**
   - Add semantic vector search alongside FTS5 over findings, transcripts, tool docs, and `SKILL.md` playbooks (local embedding option + BYOK embedding adapter).
   - Target `<100 ms` retrieval on 10k records.
3. **Engagement Graph Query Tools & Opt-In Learning (`S5-P3c`)**
   - Add read-only agent tools to query SQL/graph engagement state (*"unauthenticated endpoints linked to high-severity assets"*).
   - Add opt-in, **sanitized-only** Cross-Engagement Learning store (generalized false-positive rules only — physically separate from client raw findings, code, and credentials).
4. **CDP Screenshots → Evidence Vault (`S5-P3d`)**
   - Add screenshot capture in `s3_browser.rs` saving PNG digests straight into the active engagement's SHA-256 Evidence Vault, plus DOM/network capture routed through `:8080` MITM proxy.

---

## 4. Stage 5 Definition of Done (`v5.0.0` Gate)
- [ ] Daily `$` budget cap halts cloud LLM calls cleanly when reached; `MAX_INVOCATIONS=50` stops runaway loops.
- [ ] Permission presets (`Request Review`, `Auto`, `Turbo`) preserve `Deny > Ask > Allow`.
- [ ] Tampered/unsigned plugin fails to load; WASM plugin cannot escape granted capabilities.
- [ ] Hybrid FTS5 + vector search retrieves past findings/playbooks in `<100 ms`.
- [ ] 10,000 synthetic findings filter/sort in `<200 ms` in the UI.
- [ ] Resizable panes, Split View (`Ctrl+D`), and 3-group Settings pass Dark (*Crimson Red Team*) and Light (*Obsidian Teal*) visual checks.
- [ ] `cargo test --workspace`, `go test -race ./...`, `npm run build:desktop`, and `cargo deny` (license check) all green.
