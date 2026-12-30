---
name: fintech-payment-audit
description: Audit payment, wallet, transfer, and ledger flows for idempotency, race conditions, webhook HMAC bypass, and PCI-DSS v4 controls.
---

# Fintech & Payment Audit Playbook

1. **Scope & Rate Cap:** Keep `max_rps <= 2` and exclude live charge/settlement endpoints (`/payments/live-charge`).
2. **Idempotency Keys:** Verify every state-changing transfer/refund endpoint requires and enforces unique `Idempotency-Key` values server-side.
3. **Race Conditions / Double-Spend:** Check balance checks and debits occur inside atomic DB transactions (`SELECT ... FOR UPDATE` or serializable isolation).
4. **Precision & Currency:** Confirm integer minor units or fixed-point decimals are used everywhere (never IEEE-754 floats for money).
5. **Webhook Integrity:** Verify HMAC-SHA256 signatures over raw body bytes using constant-time comparison + replay timestamp window.
6. **PCI-DSS v4 Hygiene:** Verify PAN/CVV never appear in logs, error payloads, URLs, or local storage.
