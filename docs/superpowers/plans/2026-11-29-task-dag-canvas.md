# 任务 DAG 画布实施计划

> **For agentic workers:** Implement in the current workspace and verify with `npm run build`; do not add or run tests unless requested.

**Goal:** Give users a visual overview of parallel task dependencies and live execution states.

**Architecture:** Derive a deterministic layout from the existing version 1 task graph. Render edges and node cards in a new focused React component; keep existing task editors and execution actions as the source of truth.

**Tech Stack:** React, TypeScript, SVG, CSS.

**Spec:** `docs/superpowers/specs/2026-11-29-task-dag-canvas-design.md`.

## Files

- `src/components/TaskDagCanvas.tsx`: layout, SVG connectors, clickable status nodes.
- `src/components/TaskGraphWorkbench.tsx`: insert the canvas and add scroll targets to task editors.
- `src/components/TaskGraphWorkbench.css`: canvas scrolling, edges, node state styling, responsive sizing.
- `docs/Cupbox-Workstation-任务书.md`: record phase 7 and remaining work.

## Tasks

- [x] Derive deterministic topological columns and canvas dimensions with persistent optional node coordinates.
- [x] Render dependency connectors and actionable status cards.
- [x] Add node dragging, dependency connect mode with cycle rejection, zoom, and layout reset.
- [x] Integrate node click navigation with the existing editor list.
- [x] Build the frontend and update the task book.
