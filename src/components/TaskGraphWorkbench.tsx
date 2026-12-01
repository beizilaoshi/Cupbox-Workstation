import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { deriveTaskState, hasTaskGraphCycle, type TaskGraph, type TaskNode, type TaskNodeState } from '../data/taskGraph'
import type { AgentEvent, AgentTaskSummary, DecomposedTask } from '../data/agent'
import { acceptAgentTask, decomposeAgentGoal, getAgentProvider, listAgentTasks, listenAgentEvents, startAgentTask, cancelAgentTask } from '../services/agentGateway'
import { loadTaskGraph, saveTaskGraph } from '../services/taskGraphStore'
import { commitWorktree, createWorktree, getWorktreeReview, mergeWorktree, removeWorktree, stageWorktree, unstageWorktree } from '../services/worktreeGateway'
import type { WorktreeMergeResult, WorktreeReview } from '../data/worktree'
import { Icon } from './Icon'
import { TaskDagCanvas } from './TaskDagCanvas'
import './TaskGraphWorkbench.css'

const stateLabel: Record<TaskNodeState, string> = { todo: '待整理', ready: '可开始', blocked: '受阻', running: '运行中', failed: '失败 / 可重试', review: '待审阅 / 合并', done: '已完成' }

export function TaskGraphWorkbench({ workspace, active, onSummary }: { workspace: string | null; active: boolean; onSummary: (summary: { total: number; running: number; review: number; failed: number; ready: number }) => void }) {
  const [graph, setGraph] = useState<TaskGraph | null>(null)
  const graphRef = useRef<TaskGraph | null>(null)
  const saveQueue = useRef<Promise<void>>(Promise.resolve())
  const workspaceRef = useRef(workspace)
  workspaceRef.current = workspace
  const schedulerAuthorized = useRef(false)
  const [planWorkspace, setPlanWorkspace] = useState<string | null>(null)
  const launchLock = useRef(false)
  const launchRef = useRef<() => void>(() => undefined)
  const [title, setTitle] = useState('')
  const [description, setDescription] = useState('')
  const [goal, setGoal] = useState('')
  const [decomposedPlan, setDecomposedPlan] = useState<DecomposedTask[] | null>(null)
  const [error, setError] = useState('')
  const [message, setMessage] = useState('')
  const [busy, setBusy] = useState(false)
  const [consent, setConsent] = useState(false)
  const [endpoint, setEndpoint] = useState('')
  const [reviewNode, setReviewNode] = useState<TaskNode | null>(null)
  const [review, setReview] = useState<WorktreeReview | null>(null)
  const [stageConsent, setStageConsent] = useState(false)
  const [commitConsent, setCommitConsent] = useState(false)
  const [mergeConsent, setMergeConsent] = useState(false)
  const [commitMessage, setCommitMessage] = useState('Cupbox task changes')
  const [mergeResult, setMergeResult] = useState<WorktreeMergeResult | null>(null)
  const cycle = useMemo(() => graph ? hasTaskGraphCycle(graph.nodes) : false, [graph])
  const runningCount = graph?.nodes.filter((node) => node.state === 'running').length ?? 0
  const readyCount = graph?.nodes.filter((node) => deriveTaskState(node, graph.nodes) === 'ready').length ?? 0
  const reviewedDiffs = review ? splitDiffFiles(review.diff) : []

  useEffect(() => {
    const nodes = graph?.nodes ?? []
    onSummary({
      total: nodes.length,
      running: nodes.filter((node) => node.state === 'running').length,
      review: nodes.filter((node) => node.state === 'review').length,
      failed: nodes.filter((node) => node.state === 'failed').length,
      ready: graph ? nodes.filter((node) => deriveTaskState(node, nodes) === 'ready').length : 0,
    })
  }, [graph, onSummary])

  const replaceGraph = useCallback((next: TaskGraph, persist: boolean) => {
    graphRef.current = next
    setGraph(next)
    if (persist) {
      const operation = saveQueue.current.catch(() => undefined).then(() => saveTaskGraph(next))
      saveQueue.current = operation.catch((cause: unknown) => { setError(cause instanceof Error ? cause.message : '无法保存任务图') })
    }
  }, [])

  const changeNode = useCallback((id: string, patch: Partial<TaskNode>, persist = false) => {
    const current = graphRef.current
    if (!current) return
    const next = { ...current, nodes: current.nodes.map((node) => node.id === id ? { ...node, ...patch } : node), updatedAt: persist ? new Date().toISOString() : current.updatedAt }
    replaceGraph(next, persist)
  }, [replaceGraph])

  const launchReady = useCallback(async () => {
    if (launchLock.current) return
    if (!schedulerAuthorized.current) return
    if (!workspace) { setError('请先打开本地 Git 工作区。'); return }
    if (!consent) { setError('请先确认模型数据发送范围。'); return }
    launchLock.current = true
    setBusy(true); setError(''); setMessage('')
    try {
      const provider = await getAgentProvider()
      if (!provider) throw new Error('请先在“Agent 编码”中保存 OpenAI 兼容模型设置。')
      setEndpoint(provider.endpoint)
      const current = graphRef.current
      if (!current) return
      const activeAgentTasks = (await listAgentTasks()).filter((task) => task.status === 'running').length
      const slots = Math.max(0, 4 - activeAgentTasks)
      const ready = current.nodes.filter((node) => ['todo', 'ready'].includes(node.state) && deriveTaskState(node, current.nodes) === 'ready').slice(0, slots)
      if (!ready.length) { setMessage(slots === 0 ? '4 个并行槽位已占满；任务结束后会自动继续调度。' : '当前没有依赖已完成的可运行任务。'); return }
      for (const node of ready) {
        const taskId = node.id
        changeNode(node.id, { state: 'running', worktreeId: node.worktreeId || node.id, agentTaskId: undefined }, true)
        try {
          const worktree = await createWorktree(workspace, taskId)
          changeNode(node.id, { worktreeId: worktree.id, worktreePath: worktree.path, branch: worktree.branch }, true)
          const taskPrompt = `DAG 子任务：${node.title}\n\n${node.description}\n\n只完成本子任务，不要提交 Git commit；Cupbox 会在任务结束后展示分支差异并要求人工审阅。`
          const agentTaskId = await startAgentTask(worktree.path, taskPrompt)
          changeNode(node.id, { agentTaskId }, true)
        } catch (cause) {
          changeNode(node.id, { state: 'failed' }, true)
          setError(cause instanceof Error ? cause.message : `无法启动任务：${node.title}`)
        }
      }
      setMessage(`已调度 ${ready.length} 个任务。文件写入和命令会逐项等待审批。`)
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法启动 DAG 任务') }
    finally { setBusy(false); launchLock.current = false }
  }, [changeNode, consent, workspace])

  useEffect(() => { launchRef.current = () => { void launchReady() } }, [launchReady])

  useEffect(() => {
    let mounted = true
    let unlisten: (() => void) | undefined
    graphRef.current = null
    schedulerAuthorized.current = false
    setDecomposedPlan(null)
    setPlanWorkspace(null)
    setConsent(false)
    setBusy(false)
    setGraph(null)
    if (!workspace) { setGraph(null); return () => { mounted = false } }
    void getAgentProvider().then((provider) => { if (mounted && provider) setEndpoint(provider.endpoint) })
    void Promise.all([loadTaskGraph(workspace), listAgentTasks()]).then(([loaded, tasks]) => {
      if (!mounted) return
      const taskById = new Map<string, AgentTaskSummary>(tasks.map((task) => [task.id, task]))
      const reconciled = { ...loaded, nodes: loaded.nodes.map((node) => {
        if (node.state !== 'running' || !node.agentTaskId) return node
        const task = taskById.get(node.agentTaskId)
        if (task?.status === 'review') return { ...node, state: 'review' as const }
        if (task?.status === 'completed') return { ...node, state: 'done' as const }
        if (task?.status === 'running') return node
        if (task) return { ...node, state: 'failed' as const }
        return { ...node, state: 'failed' as const }
      }) }
      replaceGraph(reconciled, reconciled.nodes.some((node, index) => node.state !== loaded.nodes[index]?.state))
    }).catch((cause: unknown) => mounted && setError(cause instanceof Error ? cause.message : '无法读取任务图'))
    void listenAgentEvents((event: AgentEvent) => {
      if (!mounted || !['final', 'error', 'cancelled'].includes(event.eventType)) return
      const node = graphRef.current?.nodes.find((item) => item.agentTaskId === event.taskId)
      if (!node) { if (schedulerAuthorized.current) window.setTimeout(() => launchRef.current(), 60); return }
      const status = typeof event.data?.status === 'string' ? event.data.status : ''
      const nextState: TaskNodeState = status === 'completed' ? 'done' : status === 'review' ? 'review' : 'failed'
      changeNode(node.id, { state: nextState }, true)
      setMessage(nextState === 'review' ? `任务“${node.title}”已完成，等待差异审阅。` : nextState === 'done' ? `任务“${node.title}”已完成。` : `任务“${node.title}”中断或失败；可检查后重试。`)
      if (schedulerAuthorized.current) window.setTimeout(() => launchRef.current(), 60)
    }, () => undefined).then((stop) => { if (mounted) unlisten = stop; else stop() })
    return () => { mounted = false; unlisten?.() }
  }, [changeNode, replaceGraph, workspace])

  const update = (fn: (nodes: TaskNode[]) => TaskNode[], persist = false) => {
    const current = graphRef.current
    if (!current) return
    const next = { ...current, nodes: fn(current.nodes), updatedAt: persist ? new Date().toISOString() : current.updatedAt }
    replaceGraph(next, persist)
  }
  const addNode = () => {
    if (!graph || !title.trim()) return
    update((nodes) => [...nodes, { id: crypto.randomUUID(), title: title.trim(), description: description.trim(), dependsOn: [], state: 'todo' }])
    setTitle(''); setDescription('')
  }
  const generatePlan = async () => {
    if (!workspace || !goal.trim() || busy) return
    if (!consent) { setError('请先确认将目标发送到当前模型服务。'); return }
    setBusy(true); setError(''); setMessage('正在请模型拆解目标…')
    const targetWorkspace = workspace
    try {
      const plan = await decomposeAgentGoal(goal.trim())
      if (workspaceRef.current !== targetWorkspace) return
      setDecomposedPlan(plan)
      setPlanWorkspace(targetWorkspace)
      setMessage(`已生成 ${plan.length} 个子任务。检查拆解和依赖后，再批准自动执行。`)
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法生成任务拆解') }
    finally { if (workspaceRef.current === targetWorkspace) setBusy(false) }
  }
  const approvePlanAndRun = async () => {
    const current = graphRef.current
    if (!current || !decomposedPlan || planWorkspace !== workspace || busy || !consent) return
    const ids = decomposedPlan.map(() => crypto.randomUUID())
    const nodes: TaskNode[] = decomposedPlan.map((task, index) => ({
      id: ids[index],
      title: task.title,
      description: task.description,
      dependsOn: task.dependsOn.map((dependency) => ids[dependency]),
      state: 'todo',
    }))
    const targetWorkspace = workspace
    setBusy(true); setError('')
    try {
      const operation = saveQueue.current.catch(() => undefined).then(async () => {
        if (workspaceRef.current !== targetWorkspace) throw new Error('工作区已切换，请重新批准此计划。')
        const latest = graphRef.current
        if (!latest) throw new Error('任务图尚未加载。')
        const next: TaskGraph = { ...latest, nodes: [...latest.nodes, ...nodes], updatedAt: new Date().toISOString() }
        await saveTaskGraph(next)
        if (workspaceRef.current !== targetWorkspace) throw new Error('保存期间工作区已切换。')
        graphRef.current = next
        setGraph(next)
      })
      saveQueue.current = operation.catch(() => undefined)
      await operation
      schedulerAuthorized.current = true
      setDecomposedPlan(null); setGoal('')
      setMessage(`已加入 ${nodes.length} 个子任务，开始自动调度（最多 4 个并行）。`)
      window.setTimeout(() => launchRef.current(), 60)
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法保存任务计划') }
    finally { setBusy(false) }
  }
  const persist = async () => {
    if (!graphRef.current || cycle) return
    const targetWorkspace = workspace
    setBusy(true); setError('')
    try {
      const operation = saveQueue.current.catch(() => undefined).then(async () => {
        if (workspaceRef.current !== targetWorkspace) throw new Error('工作区已切换，未保存旧工作区任务图。')
        const next = { ...graphRef.current!, updatedAt: new Date().toISOString() }
        await saveTaskGraph(next)
        if (workspaceRef.current !== targetWorkspace) throw new Error('保存期间工作区已切换。')
        replaceGraph(next, false)
        setMessage('任务图已保存。')
      })
      saveQueue.current = operation.catch(() => undefined)
      await operation
    }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法保存任务图') }
    finally { setBusy(false) }
  }
  const openNodeReview = async (node: TaskNode) => {
    if (!node.worktreeId) return
    setBusy(true); setError(''); setMergeResult(null); setStageConsent(false); setCommitConsent(false); setMergeConsent(false)
    try { setReview(await getWorktreeReview(node.worktreeId)); setReviewNode(node) }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法加载 worktree 差异') }
    finally { setBusy(false) }
  }
  const stage = async () => {
    if (!reviewNode?.worktreeId || !stageConsent) return
    setBusy(true); setError('')
    try { setReview(await stageWorktree(reviewNode.worktreeId, true)); setStageConsent(false); setMessage('变更已暂存；请检查下方完整差异，再单独批准提交。') }
    catch (cause) { setError(cause instanceof Error ? cause.message : '暂存失败') }
    finally { setBusy(false) }
  }
  const unstage = async () => {
    if (!reviewNode?.worktreeId || !window.confirm('取消全部暂存？文件内容会保留，Git 索引将恢复。')) return
    setBusy(true); setError('')
    try { setReview(await unstageWorktree(reviewNode.worktreeId, true)); setCommitConsent(false); setMessage('已取消暂存，工作树文件未删除。') }
    catch (cause) { setError(cause instanceof Error ? cause.message : '取消暂存失败') }
    finally { setBusy(false) }
  }
  const commit = async () => {
    if (!reviewNode?.worktreeId || !commitConsent) return
    setBusy(true); setError('')
    try { setMessage(await commitWorktree(reviewNode.worktreeId, commitMessage, true)); setReview(await getWorktreeReview(reviewNode.worktreeId)); setCommitConsent(false) }
    catch (cause) { setError(cause instanceof Error ? cause.message : '提交失败') }
    finally { setBusy(false) }
  }
  const merge = async () => {
    if (!reviewNode?.worktreeId || !mergeConsent || !review || review.status.trim() || !review.diff) return
    setBusy(true); setError(''); setMergeResult(null)
    try {
      const result = await mergeWorktree(reviewNode.worktreeId, true)
      setMergeResult(result)
      if (result.merged) {
        changeNode(reviewNode.id, { state: 'done' }, true)
        if (reviewNode.agentTaskId) await acceptAgentTask(reviewNode.agentTaskId).catch(() => undefined)
        setMessage('变更已合并到主工作区。可在确认工作树干净后移除其工作目录。')
        setMergeConsent(false)
        window.setTimeout(() => launchRef.current(), 60)
      } else {
        setError('合并发生冲突。冲突已保留在主工作区，请在外部解决；Cupbox 不会自动覆盖或中止合并。')
      }
    } catch (cause) { setError(cause instanceof Error ? cause.message : '合并失败') }
    finally { setBusy(false) }
  }
  const cleanup = async () => {
    if (!reviewNode?.worktreeId || !window.confirm('移除这个由 Cupbox 创建且必须干净的 worktree？分支会保留。')) return
    setBusy(true); setError('')
    try { await removeWorktree(reviewNode.worktreeId, true); changeNode(reviewNode.id, { worktreePath: undefined }, true); setReview(null); setReviewNode(null); setMessage('干净的 worktree 已移除，Git 分支仍保留。') }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法移除 worktree') }
    finally { setBusy(false) }
  }
  const retry = (node: TaskNode) => { changeNode(node.id, { state: 'todo' }, true); window.setTimeout(() => launchRef.current(), 0) }
  const authorizeAndLaunch = () => { schedulerAuthorized.current = true; void launchReady() }
  const focusTask = (id: string) => document.getElementById(`task-editor-${id}`)?.scrollIntoView({ behavior: 'smooth', block: 'center' })
  const connectTasks = (prerequisiteId: string, dependentId: string) => {
    const current = graphRef.current
    const dependent = current?.nodes.find((node) => node.id === dependentId)
    if (!current || !current.nodes.some((node) => node.id === prerequisiteId) || !dependent) return false
    if (dependent.state === 'running' || dependent.state === 'review' || dependent.state === 'done') {
      setError('运行中、待审阅或已完成的任务不能更改依赖。')
      return false
    }
    if (dependent.dependsOn.includes(prerequisiteId)) { setMessage('这项依赖已经存在。'); return true }
    const nodes = current.nodes.map((node) => node.id === dependentId ? { ...node, dependsOn: [...node.dependsOn, prerequisiteId] } : node)
    if (hasTaskGraphCycle(nodes)) { setError('不能添加这条依赖：它会形成循环。'); return false }
    replaceGraph({ ...current, nodes, updatedAt: new Date().toISOString() }, true)
    setError(''); setMessage(`已添加依赖：${current.nodes.find((node) => node.id === prerequisiteId)?.title} → ${dependent.title}。`)
    return true
  }

  return <section className="task-graph-workbench" aria-label="任务 DAG" style={{ display: active ? 'flex' : 'none' }}>
    <header className="task-graph-header"><div><div className="mcp-eyebrow">TASK DAG · ISOLATED WORKTREES</div><h1>任务拆解与执行</h1><p>最多 4 个子 Agent 在独立 Git worktree 中运行。文件写入和命令逐次审批；任务变更经 diff 审阅、分支提交后，仍须单独批准合并。</p></div><div className="task-graph-header-actions"><button className="agent-secondary-button" onClick={() => void persist()} disabled={!graph || cycle || busy}>保存任务图</button><button className="agent-primary-button" onClick={authorizeAndLaunch} disabled={!graph || cycle || busy || runningCount >= 4 || readyCount === 0 || !consent}><Icon name="spark" />{busy ? '处理中…' : `运行可开始任务 (${Math.min(readyCount, 4 - runningCount)})`}</button></div></header>
    {!workspace ? <div className="task-graph-empty">先打开本地 Git 工作区，任务会在应用数据目录的独立 worktree 中运行。</div> : graph && <>
      <label className="task-graph-consent"><input type="checkbox" checked={consent} onChange={(event) => setConsent(event.target.checked)} /><span>我确认将目标描述、生成的子任务说明，以及 Agent 在隔离 worktree 中按需读取的文件、索引片段和项目记忆发送到当前模型服务 <code>{endpoint || '（从 Agent 设置读取）'}</code>。自动拆解阶段不会读取仓库文件。</span></label>
      <section className="task-graph-auto-plan"><div className="task-graph-auto-heading"><span><strong>自动拆分并执行</strong><small>描述一个目标，AI 生成带依赖的子任务；批准后最多 4 个 Agent 自动并行调度。</small></span>{!decomposedPlan && <button className="agent-primary-button" disabled={!goal.trim() || busy || !consent} onClick={() => void generatePlan()}><Icon name="spark" />{busy ? '正在拆解…' : '生成拆解方案'}</button>}</div><textarea value={goal} onChange={(event) => setGoal(event.target.value)} rows={2} maxLength={8000} disabled={Boolean(decomposedPlan) || busy} placeholder="例如：给项目增加邮箱登录、找回密码和基础测试" aria-label="要自动拆分的开发目标" />{decomposedPlan && <div className="task-graph-plan-preview"><div className="task-graph-plan-list">{decomposedPlan.map((task, index) => <article key={index}><span>{String(index + 1).padStart(2, '0')}</span><div><strong>{task.title}</strong><p>{task.description}</p>{task.dependsOn.length > 0 && <small>依赖任务：{task.dependsOn.map((dependency) => `${dependency + 1}. ${decomposedPlan[dependency]?.title ?? '未知'}`).join('、')}</small>}</div></article>)}</div><div className="task-graph-plan-actions"><button className="agent-quiet-button" disabled={busy} onClick={() => setDecomposedPlan(null)}>返回修改目标</button><button className="agent-primary-button" disabled={busy} onClick={() => void approvePlanAndRun()}><Icon name="spark" />批准拆解并自动执行</button></div></div>}</section>
      <section className="task-graph-add"><div><strong>添加子任务</strong><small>任务说明应包含可独立执行的范围和验收条件</small></div><label>任务标题<input value={title} maxLength={160} onChange={(event) => setTitle(event.target.value)} placeholder="例如：补充登录表单校验" /></label><label>说明<textarea value={description} maxLength={4000} rows={2} onChange={(event) => setDescription(event.target.value)} placeholder="可选：定义范围、验收条件或相关文件" /></label><button className="agent-secondary-button" onClick={addNode} disabled={!title.trim()}><Icon name="plus" />添加节点</button></section>
      <div className="task-graph-summary"><span>{graph.nodes.length} 个节点</span><span>{readyCount} 个可开始</span><span>{runningCount}/4 个 Agent 运行中</span><span>worktree 不是进程沙箱</span></div>
      {graph.nodes.length > 0 && <TaskDagCanvas nodes={graph.nodes} onSelect={focusTask} onMove={(id, point) => changeNode(id, { canvasX: point.x, canvasY: point.y }, true)} onConnect={connectTasks} onResetLayout={() => update((nodes) => nodes.map((node) => ({ ...node, canvasX: undefined, canvasY: undefined })), true)} />}
      {cycle && <div className="task-graph-error">依赖关系包含循环，请移除循环边后保存。</div>}
      {graph.nodes.length === 0 ? <div className="task-graph-empty">尚无子任务。添加节点后设置依赖关系。</div> : <div className="task-graph-list">{graph.nodes.map((node, index) => <article id={`task-editor-${node.id}`} className={'task-graph-node task-graph-node-' + node.state} key={node.id}><div className="task-graph-node-top"><span className="task-graph-index">{String(index + 1).padStart(2, '0')}</span><label className="task-graph-title">任务标题<input value={node.title} maxLength={160} onChange={(event) => update((nodes) => nodes.map((item) => item.id === node.id ? { ...item, title: event.target.value } : item))} /></label><label className="task-graph-state">状态<select value={node.state} disabled={node.state === 'running' || node.state === 'review'} onChange={(event) => update((nodes) => nodes.map((item) => item.id === node.id ? { ...item, state: event.target.value as TaskNodeState } : item))}>{Object.entries(stateLabel).filter(([value]) => !['running', 'review', 'failed', 'ready'].includes(value)).map(([value, label]) => <option key={value} value={value}>{label}</option>)}</select></label><button className="task-graph-remove" disabled={node.state === 'running'} aria-label={'删除任务 ' + node.title} onClick={() => update((nodes) => nodes.filter((item) => item.id !== node.id).map((item) => ({ ...item, dependsOn: item.dependsOn.filter((id) => id !== node.id) })))}>删除</button></div><textarea value={node.description} maxLength={4000} rows={2} aria-label={node.title + ' 的说明'} onChange={(event) => update((nodes) => nodes.map((item) => item.id === node.id ? { ...item, description: event.target.value } : item))} placeholder="任务说明与验收条件" /><div className="task-graph-dependencies"><strong>依赖</strong>{graph.nodes.filter((candidate) => candidate.id !== node.id).map((candidate) => <label key={candidate.id}><input type="checkbox" checked={node.dependsOn.includes(candidate.id)} disabled={node.state === 'running'} onChange={(event) => update((nodes) => nodes.map((item) => item.id === node.id ? { ...item, dependsOn: event.target.checked ? [...item.dependsOn, candidate.id] : item.dependsOn.filter((id) => id !== candidate.id) } : item))} />{candidate.title}</label>)}<span>调度状态：{stateLabel[deriveTaskState(node, graph.nodes)]}</span></div>{node.worktreePath && <div className="task-graph-worktree"><code>{node.branch} · {node.worktreePath}</code>{node.state === 'review' && <button className="agent-secondary-button" onClick={() => void openNodeReview(node)} disabled={busy}>审阅 worktree 差异</button>}{node.state === 'running' && node.agentTaskId && <button className="agent-danger-button" onClick={() => void cancelAgentTask(node.agentTaskId!)}>取消子 Agent</button>}{node.state === 'failed' && <button className="agent-secondary-button" onClick={() => retry(node)}>在原 worktree 重试</button>}{node.state === 'done' && <button className="agent-quiet-button" onClick={() => void openNodeReview(node)} disabled={busy}>查看分支 / 清理</button>}</div>}</article>)}</div>}
      <footer className="task-graph-footer">最近保存：{graph.updatedAt ? new Date(graph.updatedAt).toLocaleString() : '尚未保存'} · DAG、worktree 位置和执行状态只保存在此设备。</footer>
    </>}
    {review && reviewNode && <div className="task-graph-modal-backdrop"><section className="task-graph-review-modal" role="dialog" aria-modal="true" aria-label="Worktree 差异审阅"><header><div><div className="mcp-eyebrow">BRANCH DIFF REVIEW</div><h2>{reviewNode.title}</h2><p>{review.record.branch} → {review.record.workspace}</p></div><button className="task-graph-remove" onClick={() => { setReview(null); setReviewNode(null) }}>关闭</button></header><div className="task-graph-review-status"><strong>Git 状态</strong><pre>{review.status || '工作树干净'}</pre></div><div className="task-graph-diff"><strong>逐文件差异 · {reviewedDiffs.length} 个文件</strong>{reviewedDiffs.length ? reviewedDiffs.map((item) => <details key={item.path} open><summary><code>{item.path}</code></summary><pre>{item.diff}</pre></details>) : <pre>（暂无差异）</pre>}{review.diffTruncated && <p>[差异超过 1 MB，已截断]</p>}</div>{review.hasUnstaged && <><label className="task-graph-consent"><input type="checkbox" checked={stageConsent} onChange={(event) => setStageConsent(event.target.checked)} /><span>我已检查上方 Git 文件清单，批准暂存该 worktree 内所有非凭据文件；随后会显示完整暂存差异。</span></label><button className="agent-secondary-button" disabled={!stageConsent || busy} onClick={() => void stage()}>暂存全部并生成完整差异</button></>}{review.hasStaged && <button className="agent-quiet-button" disabled={busy} onClick={() => void unstage()}>取消全部暂存（保留文件）</button>}{review.hasStaged && !review.hasUnstaged && <><label>提交说明<input className="task-graph-commit-message" value={commitMessage} maxLength={160} onChange={(event) => setCommitMessage(event.target.value)} /></label><label className="task-graph-consent"><input type="checkbox" checked={commitConsent} onChange={(event) => setCommitConsent(event.target.checked)} /><span>我已检查完整差异，批准创建分支提交；将调用本机 Git 配置和项目 hooks。</span></label><button className="agent-secondary-button" disabled={!commitConsent || busy} onClick={() => void commit()}>批准并创建分支提交</button></>}{!review.status.trim() && !review.hasStaged && !review.hasUnstaged && review.diff && !mergeResult?.merged && <><label className="task-graph-consent"><input type="checkbox" checked={mergeConsent} onChange={(event) => setMergeConsent(event.target.checked)} /><span>我批准把分支 {review.record.branch} 合并到主工作区；Git hooks 会按本机配置运行，若冲突则保留冲突状态供我处理。</span></label><button className="agent-primary-button" disabled={!mergeConsent || busy} onClick={() => void merge()}>批准并合并到主工作区</button></>}{mergeResult?.conflicted && <div className="task-graph-error">{mergeResult.message}<pre>{mergeResult.status}</pre></div>}{reviewNode.state === 'done' && <button className="agent-danger-button" disabled={busy} onClick={() => void cleanup()}>移除干净 worktree（保留分支）</button>}</section></div>}
    {message && <div className="task-graph-message" role="status">{message}</div>}{error && <div className="agent-error-toast" role="alert">{error}<button onClick={() => setError('')}>×</button></div>}
  </section>
}

function splitDiffFiles(diff: string): Array<{ path: string; diff: string }> {
  const blocks = diff.split(/(?=^diff --git )/m).filter((block) => block.trim())
  return blocks.map((block, index) => {
    const header = block.split(/\r?\n/, 1)[0] ?? ''
    const match = header.match(/^diff --git a\/(.*) b\/(.*)$/)
    return { path: match?.[2] ?? `文件 ${index + 1}`, diff: block }
  })
}
