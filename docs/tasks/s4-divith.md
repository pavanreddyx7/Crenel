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
- [ ] **S4-P2a — Rootless Podman / Docker Execution Backend**
  - [ ] Create `services/tool-fabric-go/container.go` with mandatory flags: `--rm`, `--read-only`, `--cap-drop=ALL`, `--security-opt=no-new-privileges`, `--pids-limit`, `--memory`, `--cpus`, `--tmpfs /tmp:rw,noexec,nosuid,size=64m`.
  - [ ] Implement fallback order: `podman` → `docker` → `bubblewrap` and report `runtime_used` accurately in job responses.
  - [ ] Accept optional `runtime`, `timeout_sec`, `memory_mb`, and `egress_policy` fields on `POST /api/jobs`.
- [ ] **S4-P2b — Scope-Enforcing Egress Proxy / Firewall**
  - [ ] Create `services/tool-fabric-go/egress.go`: HTTP/HTTPS `CONNECT` forward proxy verifying every host + resolved IP against `scope.json` before dialing.
  - [ ] Pin resolved IP at dial time to prevent DNS rebinding; block `169.254.169.254` and out-of-scope private ranges.
  - [ ] Track & return `egress_blocked_count` and `egress_blocked_hosts` (capped at 20).
- [ ] **S4-P2c — Timeouts, Cancellation & Output Caps**
  - [ ] Enforce per-job `context.WithTimeout` + `DELETE /api/jobs/{id}/cancel` (`SIGTERM` → grace → `SIGKILL` / container kill).
  - [ ] Cap stdout/stderr at 4 MiB with `truncated: true`.
- [ ] **S4-P2d — Minimal Hardened Container Images**
  - [ ] Add `docker/web-recon.Containerfile`
  - [ ] Add `docker/sast-secrets.Containerfile`
  - [ ] Add `docker/cloud-iac.Containerfile`
  - [ ] Add `docker/dfir.Containerfile`
- [ ] **S4-P2e — Policy Defaults & UI Controls**
  - [ ] Add container limit defaults in `crates/crenel-policy/src/lib.rs`.
  - [ ] Update `SecurityToolsPanel.tsx` with runtime selector (`auto`/`bubblewrap`/`podman`/`docker`), Cancel button, timeout/truncated badges, and blocked-egress host list.
- [ ] **Automated Tests (`services/tool-fabric-go/fabric_test.go`)**
  - [ ] Out-of-scope HTTP/CONNECT request is dropped.
  - [ ] `169.254.169.254` metadata request is blocked.
  - [ ] Hung process is killed on timeout (`timed_out: true`).
  - [ ] Large stdout triggers `truncated: true`.

## Verify Before PR
```bash
cd services/tool-fabric-go && go test -race ./...
cargo test -p crenel-policy
npm run build:desktop
```
