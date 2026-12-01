import { invoke, isTauri } from '@tauri-apps/api/core'

export type McpProviderStatus = {
  running: boolean
  url: string
  token: string
  stdioCommand: string
}

function requireDesktop(): void {
  if (!isTauri()) throw new Error('外部 AI MCP 接入仅能从 Cupbox 桌面应用使用。')
}

export async function getMcpProviderStatus(): Promise<McpProviderStatus> {
  requireDesktop()
  return invoke<McpProviderStatus>('mcp_provider_status')
}

export async function startMcpProvider(): Promise<McpProviderStatus> {
  requireDesktop()
  return invoke<McpProviderStatus>('mcp_provider_start')
}

export async function stopMcpProvider(): Promise<McpProviderStatus> {
  requireDesktop()
  return invoke<McpProviderStatus>('mcp_provider_stop')
}

export async function rotateMcpProviderToken(): Promise<McpProviderStatus> {
  requireDesktop()
  return invoke<McpProviderStatus>('mcp_provider_rotate_token')
}

export async function setMcpProviderWorkspace(workspace: string | null): Promise<void> {
  requireDesktop()
  await invoke('mcp_provider_set_workspace', { workspace })
}
