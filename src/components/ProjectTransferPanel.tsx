import { useState } from 'react'
import type { TransferFile, TransferPreview } from '../data/transfer'
import { Icon } from './Icon'

type ProjectTransferPanelProps = {
  workspace: string | null
  destination: string
  destinationLabel: string
  preview: (workspace: string) => Promise<TransferPreview>
  upload: (workspace: string, destination: string, selected: string[]) => Promise<string>
}

export function ProjectTransferPanel({ workspace, destination, destinationLabel, preview, upload }: ProjectTransferPanelProps) {
  const [files, setFiles] = useState<TransferFile[]>([])
  const [selected, setSelected] = useState<string[]>([])
  const [approved, setApproved] = useState(false)
  const [busy, setBusy] = useState(false)
  const [message, setMessage] = useState('')
  const [error, setError] = useState('')

  const scan = async () => {
    if (!workspace) return
    setBusy(true); setError(''); setMessage('')
    try {
      const result = await preview(workspace)
      setFiles(result.files); setSelected(result.files.map((file) => file.path)); setApproved(false)
      setMessage(`清单包含 ${result.files.length} 个候选文件。另有 ${result.skippedCount} 个文件（${formatBytes(result.skippedBytes)}）因上限或文件大小未加入清单；凭据文件、敏感目录、依赖/构建目录和符号链接会跳过。`)
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法扫描工作区') }
    finally { setBusy(false) }
  }

  const send = async () => {
    if (!workspace || selected.length === 0 || !approved) return
    setBusy(true); setError(''); setMessage('正在传输…')
    try { setMessage(await upload(workspace, destination, selected)); setApproved(false) }
    catch (cause) { setMessage(''); setError(cause instanceof Error ? cause.message : '文件传输失败') }
    finally { setBusy(false) }
  }

  const toggle = (path: string) => {
    setSelected((current) => current.includes(path) ? current.filter((item) => item !== path) : [...current, path])
    setApproved(false)
  }
  const totalBytes = files.filter((file) => selected.includes(file.path)).reduce((sum, file) => sum + file.size, 0)

  return <section className="agent-card project-transfer-card">
    <div className="agent-card-heading"><div><strong>项目文件传输</strong><small>先查看候选清单，再选择需要发送的文件</small></div><span className="agent-scope-tag">最多 300 个 / 50 MiB</span></div>
    <div className="project-transfer-actions"><span>{workspace ?? '请先打开本地工作区'}</span><button className="agent-secondary-button" disabled={!workspace || busy} onClick={() => void scan()}><Icon name="search" />扫描项目</button></div>
    {files.length > 0 && <>
      <div className="project-transfer-list" aria-label="可传输文件">{files.map((file) => <label key={file.path}><input type="checkbox" checked={selected.includes(file.path)} disabled={busy} onChange={() => toggle(file.path)} /><code>{file.path}</code><small>{formatBytes(file.size)}</small></label>)}</div>
      <div className="project-transfer-actions"><span>{selected.length} 个文件 · {formatBytes(totalBytes)} → {destinationLabel}</span><button className="agent-quiet-button" disabled={busy || selected.length === 0} onClick={() => { setSelected([]); setApproved(false) }}>清空选择</button></div>
      <label className="e2b-approval"><input type="checkbox" checked={approved} disabled={busy || selected.length === 0} onChange={(event) => setApproved(event.target.checked)} /><span>我已审阅上方文件清单与目标位置，批准传输所选文件。</span></label>
      <div className="project-transfer-actions"><span>传输时会重新检查文件路径和大小。</span><button className="agent-primary-button" disabled={busy || !approved || selected.length === 0} onClick={() => void send()}><Icon name="cloud" />{busy ? '处理中…' : '传输已选文件'}</button></div>
    </>}
    {message && <p className="project-transfer-message" role="status">{message}</p>}{error && <p className="project-transfer-error" role="alert">{error}</p>}
  </section>
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`
  return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`
}
