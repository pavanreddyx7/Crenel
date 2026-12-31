# Stage 4 Task Sheet — Divith (Systems & Security Fabric)

**Branch:** `feat/s4-divith-container-egress`  
**Role:** Container Isolation, Egress Scope Firewall & Job Control  
**Master Plan:** [`../stage4-team-plan.md`](../stage4-team-plan.md)

## Exclusive File Ownership
- `services/tool-fabric-go/**` (`runtime.go`, `container.go`, `egress.go`, `tools.go`, `scope.go`, `fabric_test.go`, `main.go`)
- `docker/**`
- `crates/crenel-policy/**`
- `apps/desktop/src/components/SecurityToolsPanel.tsx`

## Do NOT Edit
- `crates/creneld/src/main.rs` (Pavan wires any new routes)
- `crates/crenel-llm/**`, `crates/crenel-storage/**`, `apps/desktop/src/lib/api.ts`

## Checklist
- [x] **S4-P2a — Rootless Podman / Docker Execution Backend**
  - [x] Create `services/tool-fabric-go/container.go` with mandatory flags: `--rm`, `--read-only`, `--cap-drop=ALL`, `--security-opt=no-new-privileges`, `--pids-limit`, `--memory`, `--cpus`, `--tmpfs /tmp:rw,noexec,nosuid,size=64m`.
  - [x] Implement fallback order: `podman` → `docker` → `bubblewrap` and report `runtime_used` accurately in job responses.
  - [x] Accept optional `runtime`, `timeout_sec`, `memory_mb`, and `egress_policy` fields on `POST /api/jobs`.
- [x] **S4-P2b — Scope-Enforcing Egress Proxy / Firewall**
  - [x] Create `services/tool-fabric-go/egress.go`: HTTP/HTTPS `CONNECT` forward proxy verifying every host + resolved IP against `scope.json` before dialing.
  - [x] Pin resolved IP at dial time to prevent DNS rebinding; block `169.254.169.254` and out-of-scope private ranges (and drop out-of-scope domains before DNS lookup).
  - [x] Track & return `egress_blocked_count` and `egress_blocked_hosts` (capped at 20).
- [x] **S4-P2c — Timeouts, Cancellation & Output Caps**
  - [x] Enforce per-job `context.WithTimeout` + `DELETE /api/jobs/{id}/cancel` (`SIGTERM` → grace → `SIGKILL` / container kill; legacy `POST` also retained).
  - [x] Cap stdout/stderr at 4 MiB with `truncated: true`.
- [x] **S4-P2d — Minimal Hardened Container Images**
  - [x] Add `docker/web-recon.Containerfile`
  - [x] Add `docker/sast-secrets.Containerfile`
  - [x] Add `docker/cloud-iac.Containerfile`
  - [x] Add `docker/dfir.Containerfile`
- [x] **S4-P2e — Policy Defaults & UI Controls**
  - [x] Add container limit defaults in `crates/crenel-policy/src/lib.rs`.
  - [x] Update `SecurityToolsPanel.tsx` with runtime selector (`auto`/`bubblewrap`/`podman`/`docker`), egress policy selector, timeout/memory inputs, Cancel button, timeout/truncated badges, and blocked-egress host list.
- [x] **Automated Tests (`services/tool-fabric-go/fabric_test.go`)**
  - [x] Out-of-scope HTTP/CONNECT request is dropped.
  - [x] `169.254.169.254` metadata request is blocked (including IPv4-mapped IPv6 and redirect bypass).
  - [x] DNS rebinding blocked & resolved IP pinned at dial time.
  - [x] Hung process is killed on timeout (`timed_out: true`, `exit_code: 124`).
  - [x] Large stdout triggers `truncated: true` beyond 4 MiB.
  - [x] `DELETE` & `POST /api/jobs/{id}/cancel` cancel running jobs cleanly.

## Integration Notes for Pavan (PR Review / Wiring)
Files intentionally untouched per the exclusive ownership matrix:
1. `crates/creneld/src/s2.rs` — forward optional `runtime`, `timeout_sec`, `memory_mb`, and `egress_policy` fields on `POST /api/jobs`, and optionally expose `DELETE /api/s2/jobs/{id}/cancel`.
2. `apps/desktop/src/lib/s2Api.ts` — extend `ToolJob` and `startJob` types with the optional Stage 4 fields.

## Verify Before PR
> Note: The authoring VM lacked `go`, `cargo`, `rustc`, `node`, `npm`, `podman`, and `docker`, so these checks must be run in CI / locally before merging PR #2.

```bash
cd services/tool-fabric-go && go test -race ./... && go vet ./...
cargo test -p crenel-policy
npm run build:desktop
```
