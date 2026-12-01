import { useCallback, useEffect, useState } from 'react'
import type { AgentTaskSummary } from '../data/agent'
import type { McpApprovalRecord } from '../data/mcp'
import { listAgentTasks } from '../services/agentGateway'
import { listMcpHistory } from '../services/mcpGateway'
import { Icon } from './Icon'
import './ActivityWorkbench.css'

const statusLabel: Record<AgentTaskSummary['status'], string> = { running: '运行中', review: '待审阅', completed: '已完成', cancelled: '已取消', interrupted: '中断', failed: '失败' }

export function ActivityWorkbench({ active, onOpenAgent, onOpenMcp }: { active: boolean; onOpenAgent: () => void; onOpenMcp: () => void }) {
  const [tasks, setTasks] = useState<AgentTaskSummary[]>([])
  const [history, setHistory] = useState<McpApprovalRecord[]>([])
  const [error, setError] = useState('')
  const load = useCallback(async () => {
    setError('')
    try { const [nextTasks, nextHistory] = await Promise.all([listAgentTasks(), listMcpHistory()]); setTasks(nextTasks); setHistory(nextHistory) }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法读取运行记录') }
  }, [])
  useEffect(() => { if (active) void load() }, [active, load])
  return <section className="activity-workbench" aria-label="运行记录" style={{ display: active ? 'flex' : 'none' }}>
    <header className="agent-header"><div><div className="mcp-eyebrow">TASKS · APPROVAL AUDIT</div><h1>运行记录</h1><p>Agent 任务状态保存在本机；MCP 审批记录仅保留当前应用运行期间。</p></div><button className="agent-secondary-button" onClick={() => void load()}><Icon name="activity" />刷新</button></header>
    <section className="agent-card activity-section"><div className="agent-card-heading"><div><strong>Agent 任务</strong><small>最近任务及可恢复状态</small></div><span className="agent-scope-tag">{tasks.length} 项</span></div>{tasks.length === 0 ? <p>没有需要审阅或恢复的 Agent 任务。</p> : tasks.map((task) => <article className="activity-row" key={task.id}><span className={'activity-status activity-' + task.status} /><span className="activity-row-main"><strong>{task.id}</strong><small>{task.workspace} · {task.files.length} 个变更文件</small></span><em>{statusLabel[task.status]}</em><button className="agent-quiet-button" onClick={onOpenAgent}>打开任务</button></article>)}</section>
    <section className="agent-card activity-section"><div className="agent-card-heading"><div><strong>MCP 审批</strong><small>调用决策与结果摘要</small></div><span className="agent-scope-tag">{history.length} 条</span></div>{history.length === 0 ? <p>当前运行期间没有 MCP 审批记录。</p> : history.map((record) => <article className="activity-row" key={record.id}><span className={'activity-status activity-' + record.status} /><span className="activity-row-main"><strong>{record.serviceName} · {record.target}</strong><small>{record.decision === 'approved' ? '已批准' : '已拒绝'} · {record.summary ?? record.kind}</small></span><em>{record.status === 'succeeded' ? '完成' : record.status === 'failed' ? '失败' : record.status === 'cancelled' ? '取消' : '待处理'}</em><button className="agent-quiet-button" onClick={onOpenMcp}>查看</button></article>)}</section>
    {error && <div className="agent-error-toast" role="alert">{error}</div>}
  </section>
}
