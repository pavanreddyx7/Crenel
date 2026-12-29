# Crenel — Agentic Cybersecurity Desktop Workbench

**Crenel** (named after the castle battlement opening used to observe, defend, and act) is a **Kali Linux–first** desktop cybersecurity platform built with **Tauri v2 (Rust) + React/TypeScript + Go + Python**, combining an Antigravity-style multi-agent **Overview** workspace with a **200–400 tool** offensive & defensive catalog, **domain auto-selection profiles** (Fintech, Web App, API, Cloud, AD, Mobile, AI/LLM, Blue Team), **universal BYOK multi-LLM routing**, and a built-in **Burp-lite `Proxy & Repeater`**.

---

## Official Brand Logos & Theme Tokens

![Crenel Official Dark & Light Mode Logos](./assets/logos/crenel-logo-preview.png)

| Mode | Theme Name | Background | Owl Mark | Accent (Eyes) | Asset File |
| :--- | :--- | :---: | :---: | :---: | :--- |
| **Dark Mode (Default)** | **Crimson Red Team** | `#0E080A` | `#F5F0F1` | `#F43F5E` | [`assets/logos/crenel-dark-crimson-red.png`](./assets/logos/crenel-dark-crimson-red.png) |
| **White / Light Mode** | **Obsidian Teal (Classic)** | `#F8FAFC` | `#0D0E10` | `#0D9488` | [`assets/logos/crenel-light-obsidian-teal.png`](./assets/logos/crenel-light-obsidian-teal.png) |
| *Reference (Dark Obsidian)* | *Obsidian Teal (Classic Dark)* | `#0D0E10` | `#F4F4F5` | `#2DD4BF` | [`assets/logos/crenel-obsidian-teal-classic.png`](./assets/logos/crenel-obsidian-teal-classic.png) |

---

## Project Folder Structure

```text
Crenel/
├── README.md
├── assets/
│   ├── logos/
│   │   ├── crenel-dark-crimson-red.png       # Dark Mode logo (1024x1024)
│   │   ├── crenel-light-obsidian-teal.png    # White/Light Mode logo (1024x1024)
│   │   ├── crenel-obsidian-teal-classic.png  # Classic Obsidian Teal dark reference
│   │   └── crenel-logo-preview.png           # Side-by-side Dark vs Light preview
│   └── references/
│       └── overview-bar-reference.png        # Reference Overview bar layout
├── docs/
│   ├── crenel-core-master-plan.md            # Stage 1 Master Plan (BYOK Antigravity-like Core)
│   ├── team-workflow-and-day1-tasks.md       # 2-person parallel workflow, branches & Day 1 tasks
│   ├── antigravity-research.md               # Baseline research of Antigravity Desktop App
│   ├── architecture-plan.md                  # Stage 2 Security Platform vision
│   └── leveled-development-plan.md           # Stage 2 Kali Security roadmap
```

---

## Planning Documents

1. **[Stage 1 Master Plan — Crenel Core (`docs/crenel-core-master-plan.md`)](./docs/crenel-core-master-plan.md)**
   - Complete **Antigravity-like desktop app** plan first using **BYOK LLM API keys** (**OpenAI/Codex, Anthropic Claude, Google Gemini, DeepSeek, OpenRouter, Custom OpenAI-compat, and local Ollama**), Tauri v2 + React/TS + Rust `creneld` + SQLite, full UI wireframes, dual brand themes, OS sandbox, and **Level 0 → Level 5** roadmap — built with clean seams for Stage 2 security features.
2. **[2-Person Team Plan & Day 1 Tasks (`docs/team-workflow-and-day1-tasks.md`)](./docs/team-workflow-and-day1-tasks.md)**
   - Git branching & Team Lead PR review workflow, parallel Level 0–5 ownership split, and exact Day 1 checklists for both developers (`feat/l0-core-foundation` & `feat/l0-desktop-ui-shell`).
3. **[Baseline Research (`docs/antigravity-research.md`)](./docs/antigravity-research.md)**
   - Deep-dive research report on the Google Antigravity Desktop App (features, UI, settings, architecture, memory, communication, security/privacy, labeled `CONFIRMED` / `INFERRED` / `UNKNOWN`).
4. **[Stage 2 Architecture Plan (`docs/architecture-plan.md`)](./docs/architecture-plan.md)**
   - Full **Crenel Security Edition** vision (Go Tool Fabric, 200–400 offensive & defensive tools, domain auto-selection profiles, hardened plugins/skills, non-LLM scope/egress enforcement).
5. **[Stage 2 Leveled Development Plan (`docs/leveled-development-plan.md`)](./docs/leveled-development-plan.md)**
   - Kali Linux security expansion roadmap, **Overview bar** spec, and Burp-lite **`Proxy & Repeater`** design.

---

## Next Step: Level 0 Scaffolding (Kali Linux Ready)
Once ready, generate icons directly from the logo assets:
```bash
pnpm tauri icon assets/logos/crenel-dark-crimson-red.png
```
