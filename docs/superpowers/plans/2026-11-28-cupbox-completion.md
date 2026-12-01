# Cupbox Workstation Completion Plan

> **For agentic workers:** Use this plan task by task; each task ends with a Rust check and frontend production build when code changes. Do not run tests unless the user asks.

**Goal:** Complete the user-facing functions promised by the Cupbox reference task book and remove misleading placeholders.

**Architecture:** Keep the existing Tauri 2 host and React UI. Implement each capability behind typed Rust commands and frontend services. Preserve local-first storage, per-operation approval, strict remote host verification, bounded work, and explicit review before changes reach the main workspace.

**Tech Stack:** Rust, Tauri 2, Tokio, React, TypeScript, Vite, existing MCP and OpenAI-compatible agent interfaces.

**Spec:** `docs/Cupbox-Workstation-任务书.md` and the approved phase specs in `docs/superpowers/specs/`.

## Global Constraints

- Do not transmit project files, index snippets, or memory to a model without the task's explicit endpoint disclosure and consent.
- Keep API credentials in memory; keep SSH private keys on the user's machine and enforce `StrictHostKeyChecking=yes`.
- Require explicit approval for file writes, commands, remote transfers, and merge operations.
- Bound file counts, request sizes, output sizes, execution time, and concurrency.
- Do not auto-push, auto-commit, auto-merge, or silently discard worktrees.
- Do not present worktree isolation as an operating-system sandbox.
- Do not add or run tests unless the user asks; verify code changes with `cargo check` and `npm run build`.

## Ordered Deliverables

### A. Finish existing local capabilities

- [x] Configurable workspace-relative index exclusions; persist them locally and apply them to rebuilds.
- [x] Export project memory through a native save dialog.
- [x] Correct stale UI and task-book claims about Agent index/memory tools and SSH.
- [x] Local workspace settings import/export promised by phase 1.

### B. Complete task DAG execution

- [x] Create and track Cupbox-owned Git worktrees and branches per node.
- [x] Allow up to four concurrent Agent runtimes while preserving per-task cancellation, approvals, events, and recovery manifests.
- [x] Schedule ready nodes, hold dependent nodes, retry failed nodes, and persist execution state across restart.
- [x] Review per-worktree changes, then require approval before integration into the main workspace; stop visibly on conflicts.
- [x] Cancel tasks safely and keep worktrees until explicit cleanup approval. App exit stops processes and startup marks incomplete tasks interrupted; retry reuses the registered worktree.

### C. Complete remote execution

- [x] Add explicit, reviewed one-way project transfer to E2B and SSH, with capped manifests, path revalidation, and secret-file exclusion.
- [x] Add bounded streaming output for Agent remote SSH/E2B command execution. Persisted E2B ID reconnects after restart and expired IDs are cleared; SSH has no long-lived remote job session.
- [x] Add E2B HTTP/WebSocket preview with per-port exposure confirmation, loopback-only proxy, token injection, bounded bodies/messages, and SSH local port forwarding. HMR still requires the app's WebSocket path to include the local random proxy prefix.
- [x] Let Agent tasks use a selected remote execution target only after separate endpoint, file-transfer, and command consent.

### D. Complete project understanding and version review

- [x] Add local symbol search for functions, types, interfaces, and modules plus mtime/size-based reuse during refresh; retain workspace isolation.
- [x] Add an interactive Git view for status, per-file diffs, staging/unstaging, staged diff approval, and commit approval with stale-diff rejection.
- [x] Connect task worktree changes to per-file diff review, status display, explicit commit/merge, and recovery.

### E. Complete MCP and workstation workflows

- [x] Document supported MCP protocol limits precisely: local stdio only; remote Streamable HTTP/SSE and OAuth/Bearer are unsupported.
- [x] Add Agent MCP tool use opt-in per service/tool with per-call approval.
- [x] Replace command-palette, activity, terminal, and settings placeholders with functional workflows.
- [x] Reconcile README, task book, dependency/license list, and plan checkboxes against shipped behavior.

## Review Focus

- Concurrent task approvals must never be delivered to the wrong task.
- Recovery must not overwrite changes made after an Agent task's snapshot.
- A transfer or Git merge must never include files outside the chosen workspace/worktree or transmit credential files.
- Cancellation and application exit must terminate child process trees and preserve recoverable status.
- User state must survive restart where the relevant design promises recovery.

## Progress

- [x] Stage 0–3 and Stage 4A planner exist.
- [x] Stage 5A text index, configurable exclusions, manual memory/export, E2B command path, and SSH command path exist.
- [x] Stage 4B task scheduling and worktree review/merge path implemented.
- [x] Add a local/E2B/SSH execution target for direct Agent tasks. Remote runs require a separate one-way manifest approval; each command and file write remains individually approved.
- [x] Add user-triggered bounded remote file return for E2B/SSH; each file is diffed and separately approved into a recoverable local review task.
- [ ] Remaining work: generic HMR path rewriting, automatic/background discovery and files outside the task-specific remote directory, HTTP MCP/OAuth, and broader cross-platform remote compatibility. Do not claim the entire reference roadmap is complete while these are open.
