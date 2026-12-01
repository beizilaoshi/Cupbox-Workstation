export type WorktreeRecord = { id: string; workspace: string; path: string; branch: string; baseCommit: string }
export type WorktreeReview = { record: WorktreeRecord; status: string; diff: string; diffTruncated: boolean; hasStaged: boolean; hasUnstaged: boolean }
export type WorktreeMergeResult = { merged: boolean; conflicted: boolean; message: string; status: string }
