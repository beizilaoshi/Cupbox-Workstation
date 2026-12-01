import { isTauri } from '@tauri-apps/api/core'
import { load } from '@tauri-apps/plugin-store'
import { normalizeTaskGraph, type TaskGraph } from '../data/taskGraph'

const STORE_FILE = 'task-graphs.json'
const STORE_KEY = 'graphsByWorkspace'

async function getStore() {
  if (!isTauri()) throw new Error('任务图只在 Cupbox 桌面应用中保存。')
  return load(STORE_FILE, { autoSave: false, defaults: { [STORE_KEY]: {} } })
}

export async function loadTaskGraph(workspace: string): Promise<TaskGraph> {
  const store = await getStore()
  const graphs = (await store.get<Record<string, unknown>>(STORE_KEY)) ?? {}
  return normalizeTaskGraph(graphs[workspace], workspace)
}

export async function saveTaskGraph(graph: TaskGraph): Promise<void> {
  const store = await getStore()
  const graphs = (await store.get<Record<string, unknown>>(STORE_KEY)) ?? {}
  const next = { ...graphs, [graph.workspace]: { ...graph, updatedAt: new Date().toISOString() } }
  await store.set(STORE_KEY, next)
  await store.save()
}

