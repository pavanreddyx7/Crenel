import React from "react";
import { X, Plus, Trash2, Play, Square, RefreshCw, Bot, Clock, Puzzle } from "lucide-react";
import {
  addCustomAgent,
  addMcp,
  callMcpTool,
  connectMcp,
  createAutomation,
  createSkill,
  deleteAutomation,
  deleteCustomAgent,
  deleteMcp,
  deleteSubagent,
  disconnectMcp,
  getCustomizations,
  getMcpStatus,
  killTask,
  listAutomations,
  listSubagents,
  listTasks,
  setAutomationEnabled,
  spawnSubagent,
  spawnTask,
  stopSubagent,
  testRunAutomation,
  togglePlugin,
  type Automation,
  type BackgroundTask,
  type CustomizationsSnapshot,
  type McpServerStatus,
  type SubagentRecord,
} from "../lib/l4Api";

export function PluginsDrawer({
  root,
  onClose,
}: {
  root: string;
  onClose: () => void;
}) {
  const [tab, setTab] = React.useState<"plugins" | "skills" | "agents" | "mcp" | "hooks">("plugins");
  const [data, setData] = React.useState<CustomizationsSnapshot | null>(null);
  const [skillName, setSkillName] = React.useState("");
  const [skillDesc, setSkillDesc] = React.useState("");
  const [mcpName, setMcpName] = React.useState("");
  const [mcpTarget, setMcpTarget] = React.useState("");
  const [mcpTransport, setMcpTransport] = React.useState("stdio");
  const [mcpStatuses, setMcpStatuses] = React.useState<McpServerStatus[]>([]);
  const [mcpBusy, setMcpBusy] = React.useState<string | null>(null);
  const [mcpTestOut, setMcpTestOut] = React.useState<string>("");
  const [agName, setAgName] = React.useState("");
  const [agRole, setAgRole] = React.useState("");

  const refresh = React.useCallback(async () => {
    const [cust, mcp] = await Promise.all([
      getCustomizations(root),
      getMcpStatus().catch(() => [] as McpServerStatus[]),
    ]);
    setData(cust);
    setMcpStatuses(mcp);
  }, [root]);

  React.useEffect(() => {
    void refresh();
  }, [refresh]);

  return (
    <section
      className="flex h-full w-[480px] max-w-[50vw] shrink-0 flex-col border-l"
      style={{ backgroundColor: "var(--bg-base)", borderColor: "var(--border-subtle)" }}
    >
      <div className="flex h-11 shrink-0 items-center justify-between border-b px-3" style={{ borderColor: "var(--border-subtle)" }}>
        <div className="flex items-center gap-1.5 overflow-x-auto text-[11.5px]">
          <Puzzle className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />
          {(["plugins", "skills", "agents", "mcp", "hooks"] as const).map((t) => (
            <button
              key={t}
              type="button"
              onClick={() => setTab(t)}
              className="rounded px-2 py-1 font-medium capitalize"
              style={{
                backgroundColor: tab === t ? "var(--accent-soft)" : "transparent",
                color: tab === t ? "var(--accent)" : "var(--text-secondary)",
              }}
            >
              {t === "skills" ? "Skills & Rules" : t}
            </button>
          ))}
        </div>
        <div className="flex items-center gap-1">
          <button type="button" onClick={() => void refresh()} style={{ color: "var(--text-secondary)" }}>
            <RefreshCw className="h-3.5 w-3.5" />
          </button>
          <button type="button" onClick={onClose} style={{ color: "var(--text-muted)" }}>
            <X className="h-4 w-4" />
          </button>
        </div>
      </div>

      <div className="flex-1 space-y-3 overflow-y-auto p-3.5 text-[12px]">
        {!data ? (
          <div style={{ color: "var(--text-muted)" }}>Loading customizations…</div>
        ) : tab === "plugins" ? (
          data.plugins.map((p) => (
            <div key={p.id} className="flex items-center justify-between rounded-xl p-3" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
              <div>
                <div className="font-semibold">{p.name}</div>
                <div className="mt-0.5 text-[11px]" style={{ color: "var(--text-muted)" }}>{p.description}</div>
              </div>
              <input
                type="checkbox"
                checked={p.enabled}
                onChange={(e) => void togglePlugin(p.id, e.target.checked).then(refresh)}
              />
            </div>
          ))
        ) : tab === "skills" ? (
          <div className="space-y-4">
            <div className="space-y-2 rounded-xl p-3" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
              <div className="flex justify-between font-semibold">
                <span>Rules Budget</span>
                <span className="font-mono text-[11px]" style={{ color: "var(--accent)" }}>
                  {data.total_rule_tokens} / {data.rules_budget_tokens} tok
                </span>
              </div>
              {data.rules.length === 0 ? (
                <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>No AGENTS.md / GEMINI.md / .crenel/rules/*.md found.</div>
              ) : (
                data.rules.map((r) => (
                  <div key={r.path} className="rounded p-2 font-mono text-[11px]" style={{ backgroundColor: "var(--bg-elevated)" }}>
                    <div className="truncate">{r.path}</div>
                    <div style={{ color: "var(--text-muted)" }}>
                      {r.scope} · {r.bytes}B · ~{r.est_tokens} tok {r.truncated ? "· capped 24KB" : ""} {r.demoted_to_pointer ? "· demoted" : ""}
                    </div>
                  </div>
                ))
              )}
            </div>

            <div className="space-y-2 rounded-xl p-3" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
              <div className="font-semibold">Skills ({data.skills.length})</div>
              {data.skills.map((s) => (
                <div key={s.path} className="rounded p-2" style={{ backgroundColor: "var(--bg-elevated)" }}>
                  <div className="font-mono font-semibold" style={{ color: "var(--accent)" }}>{s.name}</div>
                  <div className="text-[11px]" style={{ color: "var(--text-secondary)" }}>{s.description}</div>
                </div>
              ))}
              <div className="flex gap-1.5 pt-1">
                <input value={skillName} onChange={(e) => setSkillName(e.target.value)} placeholder="skill-name" className="w-32 rounded px-2 py-1 text-[11.5px] outline-none" style={{ backgroundColor: "var(--bg-elevated)", color: "var(--text-primary)" }} />
                <input value={skillDesc} onChange={(e) => setSkillDesc(e.target.value)} placeholder="Description" className="flex-1 rounded px-2 py-1 text-[11.5px] outline-none" style={{ backgroundColor: "var(--bg-elevated)", color: "var(--text-primary)" }} />
                <button
                  type="button"
                  onClick={() => {
                    if (!skillName.trim()) return;
                    void createSkill({ root, name: skillName, description: skillDesc || "Custom workflow", instructions: "Follow project conventions." }).then(() => {
                      setSkillName("");
                      setSkillDesc("");
                      void refresh();
                    });
                  }}
                  className="rounded px-2.5 py-1 text-[11px] font-semibold text-white"
                  style={{ backgroundColor: "var(--accent)" }}
                >
                  <Plus className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
          </div>
        ) : tab === "agents" ? (
          <div className="space-y-2">
            {data.agents.map((a) => (
              <div key={a.id} className="flex items-center justify-between rounded-xl p-3" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
                <div>
                  <div className="font-semibold">{a.name} <span className="font-mono text-[10.5px]" style={{ color: "var(--text-muted)" }}>({a.role})</span></div>
                </div>
                <button type="button" onClick={() => void deleteCustomAgent(a.id).then(refresh)} style={{ color: "var(--status-err)" }}>
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
            ))}
            <div className="flex gap-1.5">
              <input value={agName} onChange={(e) => setAgName(e.target.value)} placeholder="Agent name" className="flex-1 rounded px-2 py-1.5 text-[11.5px] outline-none" style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-primary)" }} />
              <input value={agRole} onChange={(e) => setAgRole(e.target.value)} placeholder="Role" className="w-32 rounded px-2 py-1.5 text-[11.5px] outline-none" style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-primary)" }} />
              <button
                type="button"
                onClick={() => {
                  if (!agName.trim()) return;
                  void addCustomAgent({ name: agName, role: agRole || "Worker", model_hint: "inherit", system_prompt: "Be concise." }).then(() => {
                    setAgName("");
                    setAgRole("");
                    void refresh();
                  });
                }}
                className="rounded px-2.5 text-white"
                style={{ backgroundColor: "var(--accent)" }}
              >
                Add
              </button>
            </div>
          </div>
        ) : tab === "mcp" ? (
          <div className="space-y-2.5">
            {data.mcp_servers.map((m) => {
              const st = mcpStatuses.find((s) => s.name === m.name);
              const connected = Boolean(st?.connected);
              return (
                <div key={m.name} className="space-y-2 rounded-xl p-3" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
                  <div className="flex items-center justify-between gap-2">
                    <div className="min-w-0">
                      <div className="flex items-center gap-1.5 font-mono font-semibold">
                        <span>{m.name}</span>
                        <span className="text-[10px] uppercase" style={{ color: "var(--accent)" }}>{m.transport}</span>
                        <span
                          className="rounded px-1.5 py-0.5 text-[9.5px]"
                          style={{
                            backgroundColor: "var(--bg-elevated)",
                            color: connected ? "var(--status-ok)" : "var(--text-muted)",
                          }}
                        >
                          {connected ? `Connected · ${st?.tool_count ?? 0} tools` : "Offline"}
                        </span>
                      </div>
                      <div className="truncate font-mono text-[11px]" style={{ color: "var(--text-muted)" }}>{m.target}</div>
                    </div>
                    <div className="flex shrink-0 items-center gap-1.5">
                      <button
                        type="button"
                        disabled={mcpBusy === m.name}
                        onClick={() => {
                          setMcpBusy(m.name);
                          const p = connected ? disconnectMcp(m.name) : connectMcp(m.name);
                          void p
                            .catch((e) => setMcpTestOut(`MCP error (${m.name}): ${String(e)}`))
                            .finally(() => {
                              setMcpBusy(null);
                              void refresh();
                            });
                        }}
                        className="rounded px-2 py-0.5 text-[10.5px] font-medium disabled:opacity-40"
                        style={{
                          backgroundColor: connected ? "var(--bg-elevated)" : "var(--accent)",
                          color: connected ? "var(--text-secondary)" : "var(--bg-base)",
                        }}
                      >
                        {mcpBusy === m.name ? "…" : connected ? "Disconnect" : "Connect"}
                      </button>
                      <button type="button" onClick={() => void deleteMcp(m.name).then(refresh)} style={{ color: "var(--status-err)" }}>
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </div>
                  {st?.last_error && (
                    <div className="rounded p-1.5 font-mono text-[10.5px]" style={{ backgroundColor: "var(--bg-elevated)", color: "var(--status-err)" }}>
                      {st.last_error}
                    </div>
                  )}
                  {connected && st && st.tools.length > 0 && (
                    <div className="space-y-1">
                      {st.tools.map((t) => (
                        <div key={t.name} className="flex items-center justify-between gap-2 rounded p-1.5" style={{ backgroundColor: "var(--bg-elevated)" }}>
                          <div className="min-w-0">
                            <div className="truncate font-mono text-[10.5px] font-semibold" style={{ color: "var(--accent)" }}>
                              {t.name} <span style={{ color: "var(--text-muted)" }}>({t.source})</span>
                            </div>
                            <div className="truncate text-[10px]" style={{ color: "var(--text-secondary)" }}>{t.description}</div>
                          </div>
                          <button
                            type="button"
                            onClick={() => {
                              setMcpTestOut(`Calling ${m.name}.${t.name}…`);
                              void callMcpTool(m.name, t.name, {})
                                .then((r) => setMcpTestOut(r.output))
                                .catch((e) => setMcpTestOut(`Test failed: ${String(e)}`));
                            }}
                            className="shrink-0 rounded px-1.5 py-0.5 text-[10px]"
                            style={{ border: "1px solid var(--border-subtle)", color: "var(--text-primary)" }}
                          >
                            Test
                          </button>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              );
            })}
            {mcpTestOut && (
              <pre className="max-h-36 overflow-auto whitespace-pre-wrap break-all rounded p-2 font-mono text-[10.5px]" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}>
                {mcpTestOut}
              </pre>
            )}
            <div className="flex gap-1.5">
              <input value={mcpName} onChange={(e) => setMcpName(e.target.value)} placeholder="server-name" className="w-28 rounded px-2 py-1.5 text-[11.5px] outline-none" style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-primary)" }} />
              <select value={mcpTransport} onChange={(e) => setMcpTransport(e.target.value)} className="rounded px-1.5 text-[11px]" style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-primary)" }}>
                <option value="stdio">stdio</option>
                <option value="streamable-http">streamable-http</option>
                <option value="http">http</option>
              </select>
              <input value={mcpTarget} onChange={(e) => setMcpTarget(e.target.value)} placeholder="npx ... or https://..." className="flex-1 rounded px-2 py-1.5 font-mono text-[11px] outline-none" style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-primary)" }} />
              <button
                type="button"
                onClick={() => {
                  if (!mcpName.trim() || !mcpTarget.trim()) return;
                  void addMcp({ name: mcpName, transport: mcpTransport, target: mcpTarget }).then(() => {
                    setMcpName("");
                    setMcpTarget("");
                    void refresh();
                  });
                }}
                className="rounded px-2.5 text-white"
                style={{ backgroundColor: "var(--accent)" }}
              >
                Add
              </button>
            </div>
          </div>
        ) : (
          <div className="space-y-2">
            {data.hooks.length === 0 ? (
              <div style={{ color: "var(--text-muted)" }}>No hooks configured in <code>.crenel/hooks.json</code>.</div>
            ) : (
              data.hooks.map((h, i) => (
                <div key={i} className="rounded-lg p-2.5 font-mono text-[11px]" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
                  <div style={{ color: "var(--accent)" }}>{h.event}</div>
                  <div>{h.command}</div>
                </div>
              ))
            )}
          </div>
        )}
      </div>
    </section>
  );
}

export function SubagentsPanel({ onClose, onChanged }: { onClose: () => void; onChanged: () => void }) {
  const [list, setList] = React.useState<SubagentRecord[]>([]);
  const [role, setRole] = React.useState("");
  const [prompt, setPrompt] = React.useState("");
  const [mode, setMode] = React.useState("inherit");

  const refresh = React.useCallback(async () => {
    setList(await listSubagents());
    onChanged();
  }, [onChanged]);

  React.useEffect(() => {
    void refresh();
  }, [refresh]);

  return (
    <section className="flex h-full w-[420px] max-w-[46vw] shrink-0 flex-col border-l" style={{ backgroundColor: "var(--bg-base)", borderColor: "var(--border-subtle)" }}>
      <div className="flex h-11 shrink-0 items-center justify-between border-b px-3" style={{ borderColor: "var(--border-subtle)" }}>
        <div className="flex items-center gap-2 text-[13px] font-semibold"><Bot className="h-4 w-4" style={{ color: "var(--accent)" }} /> Subagents</div>
        <button type="button" onClick={onClose} style={{ color: "var(--text-muted)" }}><X className="h-4 w-4" /></button>
      </div>
      <div className="flex-1 space-y-3 overflow-y-auto p-3 text-[12px]">
        <div className="space-y-1.5 rounded-xl p-3" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
          <input value={role} onChange={(e) => setRole(e.target.value)} placeholder="Role (e.g. Code Reviewer)" className="w-full rounded px-2 py-1.5 outline-none" style={{ backgroundColor: "var(--bg-elevated)", color: "var(--text-primary)" }} />
          <textarea rows={2} value={prompt} onChange={(e) => setPrompt(e.target.value)} placeholder="Isolated task prompt..." className="w-full resize-none rounded px-2 py-1.5 outline-none" style={{ backgroundColor: "var(--bg-elevated)", color: "var(--text-primary)" }} />
          <div className="flex items-center justify-between gap-2">
            <select value={mode} onChange={(e) => setMode(e.target.value)} className="rounded px-2 py-1 text-[11px]" style={{ backgroundColor: "var(--bg-elevated)", color: "var(--text-secondary)" }}>
              <option value="inherit">workspace: inherit</option>
              <option value="share">workspace: share (worktree)</option>
              <option value="branch">workspace: branch</option>
            </select>
            <button
              type="button"
              onClick={() => {
                if (!role.trim() || !prompt.trim()) return;
                void spawnSubagent({ role, prompt, model: "inherit", workspace_mode: mode }).then(() => {
                  setRole("");
                  setPrompt("");
                  void refresh();
                });
              }}
              className="rounded px-3 py-1 font-semibold text-white"
              style={{ backgroundColor: "var(--accent)" }}
            >
              Spawn
            </button>
          </div>
        </div>
        {list.map((s) => (
          <div key={s.id} className="space-y-1 rounded-xl p-3" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
            <div className="flex items-center justify-between">
              <span className="font-semibold">{s.role}</span>
              <div className="flex items-center gap-2">
                <span className="font-mono text-[10px]" style={{ color: s.status === "running" ? "var(--status-ok)" : "var(--text-muted)" }}>{s.status}</span>
                <span className="font-mono text-[10px]" style={{ color: "var(--accent)" }}>{s.workspace_mode}</span>
                {s.status === "running" && (
                  <button type="button" onClick={() => void stopSubagent(s.id).then(refresh)} title="Stop subagent" style={{ color: "var(--status-warn)" }}><Square className="h-3 w-3" /></button>
                )}
                <button type="button" onClick={() => void deleteSubagent(s.id).then(refresh)} style={{ color: "var(--status-err)" }}><Trash2 className="h-3 w-3" /></button>
              </div>
            </div>
            <div className="text-[11px]" style={{ color: "var(--text-secondary)" }}>{s.prompt}</div>
            <div className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>{s.result_summary}</div>
          </div>
        ))}
      </div>
    </section>
  );
}

export function TasksPanel({ cwd, onClose, onChanged }: { cwd: string; onClose: () => void; onChanged: () => void }) {
  const [tasks, setTasks] = React.useState<BackgroundTask[]>([]);
  const [label, setLabel] = React.useState("");
  const [cmd, setCmd] = React.useState("");

  const refresh = React.useCallback(async () => {
    setTasks(await listTasks());
    onChanged();
  }, [onChanged]);

  React.useEffect(() => {
    void refresh();
    const id = setInterval(() => void refresh(), 2500);
    return () => clearInterval(id);
  }, [refresh]);

  return (
    <section className="flex h-full w-[440px] max-w-[48vw] shrink-0 flex-col border-l" style={{ backgroundColor: "var(--bg-base)", borderColor: "var(--border-subtle)" }}>
      <div className="flex h-11 shrink-0 items-center justify-between border-b px-3" style={{ borderColor: "var(--border-subtle)" }}>
        <span className="text-[13px] font-semibold">Background Tasks</span>
        <button type="button" onClick={onClose} style={{ color: "var(--text-muted)" }}><X className="h-4 w-4" /></button>
      </div>
      <div className="flex-1 space-y-3 overflow-y-auto p-3 text-[12px]">
        <div className="flex gap-1.5">
          <input value={label} onChange={(e) => setLabel(e.target.value)} placeholder="Label" className="w-28 rounded px-2 py-1.5 outline-none" style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-primary)" }} />
          <input value={cmd} onChange={(e) => setCmd(e.target.value)} placeholder="Command (e.g. ls -la)" className="flex-1 rounded px-2 py-1.5 font-mono text-[11px] outline-none" style={{ backgroundColor: "var(--bg-surface)", color: "var(--text-primary)" }} />
          <button
            type="button"
            onClick={() => {
              if (!cmd.trim()) return;
              void spawnTask({ label: label.trim() || "Task", command: cmd.trim(), cwd }).then(() => {
                setLabel("");
                setCmd("");
                void refresh();
              });
            }}
            className="rounded px-2.5 text-white"
            style={{ backgroundColor: "var(--accent)" }}
          >
            <Play className="h-3.5 w-3.5" />
          </button>
        </div>
        {tasks.map((t) => (
          <div key={t.id} className="space-y-1.5 rounded-xl p-3" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
            <div className="flex items-center justify-between">
              <span className="font-semibold">{t.label}</span>
              <div className="flex items-center gap-2 font-mono text-[10.5px]">
                <span style={{ color: t.status === "running" ? "var(--accent)" : "var(--status-ok)" }}>{t.status}</span>
                {t.status === "running" && (
                  <button type="button" onClick={() => void killTask(t.id).then(refresh)} style={{ color: "var(--status-err)" }}><Square className="h-3 w-3" /></button>
                )}
              </div>
            </div>
            <pre className="max-h-32 overflow-auto rounded p-2 font-mono text-[10.5px]" style={{ backgroundColor: "var(--bg-elevated)", color: "var(--text-secondary)" }}>
              {t.log_tail.join("\n")}
            </pre>
          </div>
        ))}
      </div>
    </section>
  );
}

export function AutomationsPanel({ onClose }: { onClose: () => void }) {
  const [list, setList] = React.useState<Automation[]>([]);
  const [name, setName] = React.useState("");
  const [cron, setCron] = React.useState("0 9 * * *");
  const [prompt, setPrompt] = React.useState("");
  const [err, setErr] = React.useState("");

  const refresh = React.useCallback(async () => {
    setList(await listAutomations());
  }, []);

  React.useEffect(() => {
    void refresh();
  }, [refresh]);

  return (
    <section className="flex h-full w-[460px] max-w-[48vw] shrink-0 flex-col border-l" style={{ backgroundColor: "var(--bg-base)", borderColor: "var(--border-subtle)" }}>
      <div className="flex h-11 shrink-0 items-center justify-between border-b px-3" style={{ borderColor: "var(--border-subtle)" }}>
        <div className="flex items-center gap-2 text-[13px] font-semibold"><Clock className="h-4 w-4" style={{ color: "var(--accent)" }} /> Scheduled Tasks</div>
        <button type="button" onClick={onClose} style={{ color: "var(--text-muted)" }}><X className="h-4 w-4" /></button>
      </div>
      <div className="flex-1 space-y-3 overflow-y-auto p-3 text-[12px]">
        <div className="space-y-1.5 rounded-xl p-3" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
          <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>New automations ALWAYS start <strong>disabled</strong> until you review and click Enable.</div>
          <input value={name} onChange={(e) => setName(e.target.value)} placeholder="Display name" className="w-full rounded px-2 py-1.5 outline-none" style={{ backgroundColor: "var(--bg-elevated)", color: "var(--text-primary)" }} />
          <input value={cron} onChange={(e) => setCron(e.target.value)} placeholder="0 9 * * * (or CRON_TZ=UTC ...)" className="w-full rounded px-2 py-1.5 font-mono text-[11px] outline-none" style={{ backgroundColor: "var(--bg-elevated)", color: "var(--text-primary)" }} />
          <textarea rows={2} value={prompt} onChange={(e) => setPrompt(e.target.value)} placeholder="Self-contained task prompt..." className="w-full resize-none rounded px-2 py-1.5 outline-none" style={{ backgroundColor: "var(--bg-elevated)", color: "var(--text-primary)" }} />
          {err && <div className="text-[11px]" style={{ color: "var(--status-err)" }}>{err}</div>}
          <div className="flex justify-end">
            <button
              type="button"
              onClick={() => {
                if (!name.trim() || !prompt.trim()) return;
                void createAutomation({ display_name: name, cron_expr: cron, prompt, reuse_conv: false })
                  .then(() => {
                    setName("");
                    setPrompt("");
                    setErr("");
                    void refresh();
                  })
                  .catch((e) => setErr(String(e)));
              }}
              className="rounded px-3 py-1 font-semibold text-white"
              style={{ backgroundColor: "var(--accent)" }}
            >
              Create (Disabled)
            </button>
          </div>
        </div>

        {list.map((a) => (
          <div key={a.id} className="space-y-2 rounded-xl p-3" style={{ backgroundColor: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}>
            <div className="flex items-center justify-between gap-2">
              <div>
                <div className="font-semibold">{a.display_name}</div>
                <div className="font-mono text-[10.5px]" style={{ color: "var(--text-muted)" }}>{a.cron_expr}</div>
              </div>
              <div className="flex items-center gap-1.5">
                <button type="button" onClick={() => void testRunAutomation(a.id).then(refresh)} className="rounded px-2 py-0.5 text-[11px]" style={{ border: "1px solid var(--border-subtle)", color: "var(--text-secondary)" }}>
                  Test Run
                </button>
                <button
                  type="button"
                  onClick={() => void setAutomationEnabled(a.id, !a.enabled).then(refresh)}
                  className="rounded px-2 py-0.5 text-[11px] font-semibold"
                  style={{
                    backgroundColor: a.enabled ? "var(--accent-soft)" : "var(--bg-elevated)",
                    color: a.enabled ? "var(--status-ok)" : "var(--status-warn)",
                  }}
                >
                  {a.enabled ? "Enabled" : "Enable"}
                </button>
                <button type="button" onClick={() => void deleteAutomation(a.id).then(refresh)} style={{ color: "var(--status-err)" }}>
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
            {a.runs.length > 0 && (
              <div className="text-[10.5px]" style={{ color: "var(--text-muted)" }}>
                Last run: {a.runs[0].status} — {a.runs[0].summary}
              </div>
            )}
          </div>
        ))}
      </div>
    </section>
  );
}
