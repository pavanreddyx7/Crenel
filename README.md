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
└── docs/
    ├── architecture-plan.md                  # Full system architecture & tech stack
    └── leveled-development-plan.md           # Level 0 → Level 6 Kali Linux build plan
```

---

## Planning Documents

1. **[Architecture & Engineering Plan (`docs/architecture-plan.md`)](./docs/architecture-plan.md)**
   - Rust + Go + TypeScript/Tauri v2 + Python stack, 3-tier dynamic registry for 200–400 tools, auto-selection profiles, hardened plugins/skills/rules/hooks, multi-agent roles, BYOK LLM router, non-LLM scope/egress enforcement, encrypted storage, and 5-layer memory.
2. **[Leveled Development Plan (`docs/leveled-development-plan.md`)](./docs/leveled-development-plan.md)**
   - **Level 0 → Level 6** roadmap, **Overview bar** spec (`Review`, `Files`, `Terminal`, `Browser`, **`Proxy & Repeater` Burp-lite**, `Plugins >`, `Subagents`, `Background Tasks`, `Artifacts`), Go MITM Proxy design, and **Kali Linux–first** Day-1 dev setup.

---

## Next Step: Level 0 Scaffolding (Kali Linux Ready)
Once ready, generate icons directly from the logo assets:
```bash
pnpm tauri icon assets/logos/crenel-dark-crimson-red.png
```
