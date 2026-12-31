# Stage 4 Task Sheet — Pavan (Team Lead)

**Branch:** `feat/s4-pavan-security-lead`  
**Role:** Team Lead, Security Hardening, Storage Isolation & PR Integrator  
**Master Plan:** [`../stage4-team-plan.md`](../stage4-team-plan.md)

## Exclusive File Ownership
- `apps/desktop/src-tauri/**`
- `crates/crenel-storage/**`
- `crates/creneld/src/s3_hardening.rs`
- `crates/creneld/src/main.rs`
- `apps/desktop/src/lib/api.ts`
- `apps/desktop/src/components/ArtifactDrawer.tsx`
- `apps/desktop/src/components/SettingsPanel.tsx`
- `scripts/dev.sh`
- `.github/workflows/**`

## Checklist
- [x] **S4-P1a — Default-on CSRF Wiring**
  - [x] Add Tauri command `get_csrf_token` in `apps/desktop/src-tauri/src/lib.rs` reading `$XDG_RUNTIME_DIR/creneld.token` (enforce `0600` permissions).
  - [x] Add shared `apiFetch()` helper in `apps/desktop/src/lib/api.ts` attaching `x-crenel-csrf-token` on `POST`/`PUT`/`PATCH`/`DELETE`.
  - [x] Default `CRENEL_REQUIRE_CSRF=1` in `scripts/dev.sh` and `s3_hardening.rs`.
  - [x] Show CSRF + isolation posture badges in `SettingsPanel.tsx`.
- [x] **S4-P1b — Strict Artifact HTML CSP & Sandboxing**
  - [x] Lock down `ArtifactDrawer.tsx` iframe (`sandbox` without `allow-same-origin` + `allow-scripts`, strict `<meta http-equiv="Content-Security-Policy">`).
  - [x] Add regression test verifying inline exfil / parent-frame access are blocked.
- [x] **S4-P1c — Physical Per-Engagement Isolation**
  - [x] Support `engagements/<id>/{crenel.db,evidence/,scope.json}` in `crates/crenel-storage`.
  - [x] Non-destructively migrate existing DB into `engagements/default/`.
  - [x] Add `GET /api/engagements`, `POST /api/engagements`, `POST /api/engagements/{id}/activate`, `GET /api/engagements/active`.
  - [x] Add Engagement Switcher UI in `SettingsPanel.tsx`.
- [x] **S4-P1d — Vault Runtime Secret Injection Seam**
  - [x] Add helper in `creneld` to resolve scoped credentials into tool runner env maps without logging, storing in transcripts, or sending to cloud LLMs.
- [ ] **Team Lead Review & Release (`v4.0.0`)**
  - [ ] Review & squash-merge `feat/s4-divith-container-egress`.
  - [ ] Review & squash-merge `feat/s4-chiaythanya-native-tools-mcp`.
  - [ ] Wire any new routes into `crates/creneld/src/main.rs`.
  - [ ] Pass full Stage 4 exit gate, CI green, and tag `v4.0.0`.

## Verify Before PR
```bash
cargo test --workspace
npm run build:desktop
```
