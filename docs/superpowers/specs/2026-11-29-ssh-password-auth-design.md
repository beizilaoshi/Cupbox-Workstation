# SSH password authentication design

## Intent

Allow a user to connect to a test or development SSH server with a password while preserving the existing SSH panel. The password must not be written to Cupbox settings, logs, task records, command-line arguments, or temporary files.

## Goals and boundaries

- Keep SSH host, user, port, key path, and remote working directory in the existing local settings file.
- Hold an optional password only in the running app's memory; clear it on explicit user action and app shutdown.
- Apply password authentication to connection checks, approved commands, transfers, remote Agent operations, and SSH preview.
- Preserve the existing OpenSSH path when the password field is empty, including key files and ssh-agent support.
- Continue strict host-key checking against the current user's `known_hosts`; reject unknown or changed host keys without auto-accepting them.
- The connection check may run only the existing remote `true` command. Do not upload, download, or inspect project data as part of connection verification.

## Approaches

- Windows OpenSSH askpass helper: keeps the existing command implementation, but Windows OpenSSH versions do not consistently support `SSH_ASKPASS`; secret delivery also needs a new helper process.
- External `sshpass`/PuTTY: adds an unmanaged platform dependency and risks exposing the password in process arguments or helper configuration.
- **Rust SSH client library (`russh`, selected for password mode):** performs authentication inside Cupbox, supports commands and TCP forwarding, and lets Cupbox explicitly reject untrusted host keys. Existing OpenSSH key/agent mode remains unchanged; a dedicated password transport path covers all existing operations and approval gates.

## Security and UI behavior

- Add a password field and a “清除口令” action to SSH settings. Password input is sent to a dedicated runtime-only Tauri command; it is never part of `SshConfig`.
- UI copy states that the password lasts only until app exit and is not persisted. No echo in errors, status text, history, or logs.
- Use an authenticated SSH session per password-mode operation. The first connection must already have a matching host key in `known_hosts`; no trust-on-first-use prompt or mutation.
- Keep existing per-command, upload, download, and preview consent checks. The password itself does not authorize remote operations.
- On shutdown, discard the password and close the tunnel session.

## Verification

- TypeScript/Vite production build and Rust `cargo check`.
- Verify connection to the user-provided server with only the SSH connection-check action, which executes `true`; do not run other remote commands or transfer data.
- If host-key verification fails, stop and ask the user to independently verify/register the fingerprint before trying again.
