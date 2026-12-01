import type { ReactNode, RefObject } from 'react'
import { Icon, type IconName } from './Icon'
import { workspaceName, type WorkspaceState } from '../data/workspaces'
import { TerminalWorkbench } from './TerminalWorkbench'

type WorkbenchShellProps = {
  onOpenCommands: () => void
  commandTriggerRef: RefObject<HTMLButtonElement | null>
  workspaceState: WorkspaceState
  unavailablePaths: string[]
  workspaceBusy: boolean
  onOpenWorkspace: () => void
  onSelectWorkspace: (path: string) => void
  onRemoveWorkspace: (path: string) => void
  onCloseWorkspace: () => void
  onExportWorkspaceConfig: () => void
  onImportWorkspaceConfig: () => void
  activeView: WorkbenchView
  onNavigate: (view: WorkbenchView) => void
  agentContent?: ReactNode
  taskGraphContent?: ReactNode
  remoteContent?: ReactNode
  sshContent?: ReactNode
  knowledgeContent?: ReactNode
  gitContent?: ReactNode
  settingsContent?: ReactNode
  activityContent?: ReactNode
  agentActivity: { running: boolean; approvals: number; label: string }
  taskSummary: { total: number; running: number; review: number; failed: number; ready: number }
  children?: ReactNode
}

type WorkbenchView = 'workspace' | 'mcp' | 'agent' | 'graph' | 'remote' | 'ssh' | 'knowledge' | 'git' | 'settings' | 'activity'

const viewMeta: Record<WorkbenchView, { name: IconName; label: string; context: string; module: string }> = {
  workspace: { name: 'folder', label: '工作区', context: '本地项目', module: '本地工作区' },
  mcp: { name: 'plug', label: 'MCP 服务', context: '本地 stdio', module: 'MCP 核心' },
  agent: { name: 'spark', label: 'AI 助手', context: '任务对话', module: 'AI 编码助手' },
  graph: { name: 'layers', label: '任务拆解', context: '任务 DAG', module: '任务 DAG 规划' },
  git: { name: 'git', label: '版本控制', context: '本地 Git', module: '版本控制' },
  remote: { name: 'cloud', label: 'E2B 云沙箱', context: 'E2B 远程执行', module: 'E2B 云沙箱' },
  ssh: { name: 'terminal', label: 'SSH 远程', context: 'SSH 连接', module: 'SSH 远程执行' },
  knowledge: { name: 'search', label: '索引与记忆', context: '本地索引', module: '本地索引与记忆' },
  activity: { name: 'activity', label: '运行记录', context: '本机记录', module: '运行记录' },
  settings: { name: 'settings', label: '设置', context: '本机配置', module: '工作站设置' },
}

const navigation: Array<{ name: IconName; label: string; view: WorkbenchView }> = [
  { name: 'folder', label: '工作区', view: 'workspace' },
  { name: 'spark', label: 'AI 助手', view: 'agent' },
  { name: 'layers', label: '任务拆解', view: 'graph' },
  { name: 'git', label: '版本控制', view: 'git' },
  { name: 'plug', label: 'MCP 服务', view: 'mcp' },
  { name: 'search', label: '索引与记忆', view: 'knowledge' },
  { name: 'activity', label: '运行记录', view: 'activity' },
]

export function WorkbenchShell({ onOpenCommands, commandTriggerRef, workspaceState, unavailablePaths, workspaceBusy, onOpenWorkspace, onSelectWorkspace, onRemoveWorkspace, onCloseWorkspace, onExportWorkspaceConfig, onImportWorkspaceConfig, activeView, onNavigate, agentContent, taskGraphContent, remoteContent, sshContent, knowledgeContent, gitContent, settingsContent, activityContent, agentActivity, taskSummary, children }: WorkbenchShellProps) {
  const activePath = workspaceState.activePath
  const activeMeta = viewMeta[activeView]
  const isUnavailable = (path: string) => unavailablePaths.some((item) => item.toLocaleLowerCase() === path.toLocaleLowerCase())
  return (
    <main className="app-window">
      <header className="titlebar">
        <div className="brand"><img className="brand-mark" src="/branding/cupbox-monochrome-logo.png" alt="Cupbox" /><span>Cupbox</span></div>
        <span className="titlebar-divider" />
        <div className="breadcrumb"><span>工作站</span><Icon name="chevron" /><strong>{activeView === 'workspace' && activePath ? workspaceName(activePath) : activeView === 'workspace' ? '本地工作区' : activeMeta.label}</strong></div>
        <div className="titlebar-spacer" />
        <span className="connection-pill"><i className="status-dot" />{activeView === 'remote' ? 'E2B 云端' : activeView === 'ssh' ? 'SSH 远程' : '本地模式'}</span>
        <button className="top-action" onClick={onOpenCommands} ref={commandTriggerRef} aria-haspopup="dialog"><Icon name="search" />快速命令 <kbd>Ctrl K</kbd></button>
      </header>

      <div className="workbench">
        <nav className="activity-rail" aria-label="主导航">
          {navigation.map((item) => {
            const active = activeView === item.view
            return <button key={item.view} className={'rail-button' + (active ? ' active' : '')} aria-label={item.label} aria-current={active ? 'page' : undefined} title={item.label} onClick={() => onNavigate(item.view)}><Icon name={item.name} /></button>
          })}
          <span className="rail-spacer" />
          <button className={'rail-button' + (activeView === 'settings' ? ' active' : '')} aria-label="设置" title="设置" onClick={() => onNavigate('settings')}><Icon name="settings" /></button>
        </nav>

        <aside className="project-sidebar">
          <div className="sidebar-heading"><span>项目</span><button className="sidebar-icon-button" aria-label="打开本地项目" title="打开本地项目" onClick={onOpenWorkspace} disabled={workspaceBusy}><Icon name="plus" /></button></div>
          <div className="sidebar-body">
            {workspaceState.recentPaths.length === 0 && <div className="workspace-empty">
              <span className="empty-folder-icon"><Icon name="folder" /></span>
              <strong>还没有打开项目</strong>
              <p>选择一个本地文件夹，开始你的工作区。</p>
              <button className="disabled-folder-button" onClick={onOpenWorkspace} disabled={workspaceBusy}><Icon name="plus" />{workspaceBusy ? '正在打开…' : '打开文件夹'}</button>
            </div>}
            {workspaceState.recentPaths.length > 0 && <div className="recent-workspaces"><div className="recent-heading">最近打开</div>{workspaceState.recentPaths.map((path) => <div className={'recent-workspace' + (activePath?.toLocaleLowerCase() === path.toLocaleLowerCase() ? ' active' : '')} key={path}><button className="recent-select" onClick={() => onSelectWorkspace(path)} disabled={workspaceBusy || isUnavailable(path)} title={path}><Icon name="folder" /><span><strong>{workspaceName(path)}</strong><small>{isUnavailable(path) ? '文件夹不可用' : path}</small></span></button><button className="recent-remove" onClick={() => onRemoveWorkspace(path)} aria-label={'从最近项目中移除 ' + workspaceName(path)} title="移除"><span aria-hidden="true">×</span></button></div>)}</div>}
          </div>
          <div className="sidebar-footnote"><span className="privacy-note"><Icon name="lock" />工作区面板仅保存路径</span><div className="workspace-config-actions"><button onClick={onImportWorkspaceConfig}>导入配置</button><button onClick={onExportWorkspaceConfig}>导出配置</button></div><span>状态保存在本地设备</span></div>
        </aside>

        <section className="main-area" aria-label={activeMeta.label + '面板'}>
          <div className="main-toolbar"><div className="view-title"><Icon name={activeMeta.name} />{activeView === 'workspace' ? activePath ? workspaceName(activePath) : activeMeta.label : activeMeta.label}</div><div className="view-context"><span>{activeView === 'workspace' && !activePath ? '未连接项目' : activeMeta.context}</span><i className="context-separator" /><span>{workspaceBusy ? '正在切换' : activeView === 'workspace' && !activePath ? '待连接' : '就绪'}</span></div></div>
          <div className={'center-stage' + (activeView !== 'workspace' ? ' mcp-center-stage' : '')}>
            <div style={{ display: activeView === 'mcp' ? 'contents' : 'none' }}>{children}</div>
            <div style={{ display: activeView === 'agent' ? 'contents' : 'none' }}>{agentContent}</div>
            <div style={{ display: activeView === 'graph' ? 'contents' : 'none' }}>{taskGraphContent}</div>
            <div style={{ display: activeView === 'remote' ? 'contents' : 'none' }}>{remoteContent}</div>
            <div style={{ display: activeView === 'ssh' ? 'contents' : 'none' }}>{sshContent}</div>
            <div style={{ display: activeView === 'knowledge' ? 'contents' : 'none' }}>{knowledgeContent}</div>
            <div style={{ display: activeView === 'git' ? 'contents' : 'none' }}>{gitContent}</div>
            <div style={{ display: activeView === 'settings' ? 'contents' : 'none' }}>{settingsContent}</div>
            <div style={{ display: activeView === 'activity' ? 'contents' : 'none' }}>{activityContent}</div>
            {activeView === 'workspace' && <>
            {activePath ? <div className="active-workspace-card"><div className="welcome-emblem"><Icon name="folder" /></div><div className="eyebrow">LOCAL WORKSPACE</div><h1>{workspaceName(activePath)}</h1><p className="active-workspace-path">{activePath}</p><div className="workspace-privacy-banner"><Icon name="lock" /><span><strong>工作区面板仅保存路径</strong><small>已连接的 MCP 服务按本机权限运行；工具和资源操作均需逐次审批。</small></span></div><button className="secondary-button close-workspace-button" onClick={onCloseWorkspace}>关闭工作区</button></div> : <div className="welcome-card">
              <div className="welcome-emblem"><Icon name="box" /></div>
              <div className="eyebrow">YOUR LOCAL AI WORKSPACE</div>
              <h1>从一个工作区开始</h1>
              <p className="welcome-copy">连接本地项目后，Cupbox 会成为你的 AI 开发工作台。代码和项目数据优先留在本机。</p>
              <div className="welcome-actions">
                <button className="primary-button" onClick={onOpenWorkspace} disabled={workspaceBusy}><Icon name="plus" />{workspaceBusy ? '正在打开…' : '打开本地项目'}</button>
                <button className="secondary-button" onClick={onOpenCommands}><Icon name="command" />浏览快捷命令</button>
              </div>
              <div className="shortcut-hint">按 <kbd>Ctrl</kbd><kbd>K</kbd> 随时打开命令面板</div>
              <div className="center-footer"><span className="footer-item"><Icon name="lock" />本地优先</span><span className="footer-item"><Icon name="layers" />模块化扩展</span><span className="footer-item"><Icon name="check" />人工审批</span></div>
            </div>}
            </>}
          </div>
          <TerminalWorkbench workspace={activePath} />
        </section>

        <aside className="inspector" aria-label="任务和活动">
          <div className="inspector-header">活动面板</div>
          <section className="inspector-section"><div className="section-label">Agent 状态 <Icon name="activity" /></div><div className="agent-empty"><span className="agent-avatar"><Icon name="spark" /></span><div><strong>{agentActivity.label}</strong><p>{agentActivity.running ? '当前运行单个编码任务。' : '模型不会自动执行，写入和命令均需逐次审批。'}</p></div></div></section>
          <section className="inspector-section"><div className="section-label">当前任务 <Icon name="layers" /></div><button className="task-placeholder task-summary-button" onClick={() => onNavigate('graph')} aria-label="打开任务拆解"><strong>{taskSummary.total} 项任务</strong><span>{taskSummary.running} 运行中 · {taskSummary.review} 待审阅</span><span>{taskSummary.ready} 可开始 · {taskSummary.failed} 失败</span></button></section>
          <section className="inspector-section"><button className="approval-row approval-action" onClick={() => onNavigate('activity')} aria-label="查看审批与运行记录"><span>审批与运行记录</span><span className="approval-count">{agentActivity.approvals}</span></button></section>
          <span className="inspector-spacer" />
            <div className="phase-card"><span>当前工作区模块</span><strong>{activeMeta.module}</strong></div>
        </aside>
      </div>
    </main>
  )
}
