---
name: api-bola-idor-review
description: Systematic OWASP API Top 10 review focused on BOLA/IDOR, BFLA, mass assignment, JWT validation, and rate limits.
---

# API BOLA / IDOR Review Playbook

1. **Map Object IDs:** Identify every route accepting numeric, UUID, or slug resource IDs in path, query, or JSON body.
2. **Two-Account Replay (Repeater):** Capture a legitimate request for User A, send to **Repeater**, swap auth token to User B, verify `403`/`404` (never `200`).
3. **Function-Level Auth (BFLA):** Test admin/internal routes with low-privilege tokens and verify HTTP verbs (`PUT`, `PATCH`, `DELETE`).
4. **Mass Assignment:** Check whether extra fields (`role`, `is_admin`, `tenant_id`, `balance`, `status`) bind directly into ORM models.
5. **JWT Inspection (Decoder):** Reject `alg: none`, verify `iss`/`aud`/`exp`/`nbf`, and confirm strong signing keys/RS256/ES256.
