# Automatic task breakdown Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Generate dependency-aware subtask plans from a user goal and automatically schedule approved plans across up to four isolated worktrees.

**Architecture:** Add a validated Tauri model command returning generated task records. Add a typed frontend bridge and a preview/approve flow in TaskGraphWorkbench. Reuse the persisted DAG and existing launchReady scheduler.

**Tech Stack:** Rust, Tauri, reqwest, serde_json, React, TypeScript.

**Spec:** `docs/superpowers/specs/2026-11-29-auto-task-breakdown-design.md`

## Global Constraints
- Maximum 20 tasks; titles <=160 characters; descriptions <=4000 characters.
- No project files are read for decomposition.
- Show and require explicit approval of the generated plan before execution.
- Preserve 4-worker cap, task dependency gates, worktrees, and per-operation approvals.

## Review Focus
- Invalid model JSON, oversized response, or invalid dependency graphs must fail without changing the saved DAG.
- A failed decomposition leaves the draft goal available for correction/retry.
- Approval appends tasks and starts only dependency-ready nodes.
- Existing graph nodes and their dependencies remain intact.
- Concurrent generation/approval clicks cannot create duplicate plans or duplicate task starts.

### Task 1: Add validated model decomposition command

**Files:** Modify `src-tauri/src/agent.rs`, `src-tauri/src/lib.rs`; modify `src/data/agent.ts`, `src/services/agentGateway.ts`.

- [ ] Add `agent_decompose_goal(goal)` using the configured in-memory provider and strict bounded response parsing.
- [ ] Return title, description, and zero-based dependency indexes; reject invalid or cyclic results.
- [ ] Expose a typed invoke wrapper.
- [ ] Run `cargo check` and `npm run build`.

### Task 2: Preview, approve, and automatically schedule

**Files:** Modify `src/components/TaskGraphWorkbench.tsx`, `src/components/TaskGraphWorkbench.css`.

- [ ] Add a goal field and “生成拆解方案” action, requiring model data consent.
- [ ] Show generated tasks and dependency relationships before changing the saved graph.
- [ ] On approval, append nodes, persist once, clear the preview, and invoke `launchReady`.
- [ ] Keep drafts after request or persistence errors; prevent duplicate actions.
- [ ] Run `npm run build`; inspect the task DAG screen in the preview.
