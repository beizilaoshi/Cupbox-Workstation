# Cupbox Workstation Shell Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Deliver the first runnable Windows desktop shell for Cupbox Workstation with a workspace empty state and keyboard-driven command palette.

**Architecture:** Tauri hosts a React + TypeScript frontend. The first slice is static UI with a typed placeholder action model; it does not access the filesystem or execute commands. The desktop host remains minimal and the UI is divided into focused shell components.

**Tech Stack:** Tauri 2, React, TypeScript, Vite, CSS.

**Spec:** `docs/Cupbox-Workstation-任务书.md`

## Global Constraints

- 首版目标平台定为 Windows；代码边界保持跨平台友好，但本阶段不承诺 macOS/Linux 构建。
- 在当前 Windows 开发环境通过开发命令启动并显示 Cupbox 工作台；首版不要求安装包。
- 首屏采用无工作区空状态，不放置示例项目；“打开文件夹”入口作为禁用占位控件。
- 命令面板占位动作无副作用，不执行外部操作。
- 默认只借鉴公开范式，不复制参考仓库代码；新增依赖需登记并核验许可证。

## Review Focus

- `Ctrl+K`/`Cmd+K` toggles the palette without firing its contents; implement and inspect keyboard handling.
- Escape closes the palette and restores focus to the search trigger; implement accessible focus behavior.
- Empty workspace is explicit and cannot imply that project access is already connected; keep the folder action disabled.
- Long action labels remain searchable and do not overflow the command palette; constrain the palette and allow row truncation.
- No shell, file, network, or MCP side effect occurs from any placeholder action; actions carry presentation data only.

## Files

- Create standard Tauri 2 + React + TypeScript app files under the repository root.
- `src/App.tsx`: compose the workbench shell.
- `src/components/WorkbenchShell.tsx`: navigation, activity rail, workspace empty state and bottom terminal placeholder.
- `src/components/CommandPalette.tsx`: searchable, keyboard-accessible action overlay.
- `src/data/commands.ts`: typed no-op command definitions.
- `src/styles.css`: application layout and theme.
- `README.md`: Windows prerequisites, startup commands, structure and current limitations.
- `docs/DEPENDENCIES.md`: direct dependency and license inventory.

## Tasks

### Task 1: Scaffold the desktop application

- [x] Create Tauri 2 + React + TypeScript + Vite project at repository root, keeping the existing `docs/` files.
- [x] Set app name and identifier to Cupbox Workstation / `com.cupbox.workstation`.
- [x] Confirm package scripts expose frontend development and Tauri desktop development.
- [x] Record direct dependencies and upstream license links in `docs/DEPENDENCIES.md`.

### Task 2: Build the static workbench shell

- [x] Create `WorkbenchShell` with left navigation, activity rail, central empty state, task/activity side panel and terminal placeholder.
- [x] Show an empty workspace message and disabled “打开文件夹” button; do not render a sample project.
- [x] Compose the shell from `App.tsx` and style desktop and narrow-window layouts in `src/App.css`.

### Task 3: Add the command palette

- [x] Define a `CommandItem` type and a short list of display-only actions in `src/data/commands.ts`.
- [x] Implement `CommandPalette` search, arrow-key selection, Enter selection, Escape close and focus return.
- [x] Wire `Ctrl+K` and `Cmd+K` from the shell; selecting an action only displays a placeholder notice and runs no external operation.

### Task 4: Document local development

- [x] Write Windows prerequisites and exact development commands in `README.md`.
- [x] Explain the source layout, phase-one boundaries and planned next phase (local workspace selection).
- [x] Run `npm run build`; TypeScript and Vite production build passed. No tests were added or run.

## Execution Notes

- Ruling: Added an SVG app mark and generated Tauri icon assets — Windows resource compilation failed without `src-tauri/icons/icon.ico`; the mark follows the starter UI and can be replaced with final branding.
- `npm run tauri:dev` compiled the Rust host and launched the `Cupbox Workstation` window.
- `npm run build` passed after the final frontend/config edits.
- Review follow-up: Escape closes the dialog from any focused child; IME composition keys do not trigger palette actions, and active results scroll into view.
- Vite now uses port 5173 with strict-port behavior to match the Tauri dev URL.
- Removed unused starter `public/favicon.svg` and `public/icons.svg` assets.
- Final `npm run build` passed after review fixes; no tests were added or run.

