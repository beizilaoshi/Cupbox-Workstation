# Cupbox MCP Provider Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let local external AI clients call explicit Cupbox tools over stdio or authenticated loopback Streamable HTTP.

**Architecture:** The running Tauri app hosts one Streamable HTTP MCP server on loopback and owns a shared tool handler, token, and approval path. A console `cupbox-mcp` companion exposes stdio and proxies MCP tool listing/calls to the running app; the settings view manages service state and copies client configuration.

**Tech Stack:** Rust, Tauri 2, rmcp 3.12, Tokio, axum, React, TypeScript.

**Spec:** `docs/superpowers/specs/2026-11-29-cupbox-mcp-provider-design.md`

## Global Constraints

- HTTP binds only to `127.0.0.1` and requires a random Bearer token.
- The server is off by default and stops with Cupbox.
- Never expose arbitrary Tauri commands or unapproved external MCP tools.
- Every side-effecting tool must go through the existing Cupbox approval UI or its existing explicit consent boundary.
- Never place the HTTP token in process arguments or logs.
- Do not add or run tests in this task; verify with the production build and direct MCP handshake where feasible.

## Review Focus

- Missing or wrong bearer token: reject before MCP parsing; verify direct HTTP call returns 401.
- Port already in use: leave the provider stopped and show a recoverable error.
- Cupbox closes during an external request: cancel the request and stop the listener.
- Invalid/disabled external MCP tool: reject before creating an approval or contacting the MCP server.
- Untrusted Origin / DNS rebinding: reject non-loopback Host/Origin and bind only to loopback.

---

### Task 1: Host shared MCP tool handler and loopback HTTP server

**Files:**
- Create: `src-tauri/src/mcp_provider.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/Cargo.toml`

**Interfaces:**
- `McpProviderState::new(config_path)`, `start(app)`, `stop()`, `status()` manage the provider lifecycle.
- The shared handler exposes safe read tools (`cupbox_status`, `cupbox_list_tasks`, `cupbox_task_events`, `cupbox_task_diff`, `cupbox_list_mcp_tools`) and controlled actions (`cupbox_cancel_task`, `cupbox_call_mcp_tool`).
- `cupbox_call_mcp_tool` reuses the existing MCP agent opt-in check and approval event path.

- [ ] Add server + stdio + streamable HTTP server/client RMCP features and the minimal HTTP dependencies.
- [ ] Implement token generation, persistent config, authenticated loopback listener, Origin/Host validation, and graceful shutdown.
- [ ] Implement the explicit tool catalog and reject unknown tools, malformed arguments, and disabled tools.
- [ ] Register provider state and Tauri start/stop/status/rotate-token commands.
- [ ] Build the Rust application and resolve compiler errors.

### Task 2: Add stdio companion proxy

**Files:**
- Create: `src-tauri/src/bin/cupbox-mcp.rs`
- Create: `src-tauri/src/mcp_stdio.rs`
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- The stdio executable reads `CUPBOX_MCP_URL` and `CUPBOX_MCP_TOKEN` from its environment, connects as an MCP client to the running app, and exposes the discovered Cupbox tools over stdio.
- Stdio JSON-RPC output must contain protocol messages only; diagnostics go to stderr.

- [ ] Implement a console companion executable using RMCP stdio server transport and authenticated Streamable HTTP client transport.
- [ ] Forward tool discovery and tool results without exposing the token in command arguments.
- [ ] Return a clear MCP error when Cupbox is stopped or token authentication fails.
- [ ] Build all binaries and verify the companion starts in the expected Windows console mode.

### Task 3: Add external AI connection settings UI

**Files:**
- Create: `src/services/mcpProviderGateway.ts`
- Create: `src/components/McpProviderSettings.tsx`
- Modify: `src/components/SettingsWorkbench.tsx`
- Modify: `src/data/commands.ts`
- Modify: relevant stylesheet under `src/styles/`

**Interfaces:**
- Settings card reports stopped/running state, loopback URL, token rotation, and platform-ready stdio + HTTP snippets.
- User can start, stop, rotate the token, and copy configuration; no raw JSON editing is needed.
- Stdio configuration invokes the adjacent `cupbox-mcp` executable and supplies endpoint/token as environment variables.

- [ ] Add typed Tauri gateway calls and lifecycle UI.
- [ ] Add copy actions for generic Streamable HTTP and stdio client configurations.
- [ ] Explain local-only reachability and that Cupbox must stay open.
- [ ] Run the frontend production build and Rust application build; fix all errors.

### Task 4: Document connection and acceptance workflow

**Files:**
- Create: `docs/external-ai-mcp.md`
- Modify: `README.md`

- [ ] Document Claude/Cursor-style stdio configuration and generic Streamable HTTP configuration, including token handling and localhost-only reachability.
- [ ] Document the first tool set and existing approval boundaries.
- [ ] Perform a manual MCP initialize/tools/list/call handshake for HTTP and stdio without running destructive tools.
