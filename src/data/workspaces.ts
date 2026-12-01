export const WORKSPACE_SCHEMA_VERSION = 1
export const MAX_RECENT_WORKSPACES = 10

export type WorkspaceState = {
  schemaVersion: typeof WORKSPACE_SCHEMA_VERSION
  activePath: string | null
  recentPaths: string[]
}

export const emptyWorkspaceState: WorkspaceState = {
  schemaVersion: WORKSPACE_SCHEMA_VERSION,
  activePath: null,
  recentPaths: [],
}

function pathKey(path: string): string {
  return path.trim().replaceAll('/', '\\').replace(/\\+$/, '').toLocaleLowerCase()
}

export function normalizeWorkspacePathList(paths: string[], activePath?: string | null): string[] {
  const ordered = activePath ? [activePath, ...paths] : paths
  const seen = new Set<string>()
  const unique: string[] = []
  for (const path of ordered) {
    const trimmed = path.trim()
    const key = pathKey(trimmed)
    if (!trimmed || !key || seen.has(key)) continue
    seen.add(key)
    unique.push(trimmed)
    if (unique.length === MAX_RECENT_WORKSPACES) break
  }
  return unique
}

export function normalizeWorkspaceState(value: unknown): WorkspaceState {
  if (!value || typeof value !== 'object') return emptyWorkspaceState
  const candidate = value as { schemaVersion?: unknown; activePath?: unknown; recentPaths?: unknown }
  if (candidate.schemaVersion !== WORKSPACE_SCHEMA_VERSION || !Array.isArray(candidate.recentPaths)) return emptyWorkspaceState
  const recentPaths = normalizeWorkspacePathList(candidate.recentPaths.filter((path): path is string => typeof path === 'string'), typeof candidate.activePath === 'string' ? candidate.activePath : null)
  const activePath = typeof candidate.activePath === 'string' && recentPaths.some((path) => pathKey(path) === pathKey(candidate.activePath as string))
    ? recentPaths.find((path) => pathKey(path) === pathKey(candidate.activePath as string)) ?? null
    : null
  return { schemaVersion: WORKSPACE_SCHEMA_VERSION, activePath, recentPaths }
}

export function workspaceName(path: string): string {
  return path.replace(/[\\/]+$/, '').split(/[\\/]/).at(-1) || path
}
