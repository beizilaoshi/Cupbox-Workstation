import { invoke, isTauri } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type { AgentApproval, AgentEvent, AgentFileReview, AgentProvider, AgentTaskSummary, DecomposedTask } from '../data/agent'
import type { RemoteFileContent } from '../data/transfer'

function requireDesktop(): void {
  if (!isTauri()) throw new Error('Agent 编码功能仅能从 Cupbox 桌面应用使用。')
}

export async function getAgentProvider(): Promise<AgentProvider | null> {
  requireDesktop()
  try { return await invoke<AgentProvider>('agent_get_provider') }
  catch { return null }
}

export async function configureAgentProvider(endpoint: string, model: string, apiKey: string): Promise<AgentProvider> {
  requireDesktop()
  return invoke<AgentProvider>('agent_configure_provider', { endpoint, model, apiKey })
}

export async function clearAgentProviderKey(): Promise<void> {
  requireDesktop()
  await invoke('agent_clear_provider_key')
}

export async function decomposeAgentGoal(goal: string): Promise<DecomposedTask[]> {
  requireDesktop()
  return invoke<DecomposedTask[]>('agent_decompose_goal', { goal })
}

export async function startAgentTask(workspace: string, prompt: string, executionTarget: 'local' | 'e2b' | 'ssh' = 'local', remoteConsent = false): Promise<string> {
  requireDesktop()
  return invoke<string>('agent_start', { workspace, prompt, executionTarget, remoteConsent })
}

export async function importRemoteFiles(workspace: string, files: RemoteFileContent[]): Promise<string> {
  requireDesktop()
  return invoke<string>('agent_import_remote_files', { workspace, files })
}

export async function cancelAgentTask(taskId: string): Promise<void> {
  requireDesktop()
  await invoke('agent_cancel', { taskId })
}

export async function resolveAgentApproval(approvalId: string, approved: boolean): Promise<void> {
  requireDesktop()
  await invoke('agent_resolve_approval', { approvalId, approved })
}

export async function listAgentTasks(): Promise<AgentTaskSummary[]> {
  requireDesktop()
  return invoke<AgentTaskSummary[]>('agent_list_tasks')
}

export async function getAgentEvents(taskId: string): Promise<AgentEvent[]> {
  requireDesktop()
  return invoke<AgentEvent[]>('agent_get_events', { taskId })
}

export async function getAgentReview(taskId: string): Promise<AgentFileReview[]> {
  requireDesktop()
  return invoke<AgentFileReview[]>('agent_get_review', { taskId })
}

export async function restoreAgentFile(taskId: string, path: string): Promise<void> {
  requireDesktop()
  await invoke('agent_restore_file', { taskId, relative: path })
}

export async function acceptAgentTask(taskId: string): Promise<void> {
  requireDesktop()
  await invoke('agent_accept_task', { taskId })
}

export async function listenAgentEvents(onEvent: (event: AgentEvent) => void, onApproval: (approval: AgentApproval) => void): Promise<UnlistenFn> {
  requireDesktop()
  const unlistenEvent = await listen<AgentEvent>('agent://event', (event) => onEvent(event.payload))
  const unlistenApproval = await listen<AgentApproval>('agent://approval', (event) => onApproval(event.payload))
  return () => { unlistenEvent(); unlistenApproval() }
}
