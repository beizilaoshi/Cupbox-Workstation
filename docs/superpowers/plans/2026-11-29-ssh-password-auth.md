# SSH Password Authentication Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add runtime-only SSH password authentication without weakening host-key checks or changing remote operation approval.

**Architecture:** Add `russh` sessions behind a focused Rust transport module for password-authenticated operations. Keep SSH configuration free of secrets; store an optional password in gateway runtime state. Preserve the existing OpenSSH path for key and agent authentication, and preserve all approval gates in either mode.

**Tech Stack:** Tauri 2, Rust, Tokio, `russh` 0.63.2, React and TypeScript.

**Spec:** `docs/superpowers/specs/2026-11-29-ssh-password-auth-design.md`

## Global Constraints

- Never persist SSH passwords or place them in process arguments or temporary files.
- Match server keys against the current user's `known_hosts`; reject unknown or changed keys.
- Connection verification runs only `true`; no project file operations during verification.
- Existing per-operation approval gates remain required.
- Do not add or run automated tests unless the user requests them; verify with build/check and the explicitly authorized read-only connection check.

## Review Focus

- Password absence/clear/shutdown: no password-auth attempt or persisted value.
- Unknown or changed host key: connection rejected before authentication.
- Existing key-based configuration: still authenticates and supports commands.
- Non-default port: `known_hosts` lookup uses `[host]:port`.
- Long command output and cancellation: stream output remains bounded and task cancellation closes channels.

---

### Task 1: Add a runtime-only secret path

**Files:**
- Modify: `src/data/ssh.ts`
- Modify: `src/services/sshGateway.ts`
- Modify: `src/components/SshWorkbench.tsx`
- Modify: `src-tauri/src/ssh_remote.rs`
- Modify: `src-tauri/src/lib.rs`

- [x] Add a password input, runtime setter, and clear action. Do not include it in `SshConfig` or the configure payload.
- [x] Add gateway memory state and setter command; clear on shutdown.
- [x] Ensure SSH task commands read the runtime credential without writing it to the config JSON.
- [x] Update user-facing copy to state the password is memory-only.

### Task 2: Add authenticated Rust SSH transport

**Files:**
- Create: `src-tauri/src/ssh_password.rs`
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/ssh_remote.rs`
- Modify: `docs/DEPENDENCIES.md`

- [x] Add the pinned `russh` dependency with one crypto backend and Apache-2.0 license entry.
- [x] Implement session connection, password authentication, strict `known_hosts` verification, remote exec with bounded output, and upload stdin.
- [x] Route every password-mode SSH operation, including Agent streaming, file transfer and port forwarding, through the authenticated transport; retain OpenSSH key/agent mode.
- [x] Keep read/write approval boundaries and cancellation semantics.

### Task 3: Verify and exercise the authorized connection check

**Files:**
- Modify: `README.md`
- Modify: `docs/2026-11-29-functional-audit.md`

- [x] Run `npm run build`, `npm run lint`, and `cargo check --manifest-path src-tauri/Cargo.toml`.
- [x] Use only the SSH connection-check control against the supplied test server; it runs remote `true` and performs no project file operation.
- [x] Stop if the server key is unknown/mismatched; do not bypass verification.
- [x] Record whether the read-only check succeeded and list any environment boundary.
