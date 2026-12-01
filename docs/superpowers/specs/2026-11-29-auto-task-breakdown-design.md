# Automatic task breakdown and execution

## Intent
Let the user enter one project goal and have Cupbox turn it into a dependency-aware task graph, then run ready subtasks automatically in isolated worktrees.

## Goals
- Ask the configured OpenAI-compatible model to produce a bounded, structured task plan.
- Preview generated tasks and dependencies before they are added or run.
- On explicit approval, append the plan to the current graph, persist it, and start the existing automatic scheduler.
- Preserve the scheduler's four-task parallel cap, dependency gating, worktree isolation, task recovery, and per-operation approvals.

## Non-goals
- Do not autonomously approve file writes, commands, remote file transfers, commits, or merges.
- Do not read project files during decomposition; send only the user-entered goal and model configuration to the configured endpoint.
- Do not replace or weaken the existing DAG editor or scheduler.

## Approach
Use a small Tauri command to call the configured model and validate structured JSON into bounded task records. The Task DAG screen previews that response. After the user's separate approval, the UI maps task indexes to DAG IDs, saves the appended graph, and calls the existing `launchReady` scheduler; dependency-complete tasks auto-launch as slots become available.

## Constraints
- Maximum 20 generated tasks, title 160 characters, description 4000 characters.
- Dependencies use zero-based generated-task indexes and must be in-range, unique, non-self-referential, and acyclic.
- Keep the existing explicit model-data consent and per-operation safety approvals.

## Builder decisions
- Generated tasks are appended to the current graph, preserving existing nodes.
- Generated plans require an explicit “批准拆解并自动执行” action; no task starts during preview.
- Model request uses the app's existing in-memory provider credentials and does not include repository contents.
