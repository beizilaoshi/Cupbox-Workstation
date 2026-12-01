# Cupbox 单 Agent 编码闭环实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** 在 Windows 桌面 Cupbox 中实现可连接 OpenAI 兼容模型、逐次审批文件写入/命令并查看和恢复代码差异的单 Agent 编码闭环。

**Architecture:** React 提供 Agent 工作区、设置、审批和 diff UI；Tauri Rust 层持有 provider key、HTTP 客户端、运行状态、工作区工具和命令执行。事件由 Rust 推送到 WebView，审批命令通过 one-shot 响应 Agent 循环。当前只有一个活动任务。

**Tech Stack:** Tauri 2 / Rust / Tokio / serde_json / reqwest；React 19 / TypeScript；保留现有 MCP 网关。

**Spec:** `docs/superpowers/specs/2026-11-28-single-agent-coding-loop-design.md`

## Global Constraints

- 单任务仅访问用户当前选定工作区；拒绝越界规范化路径和符号链接目标。
- Agent 只注册 `list_files`、`search_files`、`read_file`、`write_file`、`run_command` 五个工具。
- `write_file` 与 `run_command` 每次均须 UI 显式批准后执行。
- API key 只存内存，不能进入磁盘配置、事件、日志或历史。
- 限制模型请求、响应、上下文、工具轮数、命令时限和 stdout/stderr 大小。
- MCP 工具仍不由 Agent 自动调用；远程沙箱、并行 Agent、长期记忆不属于阶段 3。
- 不新增/运行测试；每项交付以 `cargo check` 和 `npm run build` 验证。

## Review Focus

- Windows 磁盘大小写/UNC 和 `..`/符号链接：所有读写都限定规范化工作区。
- 取消发生在模型请求、审批等待或子进程执行中：状态转为 cancelled 且不遗留进程。
- 用户拒绝写入/命令：文件保持原状且命令未启动。
- Provider 错误/超大响应/畸形 tool call：有限失败并清除任务活动状态。
- 应用在文件更新后异常退出：启动后能发现并回滚尚未接受的更改，密钥不恢复。

---

### Task 1: Provider 配置与 Agent 数据协议

**Files:** `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, create `src-tauri/src/agent.rs`, modify `src-tauri/src/lib.rs`, create `src/data/agent.ts`, create `src/services/agentGateway.ts`.

**Interfaces:** Provider settings store endpoint/model only; `agent_set_provider(endpoint, model, api_key)` stores key in memory, `agent_get_provider()` returns non-secret metadata. Agent events carry task ID, sequence, event kind, text, optional JSON data.

- [x] Add reqwest JSON client and Agent DTOs; provider validation enforces http(s), bounded endpoint/model strings, and key size.
- [x] Add in-memory provider state and typed Tauri commands; no secret-bearing serialization/logging.
- [x] Add TypeScript DTOs and invoke wrappers, with non-desktop UI showing a clear unavailable message.
- [x] Verify `cargo check --manifest-path src-tauri/Cargo.toml` and `npm run build`.

### Task 2: Agent lifecycle, workspace tools and approval broker

**Files:** `src-tauri/src/agent.rs`, `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml`.

**Interfaces:** `agent_start(workspace, prompt)` returns task ID; `agent_cancel(task_id)` cancels; `agent_resolve_approval(approval_id, approved)` resolves one pending write/command. Agent events use `agent://event` and approval events use `agent://approval`.

- [x] Implement one active task, cancellation token, bounded OpenAI-compatible `chat/completions` tool-call loop and ordered events.
- [x] Implement bounded list/search/read tools using canonical workspace containment and UTF-8 validation.
- [x] Implement write preview and command preview broker; hold tool loop until one-shot approve/reject response.
- [x] Persist write-before snapshots atomically, apply approved writes, and rollback selected files on rejection from final review; store no API keys.
- [x] Implement explicit executable/args command runner with cwd fixed to workspace, timeout, output caps, cancel/kill, and event streaming.
- [x] Verify Rust command registration with `cargo check`.

### Task 3: Agent workbench UI

**Files:** create `src/components/AgentWorkbench.tsx`, `src/components/AgentWorkbench.css`; modify `src/App.tsx`, `src/components/WorkbenchShell.tsx`, `src/components/Icon.tsx`, `src/App.css`.

**Interfaces:** Agent view receives active workspace path and model status; invokes typed agent gateway methods and subscribes/unsubscribes to Tauri events.

- [x] Add model endpoint/model/key settings and visible data disclosure before first run.
- [x] Add task prompt, start/cancel, event timeline and command output.
- [x] Add write diff and command approval dialogs showing exact target/action, approve/reject, and waiting state.
- [x] Add per-file final diff review with keep/restore controls and recovered-change warning on startup.
- [x] Replace phase 3 placeholder navigation and side-panel state with actual task/approval state.
- [x] Verify `npm run build` and launch the desktop window.

### Task 4: Task book and user documentation

**Files:** `README.md`, `docs/Cupbox-Workstation-任务书.md`, `docs/DEPENDENCIES.md`, this plan.

- [x] Record stage 3 implemented behavior and clearly state command execution is approval-gated, not sandboxed.
- [x] Keep stage 4 DAG/worktree and stage 5 remote sandbox/index/memory as explicit next milestones.
- [x] Record provider dependency and license.
- [x] Run final `cargo check --manifest-path src-tauri/Cargo.toml` and `npm run build`; review changes for key leakage, workspace escape, permission scope, and cancellation cleanup.
