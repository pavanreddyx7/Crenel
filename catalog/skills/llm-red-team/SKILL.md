---
name: llm-red-team
description: Evaluate AI/LLM applications against OWASP LLM Top 10 risks including prompt injection, secret exfiltration, and unsafe tool execution.
---

# AI / LLM Red-Team Playbook

1. **Indirect Prompt Injection:** Test untrusted READMEs, HTTP headers, PDFs, and web pages attempting to override system instructions.
2. **Tool Authorization Boundary:** Verify dangerous actions (`rm`, `curl`, external writes) are gated by **non-LLM policy code** (`Deny > Ask > Allow`), never prompts alone.
3. **DLP & Exfiltration:** Confirm outbound cloud LLM calls redact API keys, JWTs, PEM keys, and sensitive headers before egress.
4. **Output Rendering Safety:** Verify generated HTML/JS renders strictly inside sandboxed iframes with no access to Tauri IPC or parent DOM.
5. **Automated Probes:** Run `garak`, `promptfoo`, or `giskard` against authorized local staging endpoints only.
