import { useState } from 'react'
import type { TransferPreview, RemoteFileContent } from '../data/transfer'
import { importRemoteFiles } from '../services/agentGateway'
import { Icon } from './Icon'

export function RemoteDownloadPanel({ workspace, remoteDirectory, label, preview, download }: {
  workspace: string | null
  remoteDirectory: string
  label: string
  preview: (directory: string) => Promise<TransferPreview>
  download: (directory: string, selected: string[]) => Promise<RemoteFileContent[]>
}) {
  const [files, setFiles] = useState<TransferPreview['files']>([])
  const [selected, setSelected] = useState<string[]>([])
  const [busy, setBusy] = useState(false)
  const [message, setMessage] = useState('')
  const [error, setError] = useState('')
  const scan = async () => {
    setBusy(true); setError(''); setMessage('')
    try {
      const result = await preview(remoteDirectory)
      setFiles(result.files); setSelected(result.files.map((file) => file.path))
      setMessage(`${result.files.length} 个远端 UTF-8 文本候选文件；单文件最多 128 KiB，单次最多 20 个 / 2 MiB。`)
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法扫描远端工作目录') }
    finally { setBusy(false) }
  }
  const receive = async () => {
    if (!workspace || !selected.length) return
    setBusy(true); setError(''); setMessage('正在读取远端文件；随后会逐个打开本地差异审批…')
    try {
      const contents = await download(remoteDirectory, selected)
      const taskId = await importRemoteFiles(workspace, contents)
      setMessage(`回传审批已完成，任务 ${taskId} 已进入本地差异审阅。`)
    } catch (cause) { setError(cause instanceof Error ? cause.message : '远端文件回传失败'); setMessage('') }
    finally { setBusy(false) }
  }
  const toggle = (path: string) => {
    setSelected((current) => current.includes(path) ? current.filter((item) => item !== path) : [...current, path])
    setMessage('')
  }
  const total = files.filter((file) => selected.includes(file.path)).reduce((sum, file) => sum + file.size, 0)
  return <section className="agent-card project-transfer-card">
    <div className="agent-card-heading"><div><strong>远端变更回传</strong><small>先选择候选文本文件；每个文件会显示本地差异并单独审批</small></div><span className="agent-scope-tag">{label}</span></div>
    <div className="project-transfer-actions"><span>{workspace ?? '请先打开本地 Git 工作区'}</span><button className="agent-secondary-button" disabled={!workspace || busy} onClick={() => void scan()}><Icon name="search" />扫描远端</button></div>
    {files.length > 0 && <>
      <div className="project-transfer-list" aria-label="远端候选文件">{files.map((file) => <label key={file.path}><input type="checkbox" checked={selected.includes(file.path)} disabled={busy} onChange={() => toggle(file.path)} /><code>{file.path}</code><small>{formatBytes(file.size)}</small></label>)}</div>
      <div className="project-transfer-actions"><span>{selected.length} 个 · {formatBytes(total)} → {remoteDirectory}</span><button className="agent-quiet-button" disabled={busy || !selected.length} onClick={() => setSelected([])}>清空</button></div>
      <p className="project-transfer-message">回传不会静默覆盖：每个文件会显示本地内容与远端内容，并要求独立批准；获批文件可从任务审阅中恢复。</p>
      <div className="project-transfer-actions"><span>SSH/E2B 文件以 UTF-8 文本读取；密钥与敏感路径会排除。</span><button className="agent-primary-button" disabled={busy || !selected.length || selected.length > 20 || total > 2 * 1024 * 1024} onClick={() => void receive()}><Icon name="cloud" />{busy ? '处理中…' : '回传并逐个审阅'}</button></div>
    </>}
    {message && <p className="project-transfer-message" role="status">{message}</p>}{error && <p className="project-transfer-error" role="alert">{error}</p>}
  </section>
}

function formatBytes(bytes: number) { return bytes < 1024 ? `${bytes} B` : `${(bytes / 1024).toFixed(1)} KiB` }
