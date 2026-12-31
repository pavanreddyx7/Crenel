# Crenel Stage 4 (`v4.0`) — 3-Member Team Plan, Branch Split & Task Ownership

> **Stage Goal:** Upgrade Crenel from `v3.0.0` (`c96d6ab`) into a **production-hardened, daily-driver agentic security workbench** with **real container egress isolation**, **native multi-provider tool-calling + HITL pause/resume**, **live MCP bridge + parallel subagents**, **default-on CSRF + strict Artifact CSP**, and **physical per-engagement DB/evidence isolation**.

---

## 1. Team Roster & Branches

| Member | Role | Branch Name | Base Commit | Primary Focus |
| :--- | :--- | :--- | :--- | :--- |
| **Pavan** | **Team Lead (Reviewer & Integrator)** | `feat/s4-pavan-security-lead` | `main` | **S4-P1:** Default-on CSRF (Tauri + UI), strict Artifact HTML CSP, Vault runtime secret injection seam, physical per-engagement isolation, PR reviews & merges |
| **Divith** | **Systems & Security Fabric Engineer** | `feat/s4-divith-container-egress` | `main` | **S4-P2:** Rootless Podman/Docker runner, Go egress proxy/scope firewall (HTTP/DNS drop outside `scope.json`), timeouts/resource caps, minimal `docker/` images |
| **Chiaythanya** | **Agent, LLM & MCP Engineer** | `feat/s4-chiaythanya-native-tools-mcp` | `main` | **S4-P3 & S4-P4:** Native structured tool-calling in `crenel-llm`, HITL `Ask` pause/resume in `s3_agent.rs`, live MCP client (`stdio` + `streamable-http`), parallel subagent orchestration |

> **Baseline:** All 3 branches are cut from `main` after committing this document (on top of `v3.0.0` + `c96d6ab`).

---

## 2. Git Workflow, Zero-Conflict Ownership & Merge Order

### 2.1 Branch Rules
1. **No direct pushes to `main` during Stage 4 sprint** — every member develops and pushes on their assigned `feat/s4-*` branch and opens a PR into `main`.
2. **Team Lead (Pavan) reviews and merges all PRs** using **Squash & Merge** (1 PR = 1 clean commit).
3. **Sync daily:** before pushing a PR update, run:
   ```bash
   git fetch origin
   git rebase origin/main
   ```
4. **Never commit secrets:** zero API keys, tokens, `.env`, `vault.enc`, or `crenel.db` files.
5. **Theme rule (all UI edits):** use CSS variables from `apps/desktop/src/styles/themes.css` (zero hardcoded hex colors so both *Crimson Red Team Dark* and *Obsidian Teal Light* keep working).

### 2.2 Strict File Ownership Matrix (Zero Merge Conflicts)

| Owner | Exclusive Paths | Do NOT Edit |
| :--- | :--- | :--- |
| **Pavan (Team Lead)** | `apps/desktop/src-tauri/**`, `crates/crenel-storage/**`, `crates/creneld/src/s3_hardening.rs`, `crates/creneld/src/main.rs`, `apps/desktop/src/lib/api.ts`, `apps/desktop/src/components/ArtifactDrawer.tsx`, `apps/desktop/src/components/SettingsPanel.tsx`, `scripts/dev.sh`, `.github/workflows/**`, `docs/tasks/s4-pavan.md` | `services/tool-fabric-go/**`, `crates/crenel-llm/**`, `crates/creneld/src/s3_agent.rs` |
| **Divith** | `services/tool-fabric-go/**`, `docker/**`, `crates/crenel-policy/**`, `apps/desktop/src/components/SecurityToolsPanel.tsx`, `docs/tasks/s4-divith.md` | `crates/creneld/src/main.rs`, `crates/crenel-llm/**`, `crates/crenel-storage/**`, `apps/desktop/src/lib/api.ts` |
| **Chiaythanya** | `crates/crenel-llm/**`, `crates/crenel-custom/**`, `crates/creneld/src/s3_agent.rs`, `crates/creneld/src/l4.rs`, `apps/desktop/src/components/AgentModePanel.tsx`, `apps/desktop/src/components/L4Panels.tsx`, `apps/desktop/src/lib/l4Api.ts`, `docs/tasks/s4-chiaythanya.md` | `services/tool-fabric-go/**`, `crates/crenel-storage/**`, `apps/desktop/src-tauri/**` |

> **Integration Seam Rule:** `crates/creneld/src/main.rs` is owned by **Pavan**. Divith and Chiaythanya expose clean Axum routes/functions from their own files; Pavan wires any new routes or config fields during PR integration.

### 2.3 Recommended Merge Order
1. **PR #1 — Pavan (`feat/s4-pavan-security-lead`):** CSRF default-on + Artifact CSP + Per-Engagement DB isolation *(freezes security & engagement API contracts)*.
2. **PR #2 — Divith (`feat/s4-divith-container-egress`):** Container runner + egress scope firewall + `docker/` images + `SecurityToolsPanel` updates.
3. **PR #3 — Chiaythanya (`feat/s4-chiaythanya-native-tools-mcp`):** Native tool-calling + HITL pause/resume + live MCP bridge + parallel subagents + UI updates.
4. **PR #4 — Pavan (Release Gate):** End-to-end Stage 4 smoke test, CI green, tag `v4.0.0`.

---

## 3. Frozen Interface Contracts (Shared Between Members)

### 3.1 CSRF Header Contract (Pavan → All UI / Clients)
- Token header: `x-crenel-csrf-token: <token>`
- Token source:
  - Native Tauri shell injects token from `~/.run/crenel/creneld.token` (or `$XDG_RUNTIME_DIR/creneld.token`) via a Tauri command `get_csrf_token`.
  - All `fetch()` calls in `apps/desktop/src/lib/api.ts` (and `l4Api.ts` / `s2Api.ts` via shared helper) attach `x-crenel-csrf-token` on mutating requests (`POST`/`PUT`/`PATCH`/`DELETE`).
- Enabled by default via `CRENEL_REQUIRE_CSRF=1` in `scripts/dev.sh` and packaged builds.

### 3.2 Engagement Isolation Contract (Pavan → Storage / Fabric / Agent)
- Storage path layout:
  ```text
  ~/.local/share/crenel/engagements/<engagement_id>/
    ├── crenel.db
    ├── evidence/
    └── scope.json
  ```
- API endpoints:
  - `GET /api/engagements` → list engagements + `active_engagement_id`
  - `POST /api/engagements` → create isolated engagement `{ name, description?, seed_scope? }`
  - `POST /api/engagements/{id}/activate` → switch active DB, evidence store & scope policy atomically
  - `GET /api/engagements/active` → returns active engagement metadata

### 3.3 Container Job Execution Contract (Divith → `creneld` / UI)
- `POST /api/jobs` (Go Fabric `:47822`) accepts optional execution fields:
  ```json
  {
    "tool_id": "nmap",
    "target": "http://127.0.0.1:8080",
    "args": ["-sV", "-p", "8080"],
    "runtime": "auto | bubblewrap | podman | docker",
    "timeout_sec": 120,
    "memory_mb": 512,
    "egress_policy": "scope_only | none"
  }
  ```
- Job response includes:
  - `runtime_used`: `"bubblewrap" | "podman" | "docker" | "direct"`
  - `egress_blocked_count`: integer
  - `egress_blocked_hosts`: string[] (capped to 20)
  - `timed_out`: bool
  - `truncated`: bool

### 3.4 Native Tool-Calling & HITL Pause/Resume Contract (Chiaythanya → `creneld` / UI)
- `UnifiedStreamEvent` additions in `crenel-llm`:
  - `ToolCall { id: String, name: String, arguments_json: String }`
- `AgentRunState` SSE events in `s3_agent.rs`:
  - `agent_approval_required { run_id, approval_id, tool, risk_tier, command_preview, target }`
  - `agent_resumed { run_id, approval_id, decision: "approved" | "denied" }`
- Resume endpoint:
  - `POST /api/s3/agent/runs/{run_id}/resume` with `{ approval_id, decision: "approved" | "denied" }`

---

## 4. Detailed Task Breakdown by Member

### 👤 Pavan — Team Lead (`feat/s4-pavan-security-lead`)
**Task Doc:** [`docs/tasks/s4-pavan.md`](./tasks/s4-pavan.md)

1. **Default-On CSRF Wiring (S4-P1a)**
   - Expose Tauri command `get_csrf_token` in `apps/desktop/src-tauri/src/lib.rs` reading `$XDG_RUNTIME_DIR/creneld.token` safely (0600 permissions enforced).
   - Add a shared `apiFetch()` helper in `apps/desktop/src/lib/api.ts` attaching `x-crenel-csrf-token` automatically on mutating requests.
   - Update `crates/creneld/src/s3_hardening.rs` and `scripts/dev.sh` so `CRENEL_REQUIRE_CSRF=1` is enabled by default (with explicit `CRENEL_REQUIRE_CSRF=0` only for legacy curl scripts if needed).
   - Show live CSRF status + engagement isolation status in `SettingsPanel.tsx`.
2. **Strict Artifact HTML CSP & Sandboxing (S4-P1b)**
   - Enforce strict `sandbox` attribute (no `allow-same-origin` with `allow-scripts`) and tight `<meta http-equiv="Content-Security-Policy">` on rendered HTML Artifacts inside `ArtifactDrawer.tsx`.
   - Add regression tests verifying inline script / external exfil / parent-frame access are blocked.
3. **Physical Per-Engagement Isolation (S4-P1c)**
   - Extend `crates/crenel-storage` to open/switch isolated SQLite DB + `evidence/` directory per engagement ID under `engagements/<id>/`.
   - Migrate existing default DB seamlessly into `engagements/default/` (non-destructive copy/backup).
   - Add `/api/engagements` routes in `crates/creneld/src/main.rs` and a clean Engagement Switcher in `SettingsPanel.tsx` / sidebar contract.
4. **Vault Runtime Secret Injection Seam (S4-P1d)**
   - Provide a secure helper in `creneld` that retrieves scoped credentials from `crenel-vault`, verifies they match DLP redaction rules, and exposes them strictly to the tool runner env map (never logged, never stored in `transcript*.jsonl`, never sent to cloud LLMs).
5. **Lead Integration & PR Review**
   - Review Divith's and Chiaythanya's PRs against the checklist in §5.
   - Wire any new router mounts into `crates/creneld/src/main.rs`, run full CI/tests, and tag `v4.0.0`.

---

### 👤 Divith — Systems & Security Fabric (`feat/s4-divith-container-egress`)
**Task Doc:** [`docs/tasks/s4-divith.md`](./tasks/s4-divith.md)

1. **Rootless Podman / Docker Execution Backend (S4-P2a)**
   - Extend `services/tool-fabric-go/runtime.go` and add `services/tool-fabric-go/container.go`.
   - Launch risky/untrusted tools inside ephemeral rootless containers with mandatory flags:
     - `--rm`, `--read-only`, `--cap-drop=ALL`, `--security-opt=no-new-privileges`
     - `--pids-limit`, `--memory`, `--cpus`, `--tmpfs /tmp:rw,noexec,nosuid,size=64m`
     - Zero ambient host mounts (only explicit read-only workspace/input bind when required).
   - Fallback order: `podman` → `docker` → `bubblewrap` (when requested runtime unavailable, report `runtime_used` accurately and never silently drop isolation without marking it).
2. **Scope-Enforcing Egress Proxy / Firewall (S4-P2b)**
   - Add `services/tool-fabric-go/egress.go`: local forward proxy bound to container bridge/loopback that checks **every outbound HTTP/HTTPS CONNECT host + resolved IP** against `scope.json` before dialing.
   - Drop out-of-scope domains, IPs, RFC1918/metadata (`169.254.169.254`), and DNS rebinding mismatches (pin resolved IP at dial time!).
   - Record `egress_blocked_count` and `egress_blocked_hosts` on every job result.
3. **Timeouts, Cancellation & Output Caps (S4-P2c)**
   - Enforce per-job `context.WithTimeout` + `DELETE /api/jobs/{id}/cancel` (`SIGTERM` → grace period → `SIGKILL` / `podman kill`).
   - Cap stdout/stderr buffer sizes (e.g., 4 MiB) with `truncated: true` flag to prevent RAM/disk exhaustion.
4. **Hardened Minimal Container Images (S4-P2d)**
   - Create `docker/` with minimal non-root Dockerfiles/Containerfiles for 4 packs:
     - `docker/web-recon.Containerfile`
     - `docker/sast-secrets.Containerfile`
     - `docker/cloud-iac.Containerfile`
     - `docker/dfir.Containerfile`
5. **Policy Types & Tools UI (S4-P2e)**
   - Update `crates/crenel-policy/src/lib.rs` with container resource limit defaults (`memory_mb`, `timeout_sec`, `egress_policy`).
   - Update `apps/desktop/src/components/SecurityToolsPanel.tsx` to add Runtime selector (`auto`/`bubblewrap`/`podman`/`docker`), Cancel button, timeout/truncated badges, and blocked-egress host alert list.
6. **Tests (`services/tool-fabric-go/fabric_test.go`)**
   - Automated tests proving: out-of-scope HTTP/CONNECT host is dropped, `169.254.169.254` is blocked, timeout kills hung process cleanly, and stdout cap triggers `truncated: true`.

---

### 👤 Chiaythanya — Agent, LLM & MCP (`feat/s4-chiaythanya-native-tools-mcp`)
**Task Doc:** [`docs/tasks/s4-chiaythanya.md`](./tasks/s4-chiaythanya.md)

1. **Native Structured Multi-Provider Tool-Calling (S4-P3a)**
   - Extend `crates/crenel-llm/src/lib.rs` (`UnifiedChatRequest` + `UnifiedStreamEvent`):
     - Accept optional `tools: Vec<ToolSchema>` and `tool_results` messages.
     - Parse native tool calls for **OpenAI / OpenRouter / DeepSeek / Custom** (`tool_calls`), **Anthropic** (`tool_use`), **Gemini** (`functionCall`), and **Ollama** (`message.tool_calls`).
     - Emit `UnifiedStreamEvent::ToolCall { id, name, arguments_json }`.
     - Retain existing text `<tool_call>` fallback for models without native function-calling.
   - Add unit tests for every provider's JSON/SSE tool-call parsing shape.
2. **Real HITL Pause/Resume Inside Agent Loop (S4-P3b)**
   - Update `crates/creneld/src/s3_agent.rs`:
     - When a tool call triggers `PolicyDecision::Ask` (`intrusive`, `exploit_verify`, `destructive`), persist the paused `AgentRunState` (messages, step index, pending tool call, `approval_id`), emit `agent_approval_required`, and suspend execution cleanly.
     - Implement `POST /api/s3/agent/runs/{run_id}/resume` to record `approved` / `denied` in the audit chain and resume the loop from the exact saved step without losing context.
   - Update `apps/desktop/src/components/AgentModePanel.tsx` with an inline **Approve / Deny** card displaying exact tool, command preview, target, and risk tier.
3. **Live MCP Client Bridge (`stdio` + `streamable-http`) (S4-P4a)**
   - Extend `crates/crenel-custom/src/lib.rs` and `crates/creneld/src/l4.rs`:
     - Connect to configured MCP servers via `stdio` (sandboxed process) and `streamable-http`.
     - Implement `tools/list` discovery + `tools/call` execution with policy/scope/DLP/audit enforcement.
     - Feed discovered MCP tools into the 3-tier BM25 router (tagged `source: "mcp:<server>"`) alongside Crenel's 400-tool catalog.
   - Update `apps/desktop/src/components/L4Panels.tsx` and `apps/desktop/src/lib/l4Api.ts` to show live connection state, discovered MCP tool count, Connect/Disconnect, and Test Tool actions.
4. **Parallel Lead & Subagent Orchestration (S4-P4b)**
   - Wire the existing 11 security subagent presets in `crates/creneld/src/s3_agent.rs` / `l4.rs` so a Lead agent can spawn up to 3 concurrent scoped subagents (e.g., Recon + SAST + API), stream live progress badges, cancel individual subagents, and merge deduplicated findings into SQLite.
5. **Tests**
   - Unit tests for multi-provider tool-call parsing, HITL pause/resume state persistence (both `approved` and `denied` paths), MCP `tools/list` normalization, and concurrent subagent cancellation.

---

## 5. Team Lead PR Review Checklist (Before Merging Any Stage 4 PR)

- [ ] PR targets `main` from the assigned `feat/s4-*` branch and touches **only** files in that member's ownership matrix (§2.2).
- [ ] Rebased cleanly onto latest `origin/main` with zero conflicts.
- [ ] `cargo test --workspace` passes with 0 failures and 0 new warnings.
- [ ] `cd services/tool-fabric-go && go test -race ./...` passes (mandatory for Divith).
- [ ] `npm run build:desktop` (`tsc -b && vite build`) passes cleanly (mandatory for UI changes).
- [ ] Security checks: no hardcoded keys, no shell string interpolation (`sh -c`), scope/policy/DLP/audit enforced on every new tool or MCP path, zero hardcoded hex colors in React components.
- [ ] New API endpoints follow the frozen contracts in §3.

---

## 6. Stage 4 Definition of Done (`v4.0.0` Gate)

- [ ] Out-of-scope HTTP/HTTPS/DNS egress from a container-isolated tool is **100% blocked** in automated tests.
- [ ] Agent loop pauses on `Ask`-tier tools, displays the inline Approve/Deny card, and resumes cleanly without losing context.
- [ ] Switching engagements physically isolates `crenel.db`, `evidence/`, transcripts, and `scope.json`.
- [ ] `CRENEL_REQUIRE_CSRF=1` works end-to-end in the native Tauri v2 desktop app.
- [ ] HTML Artifacts render inside strict CSP sandboxed iframes (XSS / exfil tests pass).
- [ ] At least one live MCP server (`stdio` or `streamable-http`) discovers tools into the BM25 router and executes through policy/audit gates.
- [ ] Lead agent runs 2+ parallel subagents concurrently and merges deduplicated findings.

---

## 7. Quick Start Commands for Each Member

### Pavan (Team Lead)
```bash
git checkout feat/s4-pavan-security-lead
git pull origin feat/s4-pavan-security-lead
cat docs/tasks/s4-pavan.md
```

### Divith
```bash
git checkout feat/s4-divith-container-egress
git pull origin feat/s4-divith-container-egress
cat docs/tasks/s4-divith.md
```

### Chiaythanya
```bash
git checkout feat/s4-chiaythanya-native-tools-mcp
git pull origin feat/s4-chiaythanya-native-tools-mcp
cat docs/tasks/s4-chiaythanya.md
```
