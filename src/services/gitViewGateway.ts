import { invoke, isTauri } from '@tauri-apps/api/core'
import type { GitStatus } from '../data/gitView'

function desktop() { if (!isTauri()) throw new Error('版本控制面板仅能从 Cupbox 桌面应用使用。') }
export function getGitStatus(workspace: string) { desktop(); return invoke<GitStatus>('git_view_status', { workspace }) }
export function getGitDiff(workspace: string, path: string, staged: boolean) { desktop(); return invoke<string>('git_view_diff', { workspace, path, staged }) }
export function getGitStagedDiff(workspace: string) { desktop(); return invoke<string>('git_view_staged_diff', { workspace }) }
export async function stageGitPath(workspace: string, path: string) { desktop(); await invoke('git_view_stage', { workspace, path }) }
export async function unstageGitPath(workspace: string, path: string) { desktop(); await invoke('git_view_unstage', { workspace, path }) }
export function commitGitChanges(workspace: string, message: string, expectedStagedDiff: string) { desktop(); return invoke<string>('git_view_commit', { workspace, message, expectedStagedDiff }) }
