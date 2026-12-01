# Web Search Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Add approved web search to Cupbox Agent and its MCP Provider.

**Architecture:** A focused Rust module queries a fixed DuckDuckGo HTML endpoint and extracts bounded result fields. Agent and MCP tools request approval before calling the module.

**Tech Stack:** Rust, Tauri, reqwest, serde_json, existing Agent/MCP approval flows.

**Spec:** `docs/superpowers/specs/2026-11-29-web-search-design.md`

## Global Constraints

- Only call the fixed HTTPS DuckDuckGo HTML endpoint; never follow result links.
- Require per-search approval before network requests.
- Cap query length, result count, response size, and result field lengths.

## Review Focus

- Search HTML page changes: return a clear empty result instead of malformed data.
- Result links with DuckDuckGo redirect wrappers: unwrap only the target URL and never fetch it.
- Long query and result output: reject or cap before creating oversized model context.
- Approval rejection: no HTTP request is sent.
- Web result prompt injection: mark returned text untrusted in Agent instructions.

### Task 1: Bounded search client

**Files:** Create `src-tauri/src/web_search.rs`; modify `src-tauri/src/lib.rs`.

- [x] Add typed `WebSearchResult` and `search_web(query, limit)` using a fixed endpoint, bounded body, URL unwrap, HTML text extraction and limits.
- [x] Register the module.
- [x] Run `cargo check --bins`.

### Task 2: Cupbox Agent tool

**Files:** Modify `src-tauri/src/agent.rs`.

- [x] Add `search_web` to the OpenAI-compatible tool schema.
- [x] Add dispatch that validates query, shows an approval preview, then calls the bounded search client only when approved.
- [x] Update Agent system prompt to treat search output as untrusted data.
- [x] Run `cargo check --bins`.

### Task 3: External MCP tool and docs

**Files:** Modify `src-tauri/src/mcp_provider.rs`, `README.md`, `docs/external-ai-mcp.md`.

- [x] Add `cupbox_search_web` with per-request approval and bounded JSON result.
- [x] Document the feature, privacy and endpoint limitations.
- [x] Run `cargo fmt --all`, `cargo check --bins`, `cargo build --bin cupbox-workstation --bin cupbox-mcp`, and `npm run build`.
