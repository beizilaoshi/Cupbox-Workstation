export type IndexSummary = { files: number; bytes: number; indexedAt: string; symbolCount: number; updatedFiles: number }
export type SearchHit = { path: string; line: number; snippet: string; score: number }
export type SymbolHit = { name: string; kind: string; path: string; line: number }
export type WorkspaceMemory = { content: string; exists: boolean }
export type IndexExcludes = { paths: string[] }
