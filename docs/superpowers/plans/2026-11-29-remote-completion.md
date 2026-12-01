# Remote Completion: Sync, Streaming, WebSocket Implementation Plan

> **For agentic workers:** Execute this plan in order. Do not run tests unless the user asks; verify with `cargo check`, `npm run build`, and a Tauri production build.

**Goal:** Close the three remaining remote execution gaps: return remote file changes for review, stream bounded command output, and proxy WebSocket traffic for E2B previews.

**Architecture:** Keep E2B and SSH adapters behind typed Tauri commands. Selected UTF-8 remote files are held in memory under a 2 MiB aggregate cap and never overwrite the chosen workspace without per-file diff approval; approved writes enter the existing recoverable task review. Command output is emitted as ordered task events with bounded buffers. WebSocket forwarding remains loopback-only and uses the already approved E2B port route.

**Tech Stack:** Rust, Tauri 2, Tokio, reqwest, React, TypeScript, Vite.

**Spec:** `docs/Cupbox-Workstation-任务书.md` and `docs/superpowers/plans/2026-11-28-cupbox-completion.md`.

## Global Constraints

- Keep credentials in memory and SSH host verification strict.
- Require user approval before applying remote files to a local project.
- Bound file count, per-file size, total bytes, output bytes, concurrency, and timeouts.
- Bind preview proxy only to `127.0.0.1`; never expose the proxy on LAN interfaces.
- Do not add or run tests unless the user asks; perform compile/build verification.

## Review Focus

- Remote paths must not escape task roots or permit symlink traversal.
- Remote output must remain ordered and capped even when stdout/stderr are noisy.
- Cancellation must stop local transport processes and report remote process limits honestly.
- WebSocket upgrades must not leak E2B access tokens to the browser or another host.
- HTTP and WebSocket paths must retain the random local route prefix and loopback binding.

## Stages

### Stage 1: Remote file return and review

- [x] Add bounded remote manifest and file download commands for E2B and SSH.
- [x] Hold selected downloads in bounded memory, show before/after diff, and require per-file apply/reject approval.
- [x] Preserve the existing local snapshot and recovery protections when applying approved files.

### Stage 2: Streaming command output

- [x] Emit incremental bounded output events from SSH and E2B execution paths.
- [x] Keep final task results and cancellation state consistent with stream events.
- [x] Update the workbench to render output as it arrives and cap retained UI history.

### Stage 3: WebSocket/HMR preview

- [x] Add a bounded WebSocket relay for E2B preview traffic through the random route.
- [x] Preserve token secrecy, origin/path validation, concurrent connection limits, and deterministic shutdown.
- [x] Update the preview panel and docs to reflect supported behavior and remaining protocol limits.
