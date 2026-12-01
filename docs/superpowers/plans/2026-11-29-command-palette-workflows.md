# 快捷命令工作流补全

> **For agentic workers:** Use superpowers:executing-plans to implement this plan.

**Goal:** Make the command palette a consistent shortcut entry point for the workstation's shipped workflows.

**Architecture:** Keep command metadata in `src/data/commands.ts`, route selection in `src/App.tsx`, and presentation in `CommandPalette`. Keep ordering and grouping deterministic. Correct remote preview help text to match the existing bounded HTTP/WebSocket implementation.

**Tech Stack:** React, TypeScript, CSS, Tauri 2.

**Spec:** `docs/Cupbox-Workstation-任务书.md`.

## Tasks

- [x] Group and order palette commands consistently; add activity history and workspace config import/export actions.
- [x] Route every new command to the existing workflow and close the palette predictably.
- [x] Reconcile E2B preview help text with the implemented WebSocket proxy behavior.
- [x] Verify with the production frontend build (`npm run build`).
