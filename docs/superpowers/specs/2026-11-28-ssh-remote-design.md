# SSH Remote Execution Design

## Goal

Add a second remote execution backend alongside E2B for a user's own Linux server.

## Decisions

- Invoke the installed system OpenSSH client directly without a local shell.
- Authenticate with a local key file or the user's SSH agent. Never collect or persist passwords, and never read or upload private-key contents.
- Persist only host, username, port, remote directory, and optional local key path in the app's local config directory.
- Force `BatchMode=yes` and `StrictHostKeyChecking=yes`; trust comes from the system OpenSSH `known_hosts` configuration.
- Each command is shown in the UI and requires a fresh explicit checkbox approval. Connection check only runs `true`.
- Execute commands in the configured remote directory, cap retained stdout and stderr at 512 KiB each, and stop a command after 180 seconds.
- Do not sync project files or attach SSH execution to the Agent yet.

## Tradeoffs

This uses existing OpenSSH configuration and authentication agents, which avoids implementing SSH cryptography and secret storage. Strict host checking means a new host must first be verified and registered with OpenSSH outside Cupbox. Remote commands still have the full permissions of the configured SSH account, so the UI makes the target and command visible before each run.

## UI

Add a dedicated SSH Remote view with server fields, private-key file picker, connection check, remote directory, command editor, per-run approval, output, and a concise security boundary note.
