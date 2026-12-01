import { invoke, isTauri } from '@tauri-apps/api/core'
import type { E2bConfig, E2bSandbox } from '../data/e2b'
import type { TransferPreview } from '../data/transfer'

function requireDesktop(): void {
  if (!isTauri()) throw new Error('E2B 沙箱功能仅能从 Cupbox 桌面应用使用。')
}

export async function getE2bConfig(): Promise<E2bConfig> {
  requireDesktop()
  return invoke<E2bConfig>('e2b_get_config')
}

export async function configureE2b(templateId: string, timeoutSeconds: number, apiKey: string): Promise<E2bConfig> {
  requireDesktop()
  return invoke<E2bConfig>('e2b_configure', { templateId, timeoutSeconds, apiKey })
}

export async function clearE2bKey(): Promise<void> {
  requireDesktop()
  await invoke('e2b_clear_key')
}

export async function createE2bSandbox(): Promise<E2bSandbox> {
  requireDesktop()
  return invoke<E2bSandbox>('e2b_create_sandbox')
}

export async function connectE2bSandbox(): Promise<E2bSandbox> {
  requireDesktop()
  return invoke<E2bSandbox>('e2b_connect_sandbox')
}

export async function runE2bCommand(command: string, cwd: string): Promise<string> {
  requireDesktop()
  return invoke<string>('e2b_run_command', { command, cwd })
}

export async function killE2bSandbox(): Promise<void> {
  requireDesktop()
  await invoke('e2b_kill_sandbox')
}

export async function startE2bPreview(port: number): Promise<string> {
  requireDesktop()
  return invoke<string>('e2b_preview_start', { port })
}

export async function stopE2bPreview(): Promise<void> {
  requireDesktop()
  await invoke('e2b_preview_stop')
}

export async function previewE2bTransfer(workspace: string): Promise<TransferPreview> {
  requireDesktop()
  return invoke<TransferPreview>('e2b_preview_transfer', { workspace })
}

export function previewE2bDownload(remoteDirectory: string) {
  requireDesktop()
  return invoke<TransferPreview>('e2b_preview_download', { remoteDirectory })
}

export function downloadE2bTransfer(remoteDirectory: string, selected: string[]) {
  requireDesktop()
  return invoke<import('../data/transfer').RemoteFileContent[]>('e2b_download_transfer', { remoteDirectory, selected })
}

export async function uploadE2bTransfer(workspace: string, remoteDirectory: string, selected: string[]): Promise<string> {
  requireDesktop()
  return invoke<string>('e2b_upload_transfer', { workspace, remoteDirectory, selected })
}
