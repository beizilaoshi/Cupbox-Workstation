import { useCallback, useEffect, useMemo, useState } from 'react'
import { createPortal } from 'react-dom'
import type { AgentApproval, AgentEvent, AgentFileReview, AgentProvider, AgentTaskSummary } from '../data/agent'
import { acceptAgentTask, cancelAgentTask, clearAgentProviderKey, configureAgentProvider, getAgentEvents, getAgentProvider, getAgentReview, listenAgentEvents, listAgentTasks, resolveAgentApproval, restoreAgentFile, startAgentTask } from '../services/agentGateway'
import { Icon } from './Icon'
import { getE2bConfig } from '../services/e2bGateway'
import { getSshConfig } from '../services/sshGateway'
import { RemoteAgentTaskOutputs } from './RemoteAgentTaskOutputs'
import './AgentWorkbench.css'

type Activity = { running: boolean; approvals: number; label: string }

export function AgentWorkbench({ workspace, onActivity, active, onNavigate }: { workspace: string | null; onActivity: (activity: Activity) => void; active: boolean; onNavigate: (view: 'remote' | 'ssh') => void }) {
  const [provider, setProvider] = useState<AgentProvider | null>(null)
  const [endpoint, setEndpoint] = useState('https://api.openai.com/v1')
  const [model, setModel] = useState('gpt-4.1')
  const [apiKey, setApiKey] = useState('')
  const [events, setEvents] = useState<AgentEvent[]>([])
  const [tasks, setTasks] = useState<AgentTaskSummary[]>([])
  const [taskIds, setTaskIds] = useState<string[]>([])
  const [prompt, setPrompt] = useState('')
  const [pending, setPending] = useState<AgentApproval[]>([])
  const [reviews, setReviews] = useState<AgentFileReview[]>([])
  const [reviewTask, setReviewTask] = useState('')
  const [consent, setConsent] = useState(false)
  const [executionTarget, setExecutionTarget] = useState<'local' | 'e2b' | 'ssh'>('local')
  const [remoteConsent, setRemoteConsent] = useState(false)
  const [remoteConfigured, setRemoteConfigured] = useState({ e2b: false, ssh: false })
  const [busy, setBusy] = useState(false)
  const [eventReady, setEventReady] = useState(false)
  const [error, setError] = useState('')

  const refreshTasks = useCallback(async () => {
    const next = await listAgentTasks()
    setTasks(next)
    return next
  }, [])

  const openReview = useCallback(async (id: string) => {
    setError('')
    try {
      setReviews(await getAgentReview(id))
      setReviewTask(id)
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法加载任务差异') }
  }, [])

  useEffect(() => {
    let mounted = true
    let unlisten: (() => void) | undefined
    void Promise.all([getAgentProvider(), refreshTasks()]).then(([nextProvider, nextTasks]) => {
      if (!mounted) return
      if (nextProvider) { setProvider(nextProvider); setEndpoint(nextProvider.endpoint); setModel(nextProvider.model) }
      const recoverable = nextTasks.find((task) => task.status === 'review' || task.status === 'interrupted')
      if (recoverable) void openReview(recoverable.id)
      const resumable = nextTasks.find((task) => ['running', 'review', 'interrupted', 'failed'].includes(task.status))
      if (resumable) {
        void getAgentEvents(resumable.id).then((history) => {
          if (!mounted) return
          setEvents((current) => {
            const byKey = new Map([...history, ...current].map((event) => [`${event.taskId}:${event.sequence}`, event]))
            return [...byKey.values()].sort((a, b) => a.sequence - b.sequence).slice(-200)
          })
        }).catch(() => undefined)
      }
    }).catch((cause: unknown) => mounted && setError(cause instanceof Error ? cause.message : '无法加载 Agent 设置'))
    void listenAgentEvents((event) => {
      if (!mounted) return
      setEvents((current) => {
        const last = current.at(-1)
        if (event.eventType === 'command_output' && event.data?.stream === true && last?.eventType === 'command_output' && last.taskId === event.taskId && last.data?.stream === true) {
          return [...current.slice(0, -1), { ...last, sequence: event.sequence, text: (last.text + event.text).slice(-786432) }]
        }
        return [...current, event].slice(-200)
      })
      if (event.eventType === 'status' && event.text.startsWith('Agent 任务已开始')) setTaskIds((current) => current.includes(event.taskId) ? current : [...current, event.taskId])
      if (event.eventType === 'final' || event.eventType === 'error' || event.eventType === 'cancelled') {
        setTaskIds((current) => current.filter((id) => id !== event.taskId))
        setPending((current) => current.filter((approval) => approval.taskId !== event.taskId))
        void refreshTasks().then((next) => {
          const task = next.find((item) => item.id === event.taskId)
          if (task && task.files.length) void openReview(task.id)
        })
      }
    }, (approval) => { if (mounted) setPending((current) => current.some((item) => item.id === approval.id) ? current : [...current, approval]) }).then((stop) => {
      if (mounted) { unlisten = stop; setEventReady(true) }
      else stop()
    }).catch((cause: unknown) => mounted && setError(cause instanceof Error ? cause.message : '无法监听 Agent 事件'))
    return () => { mounted = false; unlisten?.() }
  }, [openReview, refreshTasks])

  useEffect(() => {
    let mounted = true
    void Promise.all([getE2bConfig(), getSshConfig()]).then(([e2b, ssh]) => {
      if (mounted) setRemoteConfigured({ e2b: e2b.connected, ssh: ssh.configured })
    }).catch(() => undefined)
    return () => { mounted = false }
  }, [active])

  const activeTaskId = taskIds.at(-1) ?? ''
  useEffect(() => { onActivity({ running: taskIds.length > 0, approvals: pending.length, label: taskIds.length ? `${taskIds.length} 个 Agent 任务运行中` : pending.length ? '等待操作审批' : '就绪' }) }, [onActivity, pending.length, taskIds])

  const canStart = useMemo(() => Boolean(workspace && prompt.trim() && endpoint.trim() && model.trim() && consent && (executionTarget === 'local' || (remoteConsent && remoteConfigured[executionTarget])) && eventReady && !busy && taskIds.length < 4), [workspace, prompt, endpoint, model, consent, executionTarget, remoteConsent, remoteConfigured, eventReady, busy, taskIds.length])

  const saveProvider = async () => {
    setBusy(true); setError('')
    try {
      const next = await configureAgentProvider(endpoint.trim(), model.trim(), apiKey)
      setProvider(next); setApiKey(''); setConsent(false)
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法保存模型设置') }
    finally { setBusy(false) }
  }

  const clearKey = async () => {
    try { await clearAgentProviderKey(); setProvider((current) => current ? { ...current, hasKey: false } : current); setApiKey('') }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法清除 API key') }
  }

  const start = async () => {
    if (!canStart || busy) return
    if (!workspace) { setError('请先打开本地工作区。'); return }
    setBusy(true); setError('')
    try {
      const configured = await configureAgentProvider(endpoint.trim(), model.trim(), apiKey)
      setProvider(configured); setApiKey('')
      const id = await startAgentTask(workspace, prompt.trim(), executionTarget, remoteConsent)
      setTaskIds((current) => [...current, id]); setEvents([]); setPrompt(''); setConsent(false); setRemoteConsent(false)
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法启动 Agent 任务') }
    finally { setBusy(false) }
  }

  const resolve = async (approved: boolean) => {
    const currentApproval = pending[0]
    if (!currentApproval) return
    setBusy(true)
    try { await resolveAgentApproval(currentApproval.id, approved); setPending((current) => current.filter((item) => item.id !== currentApproval.id)) }
    catch (cause) { setPending((current) => current.filter((item) => item.id !== currentApproval.id)); setError(cause instanceof Error ? cause.message : '审批无法处理') }
    finally { setBusy(false) }
  }

  const restoreFile = async (path: string) => {
    if (!reviewTask) return
    try {
      await restoreAgentFile(reviewTask, path)
      setReviews(await getAgentReview(reviewTask))
      await refreshTasks()
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法恢复文件') }
  }

  const acceptTask = async () => {
    if (!reviewTask) return
    try {
      await acceptAgentTask(reviewTask)
      setReviewTask(''); setReviews([]); await refreshTasks()
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法接受任务变更') }
  }

  const currentEvent = [...events].reverse()

  return (
    <section className="agent-workbench" aria-label="Agent 编码工作区" style={{ display: active ? 'flex' : 'none' }}>
      <header className="agent-header"><div><div className="mcp-eyebrow">CUPBOX ASSISTANT</div><h1>和 Cupbox 一起完成工作</h1><p>描述目标即可；读取、写入、连接远端和执行操作会在需要时请求确认。</p></div><span className={'agent-live-pill' + (activeTaskId ? ' running' : '')}><i />{taskIds.length ? `${taskIds.length} 个任务运行中` : eventReady ? '就绪' : '初始化中'}</span></header>

      <div className="agent-columns">
        <div className="agent-main-column">
          <details className="agent-card agent-provider-card agent-provider-details" open={!provider}>
            <summary><span><strong>模型连接</strong><small>{provider ? `当前：${provider.model}` : '设置模型服务后即可开始对话'}</small></span><Icon name="settings" /></summary>
            <div className="agent-model-note">OpenAI Chat Completions 兼容接口 · API key 仅在本次运行内存中保存</div>
            <div className="agent-provider-grid"><label>API 地址<input value={endpoint} onChange={(event) => setEndpoint(event.target.value)} placeholder="https://api.openai.com/v1" autoComplete="url" /></label><label>模型名称<input value={model} onChange={(event) => setModel(event.target.value)} placeholder="gpt-4.1" /></label><label className="agent-key-field">API key<input type="password" value={apiKey} onChange={(event) => setApiKey(event.target.value)} placeholder={provider?.hasKey ? '已在当前运行中设置；留空保持' : '本地模型可留空'} autoComplete="new-password" /></label></div>
            <div className="agent-provider-actions"><span>{provider ? `当前模型：${provider.model} · ${provider.endpoint}` : '模型设置保存在本地，不包含 API key。'}</span><div><button className="agent-quiet-button" onClick={() => void clearKey()} disabled={!provider?.hasKey}>清除密钥</button><button className="agent-secondary-button" onClick={() => void saveProvider()} disabled={busy}>{busy ? '保存中…' : '保存模型设置'}</button></div></div>
          </details>

          <section className="agent-card agent-task-card">
            <div className="agent-card-heading"><div><strong>你想完成什么？</strong><small>{workspace || '先从左侧打开一个项目'}</small></div><span className="agent-scope-tag">随时可审批</span></div>
            <textarea className="chat-composer-input" value={prompt} onChange={(event) => setPrompt(event.target.value)} onKeyDown={(event) => { if (event.key === 'Enter' && (event.ctrlKey || event.metaKey) && !event.nativeEvent.isComposing && !event.repeat) { event.preventDefault(); if (canStart) void start() } }} rows={5} placeholder="描述要做的事，Cupbox 会先分析，再按需读取文件或调用工具。" aria-label="给 Cupbox 的任务描述" />
            <div className="chat-composer-footer"><label className="agent-execution-target"><Icon name={executionTarget === 'e2b' ? 'cloud' : executionTarget === 'ssh' ? 'terminal' : 'spark'} /><select aria-label="执行环境" value={executionTarget} onChange={(event) => { setExecutionTarget(event.target.value as 'local' | 'e2b' | 'ssh'); setRemoteConsent(false) }}><option value="local">本机</option><option value="e2b">云沙箱</option><option value="ssh">SSH 服务器</option></select><Icon name="chevron" /></label><span className="chat-environment-hint">{executionTarget === 'local' ? '命令在本机运行' : remoteConfigured[executionTarget] ? '远程连接已就绪' : '需要先连接远程环境'}</span></div>
            {executionTarget !== 'local' && !remoteConfigured[executionTarget] && <div className="agent-remote-setup-hint"><span><strong>{executionTarget === 'e2b' ? '先连接 E2B 云沙箱' : '先设置 SSH 服务器'}</strong><small>{executionTarget === 'e2b' ? '配置仅在需要云端执行时才需要。' : '设置连接地址后，Agent 才能把任务交给远端。'}</small></span><button className="agent-secondary-button" onClick={() => onNavigate(executionTarget === 'e2b' ? 'remote' : 'ssh')}>按需设置 <Icon name="arrow" /></button></div>}
            {executionTarget !== 'local' && remoteConfigured[executionTarget] && <label className="agent-consent agent-remote-consent"><input type="checkbox" checked={remoteConsent} onChange={(event) => setRemoteConsent(event.target.checked)} /><span>允许本任务向远端传输经你确认的项目文件。启动前会先展示文件清单；远端命令仍逐次审批。</span></label>}
            <label className="agent-consent"><input type="checkbox" checked={consent} onChange={(event) => setConsent(event.target.checked)} /><span>我确认将任务描述、Agent 按需读取的文件/索引/记忆，以及我在 MCP 面板显式启用的工具名称与参数结构发送到 <code>{endpoint || '模型地址'}</code>。工具调用前仍逐次审批。</span></label>
            <div className="agent-run-actions"><span>命令和文件操作执行前会单独请求批准。运行中：{taskIds.length}/4 · Ctrl+Enter 发送</span><button className="agent-primary-button" onClick={() => void start()} disabled={!canStart}><Icon name="spark" />发送任务</button></div>
            {taskIds.map((id) => <div className="agent-active-task" key={id}><code>{id}</code><button className="agent-danger-button" onClick={() => void cancelAgentTask(id)}>取消此任务</button></div>)}
          </section>

          {reviewTask && <section className="agent-card agent-review-card"><div className="agent-card-heading"><div><strong>变更审阅</strong><small>{reviews.length} 个文件 · 接受保留当前文件，或逐个恢复原内容</small></div><button className="agent-primary-button" onClick={() => void acceptTask()}>{reviews.length ? '接受全部变更' : '关闭审阅'}</button></div>
            {reviews.length === 0 ? <div className="agent-empty-review">此任务没有待审阅文件变更。</div> : reviews.map((file) => <article className="agent-diff-file" key={file.path}><header><strong>{file.path}</strong><button className="agent-quiet-button" onClick={() => void restoreFile(file.path)}>恢复原文件</button></header><div className="agent-diff-columns"><div><small>修改前</small><pre>{file.before ?? '（新文件）'}</pre></div><div><small>当前内容</small><pre>{file.after ?? '（文件已删除）'}</pre></div></div></article>)}
          </section>}

          <RemoteAgentTaskOutputs tasks={tasks} />

          {tasks.filter((task) => task.status === 'review' || task.status === 'interrupted').length > 0 && <section className="agent-card agent-recovery-card"><strong>恢复或审阅先前任务</strong>{tasks.filter((task) => task.status === 'review' || task.status === 'interrupted').map((task) => <button key={task.id} onClick={() => void openReview(task.id)}><span>{task.status === 'interrupted' ? '应用意外退出' : '待审阅'} · {task.files.length} 个文件</span><code>{task.workspace}</code><Icon name="arrow" /></button>)}</section>}
        </div>

        <aside className="agent-events-panel"><div className="agent-events-heading"><strong>执行记录</strong><span>{events.length} 条 · 本机可恢复</span></div><div className="agent-events-list">{currentEvent.length ? currentEvent.map((event) => <article key={`${event.taskId}-${event.sequence}`} className={'agent-event-row ' + event.eventType}><i /><div><small>{event.eventType === 'model' ? '模型' : event.eventType === 'tool' ? '工具' : event.eventType === 'context' ? '上下文' : event.eventType === 'command_output' ? '命令输出' : event.eventType === 'approval' ? '等待审批' : event.eventType === 'error' ? '错误' : event.eventType === 'final' ? '任务总结' : '状态'}</small><p>{event.text}</p>{event.data && (event.eventType === 'command_output' || event.eventType === 'error') && <pre>{JSON.stringify(event.data, null, 2)}</pre>}</div></article>) : <div className="agent-empty-events"><Icon name="activity" /><span>任务事件、模型回复和命令输出会显示在这里。</span></div>}</div></aside>
      </div>

      {pending[0] && createPortal(<div className="agent-modal-backdrop"><section className="agent-modal" role="dialog" aria-modal="true" aria-labelledby="agent-approval-title"><div className="mcp-eyebrow">HUMAN APPROVAL REQUIRED · {pending.length} 项待处理</div><h2 id="agent-approval-title">{pending[0].title}</h2><p>{pending[0].kind === 'web_search' ? '批准后会把搜索词发送到 DuckDuckGo 公共网页搜索，不会发送项目文件或密钥，也不会自动打开结果链接。' : pending[0].kind === 'external' ? (pending[0].title.includes('搜索网页') ? '批准后会把查询词发送到 DuckDuckGo 公共网页搜索，不会发送项目文件或密钥，也不会自动打开结果链接。' : '批准后会执行下方预览所示的外部 AI 操作；请检查请求内容和目标。') : `任务 ${pending[0].taskId} · ${pending[0].kind === 'write' ? '批准后会立即修改该任务工作树中的文件；任务结束后可恢复。' : pending[0].kind === 'mcp' ? '批准后会将下方参数发送给所选 MCP 服务；该服务以当前账户权限运行。' : pending[0].kind === 'transfer' ? '批准后会将清单中的文件复制到远端隔离目录。请先检查目标和文件清单。' : '批准后会在预览所示的本机或远端环境运行命令。请检查程序、参数和工作目录。'}`}</p>{pending[0].kind === 'write' ? <div className="agent-approval-diff"><div><small>修改前</small><pre>{String(pending[0].preview.before ?? '（新文件）')}</pre></div><div><small>写入后</small><pre>{String(pending[0].preview.after ?? '')}</pre></div></div> : <pre className="agent-command-preview">{JSON.stringify(pending[0].preview, null, 2)}</pre>}<div className="agent-modal-actions"><button className="agent-secondary-button" disabled={busy} onClick={() => void resolve(false)}>拒绝</button><button className="agent-primary-button" disabled={busy} onClick={() => void resolve(true)}>{busy ? '处理中…' : '批准并执行'}</button></div></section></div>, document.body)}
      {error && <div className="agent-error-toast" role="alert">{error}<button onClick={() => setError('')}>×</button></div>}
    </section>
  )
}
