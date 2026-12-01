import { invoke } from '@tauri-apps/api/core'
import type { SshConfig } from '../data/ssh'
import type { TransferPreview } from '../data/transfer'

export function getSshConfig() {
  return invoke<SshConfig>('ssh_get_config')
}

export function configureSsh(config: Omit<SshConfig, 'configured' | 'hasPassword'>) {
  return invoke<SshConfig>('ssh_configure', {
    host: config.host,
    username: config.username,
    port: config.port,
    keyPath: config.keyPath,
    remoteDirectory: config.remoteDirectory,
  })
}

export function setSshPassword(password: string) {
  return invoke<boolean>('ssh_set_password', { password })
}

export function checkSshConnection() {
  return invoke<string>('ssh_check_connection')
}

export function runSshCommand(command: string) {
  return invoke<string>('ssh_run_command', { command })
}

export function startSshPreview(remotePort: number) {
  return invoke<string>('ssh_preview_start', { remotePort })
}

export function stopSshPreview() {
  return invoke<void>('ssh_preview_stop')
}

export function previewSshTransfer(workspace: string) {
  return invoke<TransferPreview>('ssh_preview_transfer', { workspace })
}

export function previewSshDownload(remoteDirectory: string) {
  return invoke<TransferPreview>('ssh_preview_download', { remoteDirectory })
}

export function downloadSshTransfer(remoteDirectory: string, selected: string[]) {
  return invoke<import('../data/transfer').RemoteFileContent[]>('ssh_download_transfer', { remoteDirectory, selected })
}

export function uploadSshTransfer(workspace: string, _destination: string, selected: string[]) {
  return invoke<string>('ssh_upload_transfer', { workspace, selected })
}
