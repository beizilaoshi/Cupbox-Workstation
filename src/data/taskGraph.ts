export type TaskNodeState = 'todo' | 'ready' | 'blocked' | 'running' | 'failed' | 'review' | 'done'

export type TaskNode = {
  id: string
  title: string
  description: string
  dependsOn: string[]
  state: TaskNodeState
  worktreeId?: string
  worktreePath?: string
  branch?: string
  agentTaskId?: string
  canvasX?: number
  canvasY?: number
}

export type TaskGraph = {
  schemaVersion: 1
  workspace: string
  updatedAt: string
  nodes: TaskNode[]
}

export function createTaskGraph(workspace: string): TaskGraph {
  return { schemaVersion: 1, workspace, updatedAt: '', nodes: [] }
}

export function normalizeTaskGraph(value: unknown, workspace: string): TaskGraph {
  if (!value || typeof value !== 'object') return createTaskGraph(workspace)
  const candidate = value as Partial<TaskGraph>
  if (candidate.schemaVersion !== 1 || candidate.workspace !== workspace || !Array.isArray(candidate.nodes)) return createTaskGraph(workspace)
  const ids = new Set<string>()
  const nodes: TaskNode[] = []
  for (const item of candidate.nodes) {
    if (!item || typeof item !== 'object') continue
    const node = item as Partial<TaskNode>
    if (typeof node.id !== 'string' || !node.id || ids.has(node.id) || typeof node.title !== 'string') continue
    ids.add(node.id)
    const state: TaskNodeState = ['done', 'blocked', 'ready', 'running', 'failed', 'review'].includes(node.state ?? '') ? node.state as TaskNodeState : 'todo'
    nodes.push({ id: node.id, title: node.title.slice(0, 160), description: typeof node.description === 'string' ? node.description.slice(0, 4000) : '', dependsOn: Array.isArray(node.dependsOn) ? node.dependsOn.filter((id): id is string => typeof id === 'string') : [], state, worktreeId: typeof node.worktreeId === 'string' ? node.worktreeId : undefined, worktreePath: typeof node.worktreePath === 'string' ? node.worktreePath : undefined, branch: typeof node.branch === 'string' ? node.branch : undefined, agentTaskId: typeof node.agentTaskId === 'string' ? node.agentTaskId : undefined, canvasX: typeof node.canvasX === 'number' && Number.isFinite(node.canvasX) ? Math.max(0, Math.min(10000, node.canvasX)) : undefined, canvasY: typeof node.canvasY === 'number' && Number.isFinite(node.canvasY) ? Math.max(0, Math.min(10000, node.canvasY)) : undefined })
  }
  const validIds = new Set(nodes.map((node) => node.id))
  for (const node of nodes) node.dependsOn = [...new Set(node.dependsOn)].filter((id) => id !== node.id && validIds.has(id))
  return { schemaVersion: 1, workspace, updatedAt: typeof candidate.updatedAt === 'string' ? candidate.updatedAt : '', nodes }
}

export function hasTaskGraphCycle(nodes: TaskNode[]): boolean {
  const nodeIds = new Set(nodes.map((node) => node.id))
  const visiting = new Set<string>()
  const visited = new Set<string>()
  const visit = (id: string): boolean => {
    if (visiting.has(id)) return true
    if (visited.has(id)) return false
    visiting.add(id)
    const node = nodes.find((item) => item.id === id)
    for (const dependency of node?.dependsOn ?? []) {
      if (nodeIds.has(dependency) && visit(dependency)) return true
    }
    visiting.delete(id)
    visited.add(id)
    return false
  }
  return nodes.some((node) => visit(node.id))
}

export function deriveTaskState(node: TaskNode, nodes: TaskNode[]): TaskNodeState {
  if (node.state === 'done' || node.state === 'blocked' || node.state === 'running' || node.state === 'review' || node.state === 'failed') return node.state
  const byId = new Map(nodes.map((item) => [item.id, item]))
  return node.dependsOn.every((id) => byId.get(id)?.state === 'done') ? 'ready' : 'todo'
}
