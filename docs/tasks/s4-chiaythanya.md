# Stage 4 Task Summary — Chiaythanya (`feat/s4-chiaythanya-native-tools-mcp`)

> **Scope:** S4-P3 & S4-P4 — Native Multi-Provider Tool-Calling, HITL Pause/Resume, Live MCP Bridge, and Parallel Subagent Orchestration.

---

## Completed Changes (Exclusive Owned Paths Only)

### 1. Native Multi-Provider Tool-Calling (`S4-P3a`)
- **[`crates/crenel-llm/src/lib.rs`](../../crates/crenel-llm/src/lib.rs)**
  - Added `ToolSchema`, `ToolCallRequest`, `ToolChatMessage`, `ToolChatRequest`, `ToolStreamEvent`, and `stream_chat_with_tools(...)`.
  - Implemented native structured tool-calling adapters + pure JSON/SSE parsers for:
    - **OpenAI / OpenRouter / DeepSeek / Custom** (`accumulate_openai_tool_call_delta`, `parse_openai_tool_calls`)
    - **Anthropic** (`tool_use` blocks, `partial_json` streaming, `parse_anthropic_tool_use`)
    - **Gemini** (`functionCall` / `functionResponse`, `parse_gemini_function_calls`)
    - **Ollama** (`message.tool_calls`, `parse_ollama_tool_calls`)
  - Kept existing `ChatMessage`, `UnifiedChatRequest`, `UnifiedStreamEvent`, and `stream_chat` 100% backwards-compatible so `crates/creneld/src/main.rs` (owned by Pavan) compiles without modification.
  - Also fixed: OpenAI `[DONE]` outer loop break, Gemini `x-goog-api-key` header + `systemInstruction` + `maxOutputTokens`, Anthropic `thinking` budget guard when `max_tokens <= 1024`.
  - Added unit tests for all 4 provider tool-call parsing shapes.
- **[`crates/crenel-llm/src/pricing.rs`](../../crates/crenel-llm/src/pricing.rs)**
  - Fixed `haiku` pricing branch being shadowed by `m.contains("claude")` + added unit test.

### 2. Real HITL Pause/Resume & Parallel Subagent Orchestration (`S4-P3b` & `S4-P4b`)
- **[`crates/creneld/src/s3_agent.rs`](../../crates/creneld/src/s3_agent.rs)**
  - Wired `stream_chat_with_tools` into `run_agent_loop` with `<tool_call>` tag fallback for models without native function-calling.
  - Implemented `PausedAgentRun` persistence store (`store_paused_run`, `take_paused_run`) and HITL pause/resume:
    - Emits `agent_approval_required { run_id, approval_id, tool, risk_tier, command_preview, target }` when `PolicyDecision::Ask` triggers.
    - Added `GET /api/s3/agent/runs/paused` and `POST /api/s3/agent/runs/{run_id}/resume` (`{ approval_id, decision: "approved" | "denied" }`).
    - Audits every pause and operator decision; emits `agent_resumed` and continues from `next_step` with full message context.
  - Added `POST /api/s3/agent/orchestrate` running up to 3 concurrent scoped subagents (`JoinSet`), each with a 4-step native/tag tool-calling loop (safe HITL stop on `queued_approval`), per-subagent `CancellationToken` tracking in `state.active_cancels`, and deduplicated finding counts.
  - Security fixes: rejected non-`http://`/`https://` schemes in `browser_navigate`, enforced `workspace_root` canonical prefix check in `read_file`, added `.kill_on_drop(true)` in `run_command`, registered agent cancel tokens in `state.active_cancels`.
  - Added unit tests for HITL pause/resume `approval_id` validation, `browser_navigate` scheme guard, live MCP tool indexing inside the BM25 router, and concurrent subagent individual cancellation.

### 3. Live MCP Client Bridge (`S4-P4a`)
- **[`crates/crenel-custom/src/lib.rs`](../../crates/crenel-custom/src/lib.rs)**
  - Added `McpToolSchema`, `McpServerStatus`, and `normalize_mcp_tools_list(server_name, payload)` (tagging tools `source: "mcp:<server>"`).
  - Fixed UTF-8 byte-boundary truncation in `discover_rules` and YAML frontmatter newline/quote sanitization in `create_skill_file`.
  - Added unit test `normalizes_mcp_tools_list_payload`.
- **[`crates/creneld/src/l4.rs`](../../crates/creneld/src/l4.rs)**
  - Implemented live MCP JSON-RPC client supporting both `stdio` (shell-free `Command::new(bin).args(...)` with 10s timeout) and `http` / `streamable-http` (JSON & SSE responses).
  - Exposed routes:
    - `GET /api/customizations/mcp/status`
    - `POST /api/customizations/mcp/{name}/connect`
    - `POST /api/customizations/mcp/{name}/disconnect`
    - `POST /api/customizations/mcp/{name}/call`
  - Enforced `crenel_policy::evaluate(&rules, "mcp_tool", ...)`, `crenel_dlp::redact`, and `state.audit` logging on every MCP tool call.
  - Wired `list_connected_mcp_tools()` into both `s3_agent.rs`'s `build_tool_schemas()` (callable as `mcp__<server>__<tool>`) and `search_tools` BM25 router (`mcp_tools_as_manifests()` tagged `source: "mcp:<server>"`).
  - Fixed `handle_stop_subagent` to cancel the subagent's live `CancellationToken` and drained `stderr` in `handle_spawn_task` to avoid pipe deadlocks.

### 4. Desktop UI Updates (Theme CSS Variables Only)
- **[`apps/desktop/src/lib/l4Api.ts`](../../apps/desktop/src/lib/l4Api.ts)** — added `McpToolSchema`, `McpServerStatus`, `ensureOk()` HTTP status checks, `getMcpStatus`, `connectMcp`, `disconnectMcp`, `callMcpTool`, `stopSubagent`.
- **[`apps/desktop/src/components/AgentModePanel.tsx`](../../apps/desktop/src/components/AgentModePanel.tsx)** — added `thought` SSE rendering, inline **Approve & Resume / Deny & Resume** HITL card, Stop button (`AbortController`), Parallel Subagents launcher (up to 3 presets), unified daemon env var resolution, zero hardcoded hex colors.
- **[`apps/desktop/src/components/L4Panels.tsx`](../../apps/desktop/src/components/L4Panels.tsx)** — added live MCP connection status, discovered tool count, Connect/Disconnect buttons, inline Test Tool runner, `streamable-http` transport option, and subagent Stop button.

---

## Integration Notes for Team Lead (Pavan)
- **Zero edits were made to `crates/creneld/src/main.rs`**, `Cargo.toml`, `apps/desktop/src/lib/api.ts`, `crates/crenel-storage/**`, `apps/desktop/src-tauri/**`, or `services/tool-fabric-go/**`.
- All new routes in `s3_agent::routes()` and `l4::routes()` are automatically mounted by existing router merges in `main.rs`.
- **Optional follow-up in `main.rs`:** During PR integration, if you want the main chat pane to also use `ToolStreamEvent::ToolCall`, add a match arm in `main.rs` and optionally swap `apiFetch()` into `l4Api.ts` and `AgentModePanel.tsx` for CSRF header injection (`x-crenel-csrf-token`).

## Verification Status
- **Passed (Rust `1.101.0` & Node `v22.14.0` installed locally in `$HOME`):**
  - `cargo test --workspace` — **0 failures, 0 code warnings** (all new unit tests in `crenel-llm`, `crenel-custom`, `creneld::l4`, and `creneld::s3_agent` passed, plus `self_security_regression_suite`).
  - `npm ci && npm run build:desktop` (`tsc -b && vite build`) — **0 errors** (3,271 modules transformed, built in 7.59s).
  - Pre-existing manifest warnings only (`unused workspace dependency`, unused `async-trait` in `crenel-llm/Cargo.toml`, etc.; untouched to keep diff minimal).
