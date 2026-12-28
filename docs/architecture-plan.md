# Architecture & Engineering Plan: Agentic Cybersecurity Desktop Platform

A blueprint to build an **Antigravity-style desktop workbench** purpose-built for **authorized offensive, defensive, and purple-team cybersecurity**—engineered for speed, safety, and scale using **Rust + Go + TypeScript + Python**.

---

## 1. High-Level Architecture

Keep the same clean desktop workflow as the Antigravity App (**Projects/Engagements**, **Chat Canvas**, and **Auxiliary Pane** for Live Scans, Findings, Evidence, Subagents, Artifacts, and Terminals), but harden the backend specifically for security operations.

```mermaid
flowchart TD
    subgraph UI["Desktop App Shell (Tauri v2 + React / TypeScript)"]
        Sidebar["Sidebar: Engagements, Profiles, Plugins, Vault, Settings"]
        Chat["Chat Canvas: Orchestrator, Slash Cmds, @Mentions"]
        Aux["Auxiliary Pane: Findings, Asset Graph, Scans, Evidence, Diffs, Terminal"]
    end

    subgraph Core["Core Orchestration Engine (Rust Daemon)"]
        API["Local API Server (gRPC / Connect-RPC over UDS / localhost + token)"]
        Router["Universal LLM Router (BYOK: Cloud + Local Air-Gapped)"]
        Agents["Multi-Agent Runtime & Context Manager"]
        Scope["Hard Scope & ROE Policy Gatekeeper (Non-LLM Enforced)"]
        Mem["5-Layer Memory & Knowledge Graph Engine"]
        Vault["Encrypted Secret Vault (OS Keychain + AES-256-GCM)"]
        Audit["Tamper-Evident Audit Log (SHA-256 Hash Chain)"]
    end

    subgraph Exec["Tool Execution Fabric (Go Worker Service)"]
        Registry["3-Tier Dynamic Tool Registry (200-400 Tool Manifests)"]
        MCP["MCP Bridge & Native Go Tool Adapters"]
        Pool["Concurrent Job Scheduler & Rate Limiter"]
        Norm["Output Normalizer -> Unified Finding / SARIF / Asset Schema"]
    end

    subgraph Sandbox["Isolated Tool Runtime"]
        Containers["Docker / Podman / MicroVM Sandboxes (Egress-Filtered to Scope)"]
        Py["Python Workers (Exploit/ML/Custom Scripts)"]
        Bin["CLI Security Tools (200-400 Tools)"]
    end

    subgraph Store["Local-First Encrypted Storage"]
        DB["SQLite (WAL + FTS5 + sqlite-vec) / Optional Postgres"]
        Ev["Content-Addressed Evidence Store (Encrypted Blobs)"]
    end

    UI <-->|"Tauri IPC / Streams"| API
    API --> Agents
    Agents --> Router
    Agents --> Mem
    Agents --> Scope
    Scope -->|"Only In-Scope Jobs"| Pool
    Scope --> Audit
    Pool --> Registry
    Pool --> MCP
    Pool --> Containers
    Containers --> Bin
    Containers --> Py
    Containers --> Norm
    Norm --> DB
    Norm --> Ev
    Agents <--> DB
    Vault --> Router
    Vault --> Pool
```

> [!IMPORTANT]
> **Design Principle #1 — Security Controls Live Outside the LLM:** Scope checks, rate limits, command blocks, secret redaction, and egress firewalling are enforced in **Rust code**, never solely via system prompts. A prompt-injected tool output must never be able to expand scope or leak API keys.

---

## 2. Recommended Tech Stack (Why Each Language)

| Layer | Technology / Language | Why This Choice |
| :--- | :--- | :--- |
| **Desktop Shell** | **Tauri v2 (Rust)** | Much lighter than Electron (~30–60 MB RAM vs hundreds of MB, tiny installer), native OS keychain hooks, strict capability-based IPC permissions. |
| **Frontend UI** | **React 19 + TypeScript + Tailwind CSS + Vite** | Fast ecosystem for rich security UIs: `xterm.js` (live terminals), `Monaco` (code/PoC/diff viewer), `React Flow` (attack-path & asset graphs), virtualized tables for thousands of findings. |
| **Core Engine / Daemon** | **Rust** (`tokio`, `tonic`/gRPC or `axum`, `sqlx`, `serde`, `keyring`, `ring`/`aes-gcm`) | Memory safety, fearless async concurrency, deterministic state machines for the **Scope Gatekeeper**, **LLM Router**, **Vault**, **Audit Chain**, and **Context/Memory Engine**. |
| **Tool Execution Fabric** | **Go** (goroutines, gRPC client/server, Docker/OCI SDK, MCP SDK) | Best-in-class concurrency for running dozens of scans simultaneously, plus native integration with the huge **Go security ecosystem** (e.g., ProjectDiscovery SDKs, network scanners, proxies, parsers). |
| **Specialty Scripts & ML** | **Python** (managed via `uv`, strictly inside isolated containers) | Reuses existing Python security tooling, custom protocol fuzzers, binary analysis scripts, AST/rule helpers, and local embeddings when needed. |
| **Sandboxed Plugins** | **WASM (`wasmtime`)** + **OCI Containers (Docker/Podman)** | Untrusted community parsers run in WASM; heavy CLI binaries run in ephemeral, rootless containers with **strict egress rules**. |
| **Local Storage** | **SQLite** (WAL + FTS5 + `sqlite-vec`) + **Encrypted File Store** | Zero-setup local-first desktop experience. Keep repository abstractions clean so **PostgreSQL + `pgvector` + S3/MinIO** can be added later for team/enterprise mode. |
| **Protocol Glue** | **Protobuf + Connect-RPC / gRPC** + **MCP** | Strongly typed contracts between UI, Rust core, Go tool workers, and external MCP servers. |

---

## 3. Scaling to 200–400 Security Tools (Without Breaking the LLM)

### The Core Problem
If you pass 400 tool JSON schemas directly into an LLM prompt, you burn **100,000+ tokens per turn** and accuracy collapses due to tool-selection confusion.

### The Solution: 3-Tier Dynamic Tool Registry + Progressive Disclosure
1. **Tier 1 — Lightweight Catalog Index (Always Visible to Router):** Only compact category summaries (`id`, `domain`, `tags`, `risk_tier`, 1-line description).
2. **Tier 2 — Semantic & Profile Filter (In Rust):** Filters the 400 tools down by **active profile** (e.g., `fintech`), **target type** (e.g., `graphql-api`), **agent role**, and **embedding/BM25 similarity** to the current task.
3. **Tier 3 — Active Schema Injection:** Only the **top 8–20 relevant tools** have their full parameter schemas injected into the model for that turn (plus a `search_tools` meta-tool so the agent can pull another tool on demand).

### Standard Tool Manifest (`tools/<category>/<tool-id>.yaml`)
Every one of your 200–400 tools is defined declaratively instead of hardcoding Go/Rust glue for each:

```yaml
id: example-api-scanner
version: "1.2.0"
display_name: "API Schema & Auth Analyzer"
category: api_security
domains: ["web", "api", "fintech", "saas"]
standards: ["OWASP-API-2023:API1", "OWASP-ASVS-4.0:V4", "PCI-DSS-4.0:6.2"]
mitre_attack: ["T1190", "T1550"]

runtime:
  type: container            # container | go_native | mcp | wasm
  image: "secbox/api-tool:1.2"
  command: ["scanner", "--target", "{{target}}", "--json"]
  timeout_sec: 300
  network_policy: scope_only # none | scope_only | internet_passive

risk:
  tier: active_safe          # passive | active_safe | intrusive | exploit_verify | destructive
  requires_approval: false   # true for intrusive / exploit_verify / destructive
  default_max_rps: 5

input_schema:
  type: object
  required: ["target"]
  properties:
    target: { type: string, format: uri }
    auth_profile_id: { type: string }

output:
  format: jsonl              # json | jsonl | xml | sarif | text
  parser: "parsers/sarif_v2" # Maps raw output -> unified Finding + Asset objects
  redact_secrets: true
```

### Coverage Blueprint (200–400 Tools Across 12 Domains)

| # | Domain | Approx. Tools | Examples of Capabilities Covered |
| :--- | :--- | :---: | :--- |
| 1 | **Recon, OSINT & ASM** | 30–40 | Subdomain enum, DNS, ASN/WHOIS, CT logs, tech fingerprinting, JS endpoint extraction, exposure checks |
| 2 | **Web Application Security** | 35–45 | Crawlers, parameter discovery, XSS/SQLi/SSRF/SSTI/XXE/CSRF scanners, template engines, WAF detection, headless browser checks |
| 3 | **API Security (REST/GraphQL/gRPC/WS)** | 20–30 | OpenAPI/Swagger diffing, GraphQL introspection/batching checks, BOLA/IDOR matrix, JWT/OAuth/OIDC checks, race-condition probes |
| 4 | **Fintech & Business Logic** | 15–25 | Idempotency testers, decimal/rounding edge-case fuzzers, replay checks, payment webhook signature checks, ledger consistency checks |
| 5 | **Cloud, Containers & K8s** | 30–40 | AWS/GCP/Azure CSPM, IAM privilege-escalation graph checks, Terraform/Helm/K8s IaC scanning, container image CVEs, runtime drift |
| 6 | **Network, Infra & Wireless** | 25–35 | Port/service discovery, TLS/crypto posture, SNMP/SMB/LDAP/SSH audits, routing/VLAN checks, wireless assessment tools |
| 7 | **Active Directory & Identity** | 20–30 | BloodHound-style graph analysis, Kerberos/NTLM/ADCS audits, GPO/ACL checks, SSO/SAML misconfig checks |
| 8 | **Mobile, Desktop & Thick Client** | 20–30 | APK/IPA static analysis, manifest/ATS checks, secret extraction, SSL pinning/Frida helpers, Electron/desktop IPC auditing |
| 9 | **SAST, SCA, Secrets & Supply Chain** | 25–35 | AST/taint rules (Semgrep-class), SBOM generation, dependency CVE/typosquat checks, git-history secret scanning, CI/CD workflow audits |
| 10 | **Binary, Reverse Eng. & Fuzzing** | 15–25 | Disassembly/decompilation bridges, binary hardening checks, coverage-guided fuzzers, crash triage |
| 11 | **AI / LLM & Web3 Security** | 15–25 | Prompt injection/jailbreak suites, RAG leakage tests, MCP tool-poisoning audits, smart contract static/fuzzing analyzers |
| 12 | **Defensive / Blue & Purple Team** | 30–40 | Log parsing, Sigma/YARA rule generation & testing, DFIR triage collectors, CIS benchmark audits, patch-verification checks, atomic detection validation |

> [!TIP]
> **Normalized Output Pipeline:** Every tool's raw output is converted by a Go/WASM parser into a **unified internal schema** (`Asset`, `Service`, `Endpoint`, `Identity`, `Finding`, `Evidence`). That way, 400 tools feed **one** deduplication engine, **one** attack-path graph, and **one** reporting pipeline.

---

## 4. Auto-Selection Profile Engine ("Fintech", "Web App", etc.)

When a user starts an engagement, they can either **pick a domain profile** with one click or click **"Auto-Detect"**.

### How Auto-Detection Works
1. **Passive fingerprinting** inspects the provided target (URL headers/OpenAPI spec, repo files like `package.json`/`pom.xml`/`Dockerfile`/Terraform, mobile APK/IPA, or cloud account metadata).
2. The classifier scores candidate profiles (e.g., `Fintech + API-First: 0.91 confidence` if it detects Stripe/payment SDKs, ledger models, KYC flows, OAuth2, OpenAPI specs).
3. The UI presents a **confirmation card** showing the selected tools, agents, compliance standards, and safety limits before any active scan runs.

### Example Profile Bundle Matrix

| Profile | Auto-Selected Tools (Subset of 400) | Active Compliance Mapping | Special Rules & Guardrails | Default Agent Team |
| :--- | :--- | :--- | :--- | :--- |
| **Fintech / Banking** | API, Web, Auth/OAuth, Mobile, SAST, Secrets, Cloud, Business Logic, TLS/Crypto (~55 tools) | PCI-DSS v4.0, OWASP ASVS L2/L3, OWASP API Top 10, SOC 2, ISO 27001 | Low RPS cap; block destructive tests on live settlement/payout routes; mandatory HITL for replay/race tests; strict PII/PAN redaction | Lead, API, Business Logic, Crypto/TLS, SAST, Cloud, Defensive, Report |
| **SaaS Web App** | Recon, Web, API, Auth, JS Analysis, SAST, SCA, Secrets (~45 tools) | OWASP Top 10, ASVS L2, CWE Top 25 | Multi-tenant isolation focus (User A vs User B auth matrix) | Lead, Recon, Web/API, SAST, Triage, Report |
| **Cloud & Kubernetes** | CSPM, IAM Graph, IaC, Container CVEs, K8s RBAC, Network Policy (~40 tools) | CIS AWS/Azure/GCP/K8s, NIST 800-53 | Read-only IAM audit mode by default; no resource mutation | Lead, Cloud/K8s, IAM, Defensive, Report |
| **Enterprise AD / Internal** | Network, SMB/LDAP, ADCS, Kerberos, BloodHound-class, Hardening (~45 tools) | CIS Windows/Linux, MITRE ATT&CK | Lockout-safe password policy checks; time-window enforcement | Lead, Infra, AD/Identity, Purple/Detection, Report |
| **Mobile App (iOS/Android)** | Static unpack, Secrets, Cert/Pinning, Deep links, Backend API (~30 tools) | OWASP MASVS / MASTG | Separate emulator/device sandbox from production APIs | Lead, Mobile, API, SAST, Report |
| **AI / LLM Application** | Prompt injection, RAG poisoning, Tool/MCP abuse, PII egress, Supply chain (~25 tools) | OWASP LLM Top 10, NIST AI RMF | Automated red-team dataset runner + guardrail scoring | Lead, AI-Sec, API, Defensive, Report |
| **Blue Team / IR & Hardening** | DFIR, Log Analysis, Sigma/YARA, CIS Audits, Patch Verify (~40 tools) | NIST 800-61, CIS, MITRE D3FEND | Strictly defensive mode; no offensive exploitation tools mounted | Lead, DFIR, Detection Eng., Hardening, Report |

---

## 5. Multi-Agent System (Role-Based Architecture)

Every agent runs with **isolated context**, its own **allowed tool risk tier**, **dedicated system rules**, and **per-agent model assignment**:

| Agent | Responsibility | Max Default Risk Tier | Recommended Model Tier |
| :--- | :--- | :--- | :--- |
| **Engagement Lead (Orchestrator)** | Converts Scope/ROE into a phased test plan, spawns subagents, merges findings, manages approvals | None (delegates) | Frontier Reasoning |
| **Recon & ASM Agent** | Maps domains, subdomains, ports, tech stack, JS endpoints, repos → populates Asset Graph | `passive` / `active_safe` | Fast / Cheap |
| **Web & API Agent** | Tests authn/authz, injection, SSRF, GraphQL, CORS, session & token handling | `active_safe` (HITL for `intrusive`) | Mid / Reasoning |
| **Business Logic & Fintech Agent** | Models workflows (KYC, checkout, wallet transfer, refunds), builds role-permission matrix, tests race/idempotency/rounding flaws | `active_safe` (HITL for replay/race) | Frontier Reasoning |
| **Source Code / SAST & SCA Agent** | Reviews codebases, traces taint paths, verifies reachability of CVEs, checks CI/CD & secrets | `passive` (local static) | Frontier Coding/Reasoning |
| **Cloud / IaC / K8s Agent** | Evaluates IAM escalation paths, exposed storage, Terraform/K8s misconfigs | `passive` (read-only APIs) | Mid / Reasoning |
| **AD / Network Agent** | Maps lateral movement & privilege paths across internal infra & Active Directory | `active_safe` | Mid / Reasoning |
| **Exploit Verification Agent** | Safely proves exploitability with minimal, non-destructive PoC + captures evidence | `exploit_verify` (**Always HITL**) | Frontier Reasoning |
| **Defensive & Remediation Agent** | Writes code fix diffs, Terraform/K8s patches, WAF rules, Sigma/YARA detections, runs re-test verification | `passive` / patch in branch | Frontier Coding |
| **Triage & Correlation Agent** | Deduplicates findings across 400 tools, chains low/med issues into attack paths, scores CVSS/EPSS | `passive` | Fast / Cheap |
| **Report & Compliance Agent** | Generates executive summary, technical PoCs, remediation roadmap, SARIF, and PCI/OWASP matrices | `passive` | Fast / Mid |

**Context Hygiene:** When the Web Agent runs 15 scans producing 50 MB of JSON logs, those logs stay inside the **subagent's transcript and database**. Only structured `Finding` IDs + concise summary return to the Engagement Lead—keeping the main chat fast and accurate.

---

## 6. Plugins, Skills, Rules & Hooks (Security-Hardened)

Adopt Antigravity's exact **progressive-disclosure customization model**, upgraded with signing and permission manifests:

```text
~/.secapp/                         # Global machine config
├── config.yaml                    # App preferences, default LLM routing
├── vault.enc                      # Encrypted fallback store (OS keychain preferred)
├── profiles/                      # Built-in & custom domain profiles (fintech.yaml, ...)
├── tools/                         # 200-400 declarative tool manifests + parsers
├── plugins/                       # Signed bundles (tools + skills + rules + MCP)
└── skills/                        # Global reusable playbooks (SKILL.md)

<engagement-workspace>/.secapp/    # Project / engagement-scoped (Git-friendly)
├── scope.yaml                     # Signed Scope & Rules of Engagement (ROE)
├── RULES.md                       # Engagement-specific rules (24 KB cap, always-on)
├── skills/                        # Engagement-specific methodologies
├── hooks.json                     # Deterministic lifecycle hooks
└── report-templates/              # Custom client / compliance templates
```

### Key Mechanics
- **Priority Order:** Engagement Scope/Rules (highest) → Profile Rules → Global Rules → Built-in Defaults.
- **Hard Context Budgets:** Per-rule cap (e.g., 24 KB), shared rules budget (e.g., 20k tokens) with demotion to path pointers when exceeded, plus deduplication by file path.
- **Progressive Disclosure:** Skills (`SKILL.md`) inject only `name` + `description` until the agent needs a specific methodology (e.g., `skills/fintech-idempotency-audit/SKILL.md`).
- **Signed Plugins:** Community/internal plugins carry an **Ed25519 signature** and explicit **permission manifest** (`can_access_network`, `can_run_container`, `can_read_secrets`, `max_risk_tier`).
- **Deterministic Hooks:**
  - `PreToolExecute`: Scope validation + RPS check + command denylist.
  - `PostToolOutput`: Secret/PII redaction + auto-parse into unified `Finding` table.
  - `PreLLMEgress`: DLP scanner strips API keys, PANs, bearer tokens, private keys before any cloud LLM request.
  - `OnFindingCreated`: Deduplication + CVSS calculation + attack-graph link update.

---

## 7. Universal Multi-LLM Router (BYOK — All Providers)

Build a single **Rust `LlmProvider` trait** so you can plug in **any** LLM API key or local model and switch dynamically per agent:

### Supported Providers
1. **Native Adapters:** Anthropic (Claude), OpenAI (Responses/Chat), Google Gemini, AWS Bedrock, Google Vertex AI, Azure OpenAI.
2. **OpenAI-Compatible Universal Adapter** (covers dozens of providers via configurable `base_url` + API key + custom headers): OpenRouter, DeepSeek, Groq, Together, Fireworks, Mistral, Cohere, xAI, Perplexity, LiteLLM Proxy, enterprise gateways.
3. **Local / Air-Gapped Models:** Ollama, LM Studio, vLLM, llama.cpp server (essential for banks/fintechs with strict zero-data-egress rules).

### Smart Capabilities
- **Task-Based Routing Policies:**
  - *Triage / Parsing / Summaries* → Fast/low-cost model (or local model).
  - *Business Logic / Code Audit / Attack Chains* → Frontier reasoning model.
  - *Zero-Egress Engagements* → **Hard lock** to local/VPC endpoints only (cloud providers physically disabled for that project).
- **Fallback Chains & Rate Limits:** Automatic retry/backoff and fallback (e.g., `Primary → Secondary → Local`).
- **Cost & Token Metering:** Real-time spend tracking per engagement, per agent, and per tool loop, with hard daily/engagement dollar caps.
- **Zero-Plaintext Keys:** API keys live in the **OS Keychain** (Windows Credential Manager / macOS Keychain / Linux Secret Service) via Rust `keyring`; never written to logs, prompts, or `.secapp/` files.
- **Tool-Calling Normalization:** Normalizes provider-specific function-calling quirks into one internal schema with JSON-schema repair retry if a smaller/local model emits malformed arguments.

---

## 8. Data Storage, Knowledge Graph & 5-Layer Memory

### Storage Layout (Local-First)
- **SQLite (WAL mode)** per installation + per-engagement isolation:
  - `engagements`, `scopes`, `profiles`
  - `assets`, `services`, `endpoints`, `identities`, `edges` (**Attack-Path Knowledge Graph**)
  - `findings` (normalized + CVSS + CWE + OWASP/PCI tags + status + fingerprint hash for dedup)
  - `jobs`, `tool_runs`, `approvals`, `audit_log` (hash-chained)
  - `conversations`, `messages`, `llm_usage`
- **FTS5 + `sqlite-vec`:** Hybrid keyword + semantic vector search over past findings, tool docs, and methodologies.
- **Encrypted Evidence Store:** Content-addressed SHA-256 blobs (AES-256-GCM encrypted) for raw HTTP req/res, screenshots, PCAPs, diffs, and logs.
- **Transcripts:** Append-only `transcript.jsonl` (compact) and `transcript_full.jsonl` (full) per conversation.

### 5-Layer Memory (With Strict Client Isolation)
1. **Working Memory (Active Context):** Current task plan + active rules + 8–20 selected tool schemas + recent messages.
2. **Session Memory (Transcripts + Compaction):** Auto-compacts noisy scan output into structured summaries referencing artifact/finding IDs so long pentests never lose track.
3. **Structured Engagement Memory (Asset Graph + Findings DB):** Agents query **SQL/graph state** (*"give me all unauthenticated API endpoints touching `/transfer`"*), not just chat history! This is far more accurate than raw text memory.
4. **Methodology Memory (Rules, Skills, Profiles):** Reusable playbooks loaded via progressive disclosure.
5. **Cross-Engagement Learning (Opt-In, Sanitized Only):** Stores *generalized patterns & false-positive rules*—**strictly isolated per client/tenant workspace** so Client A's vulnerabilities, credentials, or source code can **never** leak into Client B's context.

---

## 9. Safety, Authorization & Compliance Architecture

For an offensive + defensive security tool to be safe and enterprise-ready:
- **Mandatory Engagement Scope (`scope.yaml`):** Every active tool invocation verifies target IP/CIDR/hostname/repo/account against an allowlist and denylist (e.g., excluding live payment rails or third-party CDNs) + permitted time window.
- **Egress Firewalling on Tool Containers:** Container network namespaces route through a local Go proxy/firewall that **drops** any packet leaving the approved target scope (blocking accidental SSRF/pivot/DNS leakage to unapproved hosts).
- **Risk-Tier Approval Gates (HITL):**
  - `passive` → auto-run
  - `active_safe` → auto-run if permitted by project policy
  - `intrusive` / `exploit_verify` / `destructive` → **paused until human clicks Approve** with exact command, target, and expected impact shown.
- **Tamper-Evident Audit Chain:** Each audit row includes `prev_hash` + `SHA-256(timestamp, actor, agent, tool, args, target, approval_id, output_hash)`—exportable for SOC 2 / client legal proof.
- **DLP & Credential Handling:** Test credentials stay in the Vault and are injected into tool containers at runtime only, never printed into chat or sent to cloud LLMs.

---

## 10. Suggested Monorepo Structure

```text
secworkbench/
├── apps/
│   ├── desktop/              # Tauri v2 (Rust shell) + React/TS/Tailwind UI
│   └── cli/                  # Optional headless CLI (CI/CD & automation)
├── crates/                   # Rust workspace
│   ├── core-engine/          # Agent loop, state machine, orchestration
│   ├── llm-router/           # Unified BYOK adapters, DLP, metering, fallback
│   ├── scope-policy/         # Non-LLM Scope/ROE & approval gatekeeper
│   ├── memory-graph/         # SQLite/FTS5/sqlite-vec + Asset Graph + compaction
│   ├── vault-crypto/         # OS keychain, AES-256-GCM evidence store
│   ├── audit-log/            # SHA-256 hash-chained immutable logger
│   └── plugin-runtime/       # Ed25519 verification + WASM (wasmtime) host
├── services/
│   └── tool-fabric-go/       # Go gRPC worker: scheduler, container runner,
│                             # egress proxy, MCP bridge, output parsers
├── proto/                    # Shared Protobuf definitions (Rust <-> Go <-> UI)
├── catalog/
│   ├── tools/                # 200-400 declarative YAML tool manifests
│   ├── profiles/             # fintech.yaml, webapp.yaml, cloud.yaml, ad.yaml...
│   ├── skills/               # SKILL.md playbooks per methodology
│   └── rules/                # Default security & compliance rule packs
├── parsers/                  # WASM / Go / Python output normalizers -> Finding
└── docker/                   # Minimal hardened base images per tool category
```

---

## 11. Phased Build Roadmap

| Phase | Goal | Key Deliverables | Est. Timeline |
| :--- | :--- | :--- | :--- |
| **Phase 1: Core Foundation (MVP)** | Working desktop app + safe agent loop + BYOK LLMs | Tauri v2 + React UI (Sidebar/Chat/Findings); Rust daemon + SQLite; `llm-router` (OpenAI, Anthropic, Gemini, Ollama); Vault; Scope Gatekeeper; Audit Log; 10–15 core tools via Go worker | 6–8 weeks |
| **Phase 2: Tool Fabric & Profiles** | Scale to ~75–100 high-value tools + Auto-Selection | 3-Tier Dynamic Tool Registry + semantic router; normalized Finding/SARIF pipeline + dedup; Docker/Podman egress-filtered runner; first 5 profiles (**Web, API, Fintech, Cloud, SAST**) + Auto-Detect | 6–8 weeks |
| **Phase 3: Multi-Agent & Memory** | Autonomous parallel teamwork + Asset Graph | Lead + Recon/Web/API/Fintech/SAST/Report subagents; Asset & Attack-Path Graph UI; transcript compaction; Skills/Rules/Hooks engine; HITL approval queue | 6–8 weeks |
| **Phase 4: Scale to 200–400 Tools + Defensive** | Broad offensive + blue/purple coverage | Expand catalog to 200–400 tools (AD, Mobile, Binary, AI-Sec, Web3, DFIR, Sigma/YARA, CIS); MCP bridge; signed WASM plugins; compliance report generator (PCI-DSS/OWASP/SOC 2) | 8–12 weeks |
| **Phase 5: Enterprise & Hardening** | Team/production readiness | Optional Postgres + multi-user RBAC server mode; MicroVM (Firecracker) isolation option; SSO; signed installers & auto-updater; red-team self-audit of the platform against prompt injection & escape | 6–10 weeks |

*(Estimates assume a focused small team of 2–4 engineers; a solo developer should ship **Phase 1 with 10–15 essential tools** first and expand the catalog iteratively via manifests rather than trying to integrate 400 tools on day one.)*

---

## 12. Biggest Engineering Traps to Avoid

1. **Building 400 integrations before the manifest/parser standard is solid** → Freeze the YAML manifest + unified `Finding` schema first, prove it on 15 tools across 3 formats (JSON, XML, SARIF), *then* scale.
2. **Dumping all tool schemas into prompts** → Always use the 3-tier dynamic router (max 8–20 tools active per turn).
3. **Trusting the LLM for scope/safety** → Enforce scope, egress firewall, DLP, and approvals strictly in Rust/Go.
4. **Polluting memory across clients** → Hard physical DB separation per engagement/client by default.
5. **Unbounded raw scan output in chat** → Store raw output in encrypted files/DB, pass compact summaries + IDs to the LLM.
6. **Direct host execution of untrusted tools** → Always isolate CLI tools inside egress-restricted containers; reserve native execution for vetted Go adapters.
