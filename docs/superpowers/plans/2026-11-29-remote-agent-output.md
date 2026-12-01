# Remote Agent Output Discovery Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Make files produced by remote Agent commands discoverable from the associated task history.

**Architecture:** Persist the already-existing execution target and remote directory in task summaries. Render the existing bounded remote download panel for each finished remote task, wired to its matching SSH/E2B scanner and downloader.

**Tech Stack:** Rust/Tauri, React/TypeScript, existing transfer services and Agent approval flow.

**Spec:** `docs/superpowers/specs/2026-11-29-remote-agent-output-design.md`

## Constraints

- Scan only on a user click and only the task's recorded remote directory.
- Preserve existing remote path allowlist, 300-file scan cap, 128 KiB per-file and 2 MiB per-transfer caps, 20-file cap, and per-file approval.
- Do not auto-download or write files to the workspace.

## Review Focus

- Legacy task manifests default to local execution and no remote path.
- Remote task summaries remain available after restart.
- Task target selects the corresponding currently configured E2B or SSH connector.
- Imported files stay under the task workspace and require per-file approval.

### Task 1: Persist remote task routing metadata

**Files:** Modify `src-tauri/src/agent.rs`, `src/data/agent.ts`.

- [x] Add `execution_target` and optional `remote_directory` to the serialized task summary.
- [x] Populate them from the recovery manifest; preserve defaults for old records.
- [x] Run `cargo check --bins`.

### Task 2: Add task-aware remote return panel

**Files:** Create `src/components/RemoteAgentTaskOutputs.tsx`; modify `src/components/AgentWorkbench.tsx`.

- [x] Render only non-running remote Agent tasks with a saved task directory.
- [x] Use the existing RemoteDownloadPanel, SSH/E2B preview, download, and import methods with the task workspace/directory.
- [x] Explain that scan is manual and content import remains individually approved.
- [x] Run `npm run build`.

### Task 3: Update status and verify builds

**Files:** Modify `README.md`, `docs/Cupbox-Workstation-任务书.md`, this plan.

- [x] Mark task-directory output discovery implemented and retain accurate limitations for automatic polling/outside-directory discovery.
- [x] Run `cargo fmt --all`, `cargo check --bins`, `cargo build --bin cupbox-workstation --bin cupbox-mcp`, and `npm run build`.
