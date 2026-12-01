export type GitChange = { path: string; indexStatus: string; worktreeStatus: string; untracked: boolean }
export type GitStatus = { branch: string; changes: GitChange[]; clean: boolean }
