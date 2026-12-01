import { invoke, isTauri } from '@tauri-apps/api/core'
import type { WorktreeMergeResult, WorktreeRecord, WorktreeReview } from '../data/worktree'

function requireDesktop() { if (!isTauri()) throw new Error('Git worktree 功能仅在 Cupbox 桌面应用中使用。') }

export async function createWorktree(workspace: string, id: string): Promise<WorktreeRecord> { requireDesktop(); return invoke('worktree_create', { workspace, id }) }
export async function getWorktreeReview(id: string): Promise<WorktreeReview> { requireDesktop(); return invoke('worktree_get_review', { id }) }
export async function stageWorktree(id: string, approved: boolean): Promise<WorktreeReview> { requireDesktop(); return invoke('worktree_stage_all', { id, approved }) }
export async function unstageWorktree(id: string, approved: boolean): Promise<WorktreeReview> { requireDesktop(); return invoke('worktree_unstage_all', { id, approved }) }
export async function commitWorktree(id: string, message: string, approved: boolean): Promise<string> { requireDesktop(); return invoke('worktree_commit', { id, message, approved }) }
export async function mergeWorktree(id: string, approved: boolean): Promise<WorktreeMergeResult> { requireDesktop(); return invoke('worktree_merge', { id, approved }) }
export async function removeWorktree(id: string, approved: boolean): Promise<void> { requireDesktop(); await invoke('worktree_remove', { id, approved }) }
