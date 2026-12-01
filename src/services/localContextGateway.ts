import { invoke, isTauri } from '@tauri-apps/api/core'
import type { IndexExcludes, IndexSummary, SearchHit, SymbolHit, WorkspaceMemory } from '../data/localContext'

function requireDesktop(): void {
  if (!isTauri()) throw new Error('本地索引功能仅能从 Cupbox 桌面应用使用。')
}

export async function buildLocalIndex(workspace: string): Promise<IndexSummary> { requireDesktop(); return invoke('local_index_build', { workspace }) }
export async function getLocalIndexSummary(workspace: string): Promise<IndexSummary | null> { requireDesktop(); return invoke('local_index_summary', { workspace }) }
export async function searchLocalIndex(workspace: string, query: string): Promise<SearchHit[]> { requireDesktop(); return invoke('local_index_search', { workspace, query }) }
export async function searchLocalSymbols(workspace: string, query: string): Promise<SymbolHit[]> { requireDesktop(); return invoke('local_symbol_search', { workspace, query }) }
export async function deleteLocalIndex(workspace: string): Promise<void> { requireDesktop(); await invoke('local_index_delete', { workspace }) }
export async function getWorkspaceMemory(workspace: string): Promise<WorkspaceMemory> { requireDesktop(); return invoke('local_memory_get', { workspace }) }
export async function saveWorkspaceMemory(workspace: string, content: string): Promise<void> { requireDesktop(); await invoke('local_memory_save', { workspace, content }) }
export async function deleteWorkspaceMemory(workspace: string): Promise<void> { requireDesktop(); await invoke('local_memory_delete', { workspace }) }
export async function getLocalIndexExcludes(workspace: string): Promise<IndexExcludes> { requireDesktop(); return invoke('local_index_get_excludes', { workspace }) }
export async function saveLocalIndexExcludes(workspace: string, paths: string[]): Promise<IndexExcludes> { requireDesktop(); return invoke('local_index_save_excludes', { workspace, paths }) }
export async function exportWorkspaceMemory(content: string, destination: string): Promise<void> { requireDesktop(); await invoke('local_memory_export', { content, destination }) }
