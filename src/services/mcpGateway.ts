import { invoke, isTauri } from '@tauri-apps/api/core'
import type { McpApprovalPreview, McpApprovalRecord, McpCapabilities, McpServiceDefinition, McpServiceSummary } from '../data/mcp'

function requireDesktop(): void {
  if (!isTauri()) throw new Error('MCP 服务仅能从 Cupbox 桌面应用连接。')
}

export async function listMcpServices(): Promise<McpServiceSummary[]> {
  requireDesktop()
  return invoke<McpServiceSummary[]>('mcp_list_services')
}

export async function saveMcpService(definition: McpServiceDefinition): Promise<void> {
  requireDesktop()
  await invoke('mcp_save_service', { definition })
}

export async function removeMcpService(serviceId: string): Promise<void> {
  requireDesktop()
  await invoke('mcp_remove_service', { serviceId })
}

export async function connectMcpService(serviceId: string, secretEnv: Record<string, string>): Promise<McpCapabilities> {
  requireDesktop()
  return invoke<McpCapabilities>('mcp_connect', { serviceId, secretEnv })
}

export async function disconnectMcpService(serviceId: string): Promise<void> {
  requireDesktop()
  await invoke('mcp_disconnect', { serviceId })
}

export async function getMcpCapabilities(serviceId: string): Promise<McpCapabilities> {
  requireDesktop()
  return invoke<McpCapabilities>('mcp_list_capabilities', { serviceId })
}

export async function prepareMcpToolCall(serviceId: string, name: string, arguments_: unknown): Promise<McpApprovalPreview> {
  requireDesktop()
  return invoke<McpApprovalPreview>('mcp_prepare_tool_call', { serviceId, name, arguments: arguments_ })
}

export async function setMcpAgentToolEnabled(serviceId: string, toolName: string, enabled: boolean): Promise<void> {
  requireDesktop()
  await invoke('mcp_set_agent_tool_enabled', { serviceId, toolName, enabled })
}

export async function prepareMcpResourceRead(serviceId: string, uri: string): Promise<McpApprovalPreview> {
  requireDesktop()
  return invoke<McpApprovalPreview>('mcp_prepare_resource_read', { serviceId, uri })
}

export async function resolveMcpApproval(approvalId: string, approved: boolean): Promise<unknown> {
  requireDesktop()
  return invoke<unknown>('mcp_resolve_approval', { approvalId, approved })
}

export async function listMcpHistory(): Promise<McpApprovalRecord[]> {
  requireDesktop()
  return invoke<McpApprovalRecord[]>('mcp_list_history')
}
