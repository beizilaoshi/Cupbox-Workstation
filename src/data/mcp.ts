export type McpServiceDefinition = {
  id: string
  name: string
  command: string
  args: string[]
  cwd: string | null
  env: Record<string, string>
  secretKeys: string[]
  agentTools: string[]
}

export type McpServiceSummary = McpServiceDefinition & {
  status: 'connected' | 'disconnected' | 'connecting' | 'error'
  error: string | null
}

export type McpTool = {
  name: string
  description: string | null
  inputSchema: Record<string, unknown>
}

export type McpResource = {
  uri: string
  name: string
  description: string | null
  mimeType: string | null
}

export type McpPromptArgument = {
  name: string
  description: string | null
  required: boolean
}

export type McpPrompt = {
  name: string
  description: string | null
  arguments: McpPromptArgument[]
}

export type McpCapabilities = {
  tools: McpTool[]
  resources: McpResource[]
  prompts: McpPrompt[]
}

export type McpApprovalPreview = {
  id: string
  serviceId: string
  serviceName: string
  kind: 'tool' | 'resource'
  target: string
  preview: unknown
}

export type McpApprovalRecord = {
  id: string
  serviceId: string
  serviceName: string
  kind: 'tool' | 'resource'
  target: string
  decision: 'approved' | 'rejected'
  status: 'pending' | 'succeeded' | 'failed' | 'cancelled'
  createdAt: string
  summary: string | null
}

export type McpEnvironmentVariable = {
  id: string
  key: string
  value: string
  secret: boolean
}

export const emptyCapabilities: McpCapabilities = { tools: [], resources: [], prompts: [] }
