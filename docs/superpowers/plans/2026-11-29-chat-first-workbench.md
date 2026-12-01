# Chat first workbench Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Make chat the primary task surface and reduce global navigation to the few settings users must manage.

**Architecture:** Preserve existing Agent, SSH, and E2B gateways. Consolidate SSH/E2B setup as contextual views from the Agent composer, remove their top-level navigation/settings shortcuts, and restyle the task prompt as a compact chat composer.

**Tech Stack:** React, TypeScript, existing CSS, Tauri.

**Spec:** `docs/superpowers/specs/2026-11-29-chat-first-workbench-design.md`

## Global Constraints
- Local execution remains the default.
- Remote task start, file transfer, and commands retain explicit approval.
- Secrets remain in memory only.

## Review Focus
- Unconfigured remote target must provide a direct route to setup.
- Repeated mounted remote panels must not create duplicate background listeners.
- Settings navigation must not expose SSH/E2B as primary configuration destinations.
- Existing agent task approval and review flows must remain reachable.
- Build output must type-check after WorkbenchView narrowing.

### Task 1: Consolidate remote destinations

**Files:** Modify `src/components/WorkbenchShell.tsx`, `src/components/SettingsWorkbench.tsx`, `src/App.tsx`.

- [x] Remove SSH and E2B from primary navigation while retaining internal remote view support.
- [x] Reduce Settings cards to model, MCP, and project memory.
- [x] Keep existing remote components addressable via navigation callbacks.

### Task 2: Chat composer and contextual remote setup

**Files:** Modify `src/components/AgentWorkbench.tsx`, `src/components/AgentWorkbench.css`.

- [x] Replace “新建编码任务” presentation with a chat/task composer and environment chips/menu.
- [x] Add an inline contextual setup prompt/action when E2B or SSH is selected but unconfigured.
- [x] Preserve existing task lifecycle, consent, approval, review, and execution logic.
- [x] Run `npm run build` and inspect the rendered Agent surface.
