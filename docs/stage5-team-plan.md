# Crenel Stage 5 (`v5.0`) — Solo Development Plan (Pavan)

> **Mode:** **Solo developer (Pavan)** — build sequentially directly on `main` (no team branches required).  
> **Baseline:** **Crenel v4.0** (`main` = `3b6deaa`, **Tauri v2 + Rust + Go**, **44/44 Rust tests**, **11/11 Go `-race` tests**, **400 tools**, **Burp-lite Proxy**, **egress firewall**, **native tool-calling**, **HITL**, **live MCP**, **CSRF + CSP**, **per-engagement isolation**).  
> **Scope:** Keeps everything already built in Crenel v4.0 (including DeepSeek `reasoning_content` stripping at `crates/crenel-llm/src/lib.rs:416`), adds the **genuinely missing upgrades from `goose-to-crenel-edit-plan.md`**, and completes the Stage 5 memory, plugin-trust, proxy, and reporting roadmap.

---

## Sequential Build Order (`S5-P1` → `S5-P4`)

### Phase `S5-P1` — Governance, Budget Caps & 3-Group Settings *(Start First — Small & High-Impact)*
1. **Daily `$` Budget Hard-Stop & Loop Guard**
   - Enforce `daily_budget_warn_usd` (soft warning SSE event + UI banner) and `daily_budget_cap_usd` (hard stop before outbound cloud LLM call; local Ollama/LM Studio/vLLM unaffected).
   - Enforce `MAX_INVOCATIONS` (default `50`, user-editable in Settings) per autonomous agent run in `crates/creneld/src/s3_agent.rs`.
2. **Permission Presets (`Request Review` / `Auto` / `Turbo`)**
   - Add `PermissionPreset` to `crenel-core` and `crenel-policy`:
     - **`Request Review`** (default): sandboxed safe auto, unsandboxed/outside asks.
     - **`Auto`**: safe reversible actions auto-approved.
     - **`Turbo`**: unsandboxed auto-run (requires explicit warning confirmation banner).
   - Strict invariant in every preset: **`Deny > Ask > Allow`**.
3. **3-Group Settings Reorg + `Global | Project` Toggle**
   - Reorganize `SettingsPanel.tsx` into:
     - **Preferences:** `General`, `Appearance`, `Shortcuts`
     - **Agent:** `Models & API Keys`, `Orchestrator`, `Usage & Budgets`, `Permissions`, `Browser`
     - **System:** `Notifications`, `Engagements`, `Privacy & Audit`, `Diagnostics`
4. **License Audit in CI**
   - Add `cargo deny` / license check to `.github/workflows/ci.yml` (plus `CHANGES.md` Apache-2.0 attribution note if any code is ever ported from Goose).

### Phase `S5-P2` — Expanded LLM Providers, Hybrid Memory & CDP Evidence
1. **Expanded Provider Presets (`crenel-llm`)**
   - Add first-class presets reusing the existing OpenAI-compatible streaming & native tool-calling pipeline: **Groq, Mistral, Fireworks, Together, LM Studio, vLLM, Azure OpenAI**.
   - Preserve connected-only model filtering in `GET /api/models` (`c96d6ab`) and DeepSeek `reasoning_content` stripping.
2. **Hybrid FTS5 + Vector Memory (`crenel-storage`)**
   - Add semantic vector search (`sqlite-vec` or lightweight local embedding index) alongside FTS5 over findings, transcripts, tool docs, and `SKILL.md` playbooks (target `<100 ms` retrieval).
3. **Engagement Graph Query Tools & Opt-In Learning**
   - Read-only agent tools to query SQL/graph engagement state (*"unauthenticated endpoints linked to high-severity assets"*).
   - Opt-in, **sanitized-only** Cross-Engagement Learning store (generalized false-positive rules only — physically isolated from client raw findings, code, and credentials).
4. **CDP Screenshots → Evidence Vault (`s3_browser.rs`)**
   - Capture PNG screenshots over CDP and store SHA-256 digests directly in the active engagement's Evidence Vault; route browser traffic through `:8080` MITM proxy.

### Phase `S5-P3` — Desktop UX Depth, Burp-Lite Proxy & Interactive Graph
1. **Resizable 3-Pane Shell & Split View (`Ctrl+D`)**
   - Replace fixed pane widths with `react-resizable-panels` (persisted in `localStorage`).
   - Add **Split View (`Ctrl+D`)** to view two panes side-by-side (e.g., Chat + Review, or two parallel Subagents).
   - Add `notify` file watcher for live `Files` tree updates.
2. **Monaco DiffEditor in `Review`**
   - Side-by-side & unified diff viewer with inline comment → send to chat + hunk approval.
3. **Deep Burp-Lite Proxy & Repeater (`services/tool-fabric-go/proxy.go` + `ProxyPanel.tsx`)**
   - WebSocket message inspection & replay.
   - Repeater response diff view + scope-gated, rate-limited Intruder-lite.
   - One-click **Send to Repeater / Create Finding / Ask Agent (DLP-redacted)**.
4. **Interactive Attack-Path Graph & 10k+ Findings Table (`SecurityHubPanel.tsx`)**
   - Zoom/pan/filter nodes (`asset`, `service`, `endpoint`, `identity`, `finding`) with click-to-inspect evidence/traffic.
   - Virtualized findings table + saved filter views + bulk triage (`<200 ms` filtering on 10,000 synthetic findings).

### Phase `S5-P4` — Signed WASM Plugins & Compliance Reports
1. **Ed25519 Signed Plugins & `wasmtime` Runtime (`crates/crenel-plugin`)**
   - Verify Ed25519 signatures on plugins, skills, and rule packs (reject unsigned/tampered bundles unless explicit dev override enabled).
   - Capability-gated `wasmtime` sandbox (no ambient FS, no unscoped network, fuel/memory limits) + `crenel plugin keygen/sign/verify` CLI helpers.
2. **Executive & Compliance Reporting**
   - Export HTML/PDF-ready reports mapped to **OWASP Top 10, OWASP API Top 10, PCI-DSS v4, SOC 2, CWE** with embedded SHA-256 evidence digests and remediation checklists.

---

## Stage 5 Definition of Done (`v5.0.0` Gate)
- [ ] Daily `$` budget cap halts cloud LLM calls cleanly; `MAX_INVOCATIONS=50` stops runaway agent loops.
- [ ] Permission presets (`Request Review`, `Auto`, `Turbo`) preserve `Deny > Ask > Allow`.
- [ ] 3-group Settings, resizable panes, and Split View (`Ctrl+D`) pass Dark (*Crimson Red Team*) and Light (*Obsidian Teal*) visual checks.
- [ ] Hybrid FTS5 + vector search retrieves past findings/playbooks in `<100 ms`.
- [ ] 10,000 synthetic findings filter/sort in `<200 ms` in the UI.
- [ ] Tampered/unsigned plugin fails to load; WASM plugin cannot escape granted capabilities.
- [ ] `cargo test --workspace`, `go test -race ./...`, `npm run build:desktop`, and license check all pass green.
