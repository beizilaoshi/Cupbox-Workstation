# Chat first workbench design

## Intent
Simplify Cupbox's daily workflow around one conversational Agent surface. Users should manually manage only model access, MCP guidance, and project memory; they should select SSH or cloud execution when a task needs it.

## Goals
- Remove standalone SSH and E2B destinations from primary navigation and settings shortcuts.
- Present the task prompt as a chat composer with a compact execution-environment selector.
- Keep remote connection setup available on demand and preserve existing approvals, key handling, transfer previews, and local SSH host verification.
- Keep MCP and project memory as explicit user-managed surfaces.

## Non-goals
- Do not remove SSH/E2B services, task history, file review, or remote transfer/preview capabilities.
- Do not let the model silently select a remote target, start a billable sandbox, upload files, or execute commands.

## Approach
Chosen: Chat-first consolidation in the current React/Tauri shell. Keep the existing Agent engine and remote workbench panels mounted but navigate to remote setup contextually. This minimizes backend changes while removing navigation clutter. The environment selector remains visible in the composer; remote setup is opened only when the chosen environment is not configured.

## Constraints
- Continue requiring explicit approval for remote task startup and each tool/command/file operation.
- Keep credentials in memory only; preserve persisted non-secret connection metadata.
- Maintain local execution as the default.

## Builder decisions
- Existing remote panels become contextual drawers/modals accessible from the Agent composer and are no longer top-level routes.
- Settings shows only model, MCP guidance, and project memory cards.
