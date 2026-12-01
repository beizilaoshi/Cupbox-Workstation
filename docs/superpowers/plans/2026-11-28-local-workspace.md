# Local Workspace Implementation Plan

> **For agentic workers:** Implement this plan task by task. Steps use checkbox syntax for tracking.

**Goal:** Deliver phase 1 local workspace selection and restoration with recent paths and local persistence.

**Architecture:** The React UI uses Tauri dialog for explicit folder selection and Tauri store for application configuration. A narrow Rust command checks whether a saved path still points to a directory without enumerating or opening project contents. The UI clearly states that only paths are stored.

**Tech Stack:** Tauri 2, Rust, React, TypeScript, Tauri dialog/store plugins.

**Spec:** docs/superpowers/specs/2026-11-28-local-workspace-design.md

## Global Constraints
- Windows is the first target platform.
- Never enumerate, read, modify, or upload project contents in this phase.
- Persist no more than 10 unique recent directory paths.
- Canceling the native picker must not change workspace state.
- No shell or general filesystem plugin is added.

## Review Focus
- Picker cancellation and plugin errors leave state intact and produce clear feedback.
- Recent path duplicates are moved to the front; list is capped at 10.
- Stale or invalid paths are shown as unavailable and can be removed.
- Current workspace and recent list survive application restarts.
- UI says only the path is saved and project contents are not accessed.

## Files
- Modify package.json/package-lock.json and src-tauri/Cargo.toml/Cargo.lock for dialog/store dependencies.
- Create src-tauri/capabilities/default.json for only the required plugin permissions.
- Modify src-tauri/src/lib.rs with a read-only directory metadata command.
- Create src/data/workspaces.ts for schema and pure path-list operations.
- Create src/services/workspaceStore.ts for plugin-store and picker integration.
- Modify src/App.tsx and src/components/WorkbenchShell.tsx to own and render state/actions.
- Modify src/App.css for recent-project controls, active project, empty state, privacy callout, and errors.
- Update docs/Cupbox-Workstation-任务书.md, README.md, and docs/DEPENDENCIES.md.
- Record progress in docs/superpowers/plans/2026-11-28-local-workspace.md.

### Task 1: Add Tauri plugins and minimum capabilities
- [x] Install @tauri-apps/plugin-dialog and @tauri-apps/plugin-store; add tauri-plugin-dialog and tauri-plugin-store Rust crates.
- [x] Register both plugins in the Tauri builder and add only dialog:allow-open and the required store operation permissions.
- [x] Confirm Tauri configuration recognizes the capability manifest.

### Task 2: Add workspace state and persistence
- [x] Define WorkspaceState with schemaVersion=1, activePath: string|null, recentPaths: string[].
- [x] Implement normalization that de-duplicates by normalized case-insensitive Windows path, moves selected path to front, and caps the list at 10.
- [x] Implement store loading/saving with key workspaceState in workspace-state.json.
- [x] Implement native single-folder selection; cancel returns unchanged state.
- [x] Implement a Rust command that checks only Path::is_dir for a supplied saved path; it must not enumerate directory entries or open files.

### Task 3: Wire workspace controls into the UI
- [x] Enable the sidebar add and welcome open buttons to invoke the picker.
- [x] Render current workspace name/path, recent list, switch and remove actions, close-current action, and empty state.
- [x] Mark saved paths unavailable when the metadata check returns false; allow removal.
- [x] Add visible privacy copy: only the path is saved; project contents are not read or modified.
- [x] Show picker, validation, and persistence failures through the existing toast/status pattern.

### Task 4: Document behavior and verify
- [x] Update taskbook and README to mark phase 1 complete and accurately describe boundaries.
- [x] Register new direct dependencies and license links.
- [x] Document the schemaVersion 1 import/export envelope and implement the native JSON import/export UI in the later local-workspace completion pass.
- [x] Run npm run build and npm run tauri:dev; both passed and the desktop process launched. No tests were added or run.
- [x] Review resulting configuration and UI for permission scope and current-state accuracy.

