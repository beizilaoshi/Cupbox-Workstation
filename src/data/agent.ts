export type AgentProvider = {
  endpoint: string
  model: string
  hasKey: boolean
}

export type DecomposedTask = {
  title: string
  description: string
  dependsOn: number[]
}

export type AgentEvent = {
  taskId: string
  sequence: number
  eventType: 'status' | 'model' | 'message' | 'tool' | 'context' | 'approval' | 'command_output' | 'file_changed' | 'final' | 'cancelled' | 'error'
  text: string
  data: Record<string, unknown> | null
}

export type AgentApproval = {
  id: string
  taskId: string
  kind: 'write' | 'command' | 'mcp' | 'transfer' | 'external' | 'web_search'
  title: string
  preview: Record<string, unknown>
}

export type AgentTaskSummary = {
  id: string
  workspace: string
  status: 'running' | 'review' | 'completed' | 'cancelled' | 'interrupted' | 'failed'
  files: string[]
  createdAt: string
  executionTarget: 'local' | 'e2b' | 'ssh' | 'remote-import'
  remoteDirectory: string | null
}

export type AgentFileReview = {
  path: string
  before: string | null
  after: string | null
}
