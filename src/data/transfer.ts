export type TransferFile = { path: string; size: number }
export type TransferPreview = { files: TransferFile[]; skippedCount: number; skippedBytes: number }
export type RemoteFileContent = { path: string; content: string; size: number }
