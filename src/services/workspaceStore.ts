import { invoke, isTauri } from '@tauri-apps/api/core'
import { open, save } from '@tauri-apps/plugin-dialog'
import { load } from '@tauri-apps/plugin-store'
import { emptyWorkspaceState, normalizeWorkspaceState, normalizeWorkspacePathList, type WorkspaceState } from '../data/workspaces'

const STORE_FILE = 'workspace-state.json'
const STORE_KEY = 'workspaceState'

async function getStore() {
  if (!isTauri()) throw new Error('请在 Cupbox 桌面应用中选择本地工作区。')
  return load(STORE_FILE, { autoSave: false, defaults: { [STORE_KEY]: emptyWorkspaceState } })
}

async function saveState(state: WorkspaceState): Promise<void> {
  const store = await getStore()
  await store.set(STORE_KEY, state)
  await store.save()
}

export async function loadWorkspaceState(): Promise<{ state: WorkspaceState; unavailablePaths: string[] }> {
  if (!isTauri()) return { state: emptyWorkspaceState, unavailablePaths: [] }
  const store = await getStore()
  const state = normalizeWorkspaceState(await store.get<unknown>(STORE_KEY))
  const existence = await Promise.all(state.recentPaths.map(async (path) => {
    try {
      return [path, await invoke<boolean>('workspace_path_exists', { path })] as const
    } catch {
      return [path, false] as const
    }
  }))
  const unavailablePaths = existence.filter(([, exists]) => !exists).map(([path]) => path)
  if (state.activePath && unavailablePaths.some((path) => path.toLocaleLowerCase() === state.activePath?.toLocaleLowerCase())) {
    state.activePath = null
    await saveState(state)
  }
  return { state, unavailablePaths }
}

export async function chooseWorkspace(defaultPath?: string | null): Promise<string | null> {
  if (!isTauri()) throw new Error('请在 Cupbox 桌面应用中选择本地工作区。')
  const selected = await open({
    title: '选择或创建本地工作区',
    directory: true,
    multiple: false,
    canCreateDirectories: true,
    defaultPath: defaultPath ?? undefined,
  })
  return typeof selected === 'string' ? selected : null
}

export async function exportWorkspaceConfig(state: WorkspaceState): Promise<boolean> {
  if (!isTauri()) throw new Error('工作区配置导出仅在 Cupbox 桌面应用中使用。')
  const destination = await save({ title: '导出 Cupbox 工作区配置', defaultPath: 'cupbox-workspaces.json', filters: [{ name: 'JSON', extensions: ['json'] }] })
  if (!destination) return false
  await invoke('workspace_export_config', { destination, state })
  return true
}

export async function importWorkspaceConfig(): Promise<{ state: WorkspaceState; unavailablePaths: string[] } | null> {
  if (!isTauri()) throw new Error('工作区配置导入仅在 Cupbox 桌面应用中使用。')
  const source = await open({ title: '导入 Cupbox 工作区配置', directory: false, multiple: false, filters: [{ name: 'JSON', extensions: ['json'] }] })
  if (typeof source !== 'string') return null
  const imported = await invoke<unknown>('workspace_import_config', { source })
  const state = normalizeWorkspaceState(imported)
  await saveState(state)
  return loadWorkspaceState()
}

export async function setActiveWorkspace(state: WorkspaceState, path: string): Promise<WorkspaceState> {
  const exists = await invoke<boolean>('workspace_path_exists', { path })
  if (!exists) throw new Error('此文件夹已不存在，请重新选择或从最近项目中移除。')
  const recentPaths = normalizeWorkspacePathList(state.recentPaths, path)
  const next = { schemaVersion: 1 as const, activePath: recentPaths[0] ?? null, recentPaths }
  await saveState(next)
  return next
}

export async function removeRecentWorkspace(state: WorkspaceState, path: string): Promise<WorkspaceState> {
  const key = path.trim().replaceAll('/', '\\').replace(/\\+$/, '').toLocaleLowerCase()
  const recentPaths = state.recentPaths.filter((item) => item.trim().replaceAll('/', '\\').replace(/\\+$/, '').toLocaleLowerCase() !== key)
  const next = { ...state, activePath: state.activePath && state.activePath.trim().replaceAll('/', '\\').replace(/\\+$/, '').toLocaleLowerCase() !== key ? state.activePath : null, recentPaths }
  await saveState(next)
  return next
}

export async function closeActiveWorkspace(state: WorkspaceState): Promise<WorkspaceState> {
  const next = { ...state, activePath: null }
  await saveState(next)
  return next
}
