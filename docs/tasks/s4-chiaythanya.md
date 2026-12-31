# Stage 4 Task Sheet — Chiaythanya (Agent, LLM & MCP)

**Branch:** `feat/s4-chiaythanya-native-tools-mcp`  
**Role:** Native Tool-Calling, HITL Pause/Resume, Live MCP Bridge & Parallel Subagents  
**Master Plan:** [`../stage4-team-plan.md`](../stage4-team-plan.md)

## Exclusive File Ownership
- `crates/crenel-llm/**`
- `crates/crenel-custom/**`
- `crates/creneld/src/s3_agent.rs`
- `crates/creneld/src/l4.rs`
- `apps/desktop/src/components/AgentModePanel.tsx`
- `apps/desktop/src/components/L4Panels.tsx`
- `apps/desktop/src/lib/l4Api.ts`

## Do NOT Edit
- `services/tool-fabric-go/**`, `crates/crenel-storage/**`, `apps/desktop/src-tauri/**`
- `crates/creneld/src/main.rs` (expose routes cleanly; Pavan mounts in `main.rs`)

## Checklist
- [ ] **S4-P3a — Native Structured Multi-Provider Tool-Calling**
  - [ ] Add `tools: Vec<ToolSchema>` and tool-result message support to `UnifiedChatRequest` in `crates/crenel-llm/src/lib.rs`.
  - [ ] Emit `UnifiedStreamEvent::ToolCall { id, name, arguments_json }` for OpenAI/OpenRouter/DeepSeek/Custom (`tool_calls`), Anthropic (`tool_use`), Gemini (`functionCall`), and Ollama (`message.tool_calls`).
  - [ ] Keep text `<tool_call>` fallback for models without native tool-calling.
  - [ ] Add unit tests covering each provider's JSON/SSE tool-call format.
- [ ] **S4-P3b — Real HITL Pause/Resume in Agent Loop**
  - [ ] Persist paused `AgentRunState` (messages, step index, pending tool call, `approval_id`) on `PolicyDecision::Ask` in `s3_agent.rs`.
  - [ ] Emit `agent_approval_required` SSE event and suspend cleanly.
  - [ ] Add `POST /api/s3/agent/runs/{run_id}/resume` (`approved` / `denied`), audit decision, and resume from saved step.
  - [ ] Add inline **Approve / Deny** card in `AgentModePanel.tsx` showing tool, command preview, target, and risk tier.
- [ ] **S4-P4a — Live MCP Client Bridge (`stdio` + `streamable-http`)**
  - [ ] Implement `tools/list` discovery and `tools/call` execution in `crates/crenel-custom` / `crates/creneld/src/l4.rs` gated by policy, scope, DLP, and audit chain.
  - [ ] Feed discovered MCP tools into the 3-tier BM25 router tagged `source: "mcp:<server>"`.
  - [ ] Show live connection state, tool count, Connect/Disconnect, and Test Tool controls in `L4Panels.tsx` / `l4Api.ts`.
- [ ] **S4-P4b — Parallel Lead & Subagent Orchestration**
  - [ ] Wire the 11 security subagent presets so a Lead agent can spawn up to 3 concurrent scoped subagents.
  - [ ] Stream live progress badges, support per-subagent cancellation, and merge deduplicated findings into SQLite.
- [ ] **Automated Tests**
  - [ ] Multi-provider tool-call parser tests.
  - [ ] HITL pause/resume tests (`approved` and `denied` paths).
  - [ ] MCP `tools/list` normalization tests.
  - [ ] Concurrent subagent cancellation test.

## Verify Before PR
```bash
cargo test --workspace
npm run build:desktop
```
