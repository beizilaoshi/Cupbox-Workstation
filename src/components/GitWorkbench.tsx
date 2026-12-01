import { useCallback, useEffect, useState } from 'react'
import type { GitChange, GitStatus } from '../data/gitView'
import { commitGitChanges, getGitDiff, getGitStagedDiff, getGitStatus, stageGitPath, unstageGitPath } from '../services/gitViewGateway'
import { Icon } from './Icon'
import './GitWorkbench.css'

type Action = { kind: 'stage' | 'unstage' | 'commit'; path?: string }

export function GitWorkbench({ active, workspace }: { active: boolean; workspace: string | null }) {
  const [status, setStatus] = useState<GitStatus | null>(null)
  const [selected, setSelected] = useState<GitChange | null>(null)
  const [diff, setDiff] = useState('')
  const [diffStaged, setDiffStaged] = useState(false)
  const [message, setMessage] = useState('')
  const [approval, setApproval] = useState<Action | null>(null)
  const [approved, setApproved] = useState(false)
  const [commitMessage, setCommitMessage] = useState('')
  const [commitReview, setCommitReview] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  const refresh = useCallback(async () => {
    if (!workspace) return
    setBusy(true); setError('')
    try { setStatus(await getGitStatus(workspace)); setMessage('状态已刷新。') }
    catch (cause) { setStatus(null); setError(cause instanceof Error ? cause.message : '无法读取 Git 状态') }
    finally { setBusy(false) }
  }, [workspace])

  useEffect(() => { if (active) void refresh() }, [active, refresh])

  const openDiff = async (change: GitChange, staged: boolean) => {
    if (!workspace) return false
    setSelected(change); setDiffStaged(staged); setDiff('读取差异…'); setError('')
    try { setDiff(await getGitDiff(workspace, change.path, staged)); return true }
    catch (cause) { setDiff(''); setError(cause instanceof Error ? cause.message : '无法读取文件差异'); return false }
  }

  const confirmAction = async () => {
    if (!workspace || !approval || !approved) return
    setBusy(true); setError(''); setMessage('')
    try {
      if (approval.kind === 'stage' && approval.path) await stageGitPath(workspace, approval.path)
      else if (approval.kind === 'unstage' && approval.path) await unstageGitPath(workspace, approval.path)
      else if (approval.kind === 'commit') { setMessage(await commitGitChanges(workspace, commitMessage, commitReview)); setCommitMessage(''); setCommitReview('') }
      setApproval(null); setApproved(false); setStatus(await getGitStatus(workspace))
    } catch (cause) { setError(cause instanceof Error ? cause.message : 'Git 操作失败') }
    finally { setBusy(false) }
  }

  const prepareCommit = async () => {
    if (!workspace || !commitMessage.trim() || stagedCount === 0) return
    setBusy(true); setError('')
    try { setCommitReview(await getGitStagedDiff(workspace)); setApproval({ kind: 'commit' }); setApproved(false) }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法读取暂存区差异') }
    finally { setBusy(false) }
  }

  const requestPathAction = async (change: GitChange) => {
    const kind = change.indexStatus !== ' ' && change.indexStatus !== '?' ? 'unstage' : 'stage'
    const staged = kind === 'unstage'
    if (workspace) {
      if (await openDiff(change, staged)) { setApproval({ kind, path: change.path }); setApproved(false) }
    }
  }

  const changes = status?.changes ?? []
  const stagedCount = changes.filter((item) => item.indexStatus !== ' ' && item.indexStatus !== '?').length
  return <section className="git-workbench" aria-label="版本控制" style={{ display: active ? 'flex' : 'none' }}>
    <header className="agent-header"><div><div className="mcp-eyebrow">GIT · REVIEW & COMMIT</div><h1>版本控制</h1><p>逐文件检查差异，选择暂存内容，再单独批准提交。</p></div><span className={'agent-live-pill' + (status?.clean ? '' : ' running')}><i />{status?.clean ? '工作区干净' : status ? `${changes.length} 项变更` : '未读取'}</span></header>
    {!workspace ? <div className="agent-card git-empty">先打开本地 Git 项目。</div> : <div className="git-layout">
      <div className="agent-card git-changes"><div className="agent-card-heading"><div><strong>{status?.branch ?? 'Git 状态'}</strong><small>{workspace}</small></div><button className="agent-secondary-button" disabled={busy} onClick={() => void refresh()}>刷新</button></div>
        {!status && !error && <p>正在读取仓库状态…</p>}{status?.clean && <p>当前工作区没有未提交变更。</p>}
        {changes.map((change) => <article className={'git-change' + (selected?.path === change.path ? ' selected' : '')} key={change.path}><button className="git-change-main" onClick={() => void openDiff(change, change.indexStatus !== ' ' && change.indexStatus !== '?')}><span className="git-change-status">{change.indexStatus}{change.worktreeStatus}</span><code>{change.path}</code><Icon name="chevron" /></button><div className="git-change-actions"><button onClick={() => void openDiff(change, false)}>工作区差异</button>{change.indexStatus !== ' ' && change.indexStatus !== '?' && <button onClick={() => void openDiff(change, true)}>暂存差异</button>}<button onClick={() => void requestPathAction(change)}>{change.indexStatus !== ' ' && change.indexStatus !== '?' ? '撤销暂存' : '暂存文件'}</button></div></article>)}
        <section className="git-commit"><label>提交说明<input value={commitMessage} maxLength={500} onChange={(event) => { setCommitMessage(event.target.value); if (approval?.kind === 'commit') setApproved(false) }} placeholder="例如：修复登录表单校验" /></label><button className="agent-primary-button" disabled={busy || stagedCount === 0 || !commitMessage.trim()} onClick={() => void prepareCommit()}><Icon name="check" />审阅并提交 ({stagedCount})</button></section>
      </div>
      <div className="agent-card git-diff"><div className="agent-card-heading"><div><strong>{selected?.path ?? '差异预览'}</strong><small>{selected ? (diffStaged ? '暂存区' : '工作区') : '选择一个变更文件查看内容'}</small></div></div><pre>{diff || '尚未选择文件。'}</pre></div>
    </div>}
    {approval && <div className="git-approval-card"><strong>{approval.kind === 'stage' ? '确认暂存文件' : approval.kind === 'unstage' ? '确认撤销暂存' : '确认创建 Git 提交'}</strong><p>{approval.path ? `文件：${approval.path}` : `提交说明：${commitMessage}。以下展示暂存区完整差异；Git hooks 将按仓库配置运行。`}</p>{approval.kind === 'commit' && <pre>{commitReview || '暂存区为空。'}</pre>}<label className="e2b-approval"><input type="checkbox" checked={approved} disabled={busy} onChange={(event) => setApproved(event.target.checked)} /><span>我已检查差异并批准此操作。</span></label><div><button className="agent-quiet-button" disabled={busy} onClick={() => { setApproval(null); setApproved(false) }}>取消</button><button className="agent-primary-button" disabled={busy || !approved} onClick={() => void confirmAction()}>{busy ? '处理中…' : '确认操作'}</button></div></div>}
    {message && <div className="local-context-message" role="status">{message}</div>}{error && <div className="agent-error-toast" role="alert">{error}<button onClick={() => setError('')}>×</button></div>}
  </section>
}
