import { useCallback, useEffect, useRef, useState } from 'react'
import { CommandPalette } from './components/CommandPalette'
import { WorkbenchShell } from './components/WorkbenchShell'
import { McpWorkbench } from './components/McpWorkbench'
import { AgentWorkbench } from './components/AgentWorkbench'
import { TaskGraphWorkbench } from './components/TaskGraphWorkbench'
import { E2bWorkbench } from './components/E2bWorkbench'
import { LocalContextWorkbench } from './components/LocalContextWorkbench'
import { SshWorkbench } from './components/SshWorkbench'
import { GitWorkbench } from './components/GitWorkbench'
import { SettingsWorkbench } from './components/SettingsWorkbench'
import { ActivityWorkbench } from './components/ActivityWorkbench'
import { commands } from './data/commands'
import { emptyWorkspaceState, type WorkspaceState } from './data/workspaces'
import { setMcpProviderWorkspace } from './services/mcpProviderGateway'
import { chooseWorkspace, closeActiveWorkspace, exportWorkspaceConfig, importWorkspaceConfig, loadWorkspaceState, removeRecentWorkspace, setActiveWorkspace } from './services/workspaceStore'
import './App.css'

function App() {
  const [paletteOpen, setPaletteOpen] = useState(false)
  const [notice, setNotice] = useState('')
  const [workspaceState, setWorkspaceState] = useState<WorkspaceState>(emptyWorkspaceState)
  const [unavailablePaths, setUnavailablePaths] = useState<string[]>([])
  const [workspaceBusy, setWorkspaceBusy] = useState(false)
  const [activeView, setActiveView] = useState<'workspace' | 'mcp' | 'agent' | 'graph' | 'remote' | 'ssh' | 'knowledge' | 'git' | 'settings' | 'activity'>('workspace')
  const [agentActivity, setAgentActivity] = useState({ running: false, approvals: 0, label: '就绪' })
  const [taskSummary, setTaskSummary] = useState({ total: 0, running: 0, review: 0, failed: 0, ready: 0 })
  const commandTriggerRef = useRef<HTMLButtonElement>(null)

  useEffect(() => {
    let mounted = true
    loadWorkspaceState().then(({ state, unavailablePaths: missing }) => {
      if (!mounted) return
      setWorkspaceState(state)
      setUnavailablePaths(missing)
    }).catch((error: unknown) => {
      if (mounted) setNotice(error instanceof Error ? error.message : '无法加载本地工作区设置')
    })
    return () => { mounted = false }
  }, [])

  useEffect(() => {
    void setMcpProviderWorkspace(workspaceState.activePath).catch(() => undefined)
  }, [workspaceState.activePath])

  const openWorkspace = useCallback(async () => {
    setWorkspaceBusy(true)
    try {
      const path = await chooseWorkspace(workspaceState.activePath)
      if (!path) return
      const next = await setActiveWorkspace(workspaceState, path)
      setWorkspaceState(next)
      setUnavailablePaths((paths) => paths.filter((item) => item.toLocaleLowerCase() !== path.toLocaleLowerCase()))
      setNotice('工作区已打开；当前仅保存路径，不读取项目内容。')
    } catch (error) {
      setNotice(error instanceof Error ? error.message : '无法打开工作区')
    } finally {
      setWorkspaceBusy(false)
    }
  }, [workspaceState])

  const selectWorkspace = useCallback(async (path: string) => {
    setWorkspaceBusy(true)
    try {
      setWorkspaceState(await setActiveWorkspace(workspaceState, path))
      setNotice('已切换到所选工作区。')
    } catch (error) {
      setNotice(error instanceof Error ? error.message : '无法切换工作区')
    } finally {
      setWorkspaceBusy(false)
    }
  }, [workspaceState])

  const removeWorkspace = useCallback(async (path: string) => {
    try {
      setWorkspaceState(await removeRecentWorkspace(workspaceState, path))
      setUnavailablePaths((paths) => paths.filter((item) => item.toLocaleLowerCase() !== path.toLocaleLowerCase()))
    } catch (error) {
      setNotice(error instanceof Error ? error.message : '无法移除最近工作区')
    }
  }, [workspaceState])

  const closeWorkspace = useCallback(async () => {
    try {
      setWorkspaceState(await closeActiveWorkspace(workspaceState))
    } catch (error) {
      setNotice(error instanceof Error ? error.message : '无法关闭工作区')
    }
  }, [workspaceState])

  const exportWorkspace = useCallback(async () => {
    try { if (await exportWorkspaceConfig(workspaceState)) setNotice('工作区配置已导出。') }
    catch (error) { setNotice(error instanceof Error ? error.message : '无法导出工作区配置') }
  }, [workspaceState])

  const importWorkspace = useCallback(async () => {
    try {
      const imported = await importWorkspaceConfig()
      if (!imported) return
      setWorkspaceState(imported.state)
      setUnavailablePaths(imported.unavailablePaths)
      setNotice('工作区配置已导入；不存在的路径会标记为不可用。')
    } catch (error) { setNotice(error instanceof Error ? error.message : '无法导入工作区配置') }
  }, [])

  const openPalette = useCallback(() => setPaletteOpen(true), [])
  const closePalette = useCallback(() => {
    setPaletteOpen(false)
    window.requestAnimationFrame(() => commandTriggerRef.current?.focus())
  }, [])

  useEffect(() => {
    const handleShortcut = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault()
        if (paletteOpen) closePalette()
        else openPalette()
      }
    }
    window.addEventListener('keydown', handleShortcut)
    return () => window.removeEventListener('keydown', handleShortcut)
  }, [closePalette, openPalette, paletteOpen])

  useEffect(() => {
    if (!notice) return
    const timer = window.setTimeout(() => setNotice(''), 2600)
    return () => window.clearTimeout(timer)
  }, [notice])

  return (
    <>
      <WorkbenchShell onOpenCommands={openPalette} commandTriggerRef={commandTriggerRef} workspaceState={workspaceState} unavailablePaths={unavailablePaths} workspaceBusy={workspaceBusy} onOpenWorkspace={openWorkspace} onSelectWorkspace={selectWorkspace} onRemoveWorkspace={removeWorkspace} onCloseWorkspace={closeWorkspace} onExportWorkspaceConfig={() => void exportWorkspace()} onImportWorkspaceConfig={() => void importWorkspace()} activeView={activeView} onNavigate={setActiveView} agentActivity={agentActivity} taskSummary={taskSummary} agentContent={<AgentWorkbench workspace={workspaceState.activePath} onActivity={setAgentActivity} active={activeView === 'agent'} onNavigate={setActiveView} />} taskGraphContent={<TaskGraphWorkbench workspace={workspaceState.activePath} active={activeView === 'graph'} onSummary={setTaskSummary} />} remoteContent={<E2bWorkbench active={activeView === 'remote'} workspace={workspaceState.activePath} />} sshContent={<SshWorkbench active={activeView === 'ssh'} workspace={workspaceState.activePath} />} knowledgeContent={<LocalContextWorkbench workspace={workspaceState.activePath} active={activeView === 'knowledge'} />} gitContent={<GitWorkbench workspace={workspaceState.activePath} active={activeView === 'git'} />} settingsContent={<SettingsWorkbench onNavigate={setActiveView} />} activityContent={<ActivityWorkbench active={activeView === 'activity'} onOpenAgent={() => setActiveView('agent')} onOpenMcp={() => setActiveView('mcp')} />}>
        <McpWorkbench onNotice={setNotice} />
      </WorkbenchShell>
      <CommandPalette open={paletteOpen} items={commands} onClose={closePalette} onSelect={(item) => {
        if (item.id === 'open-workspace') void openWorkspace()
        else if (item.id === 'manage-mcp') setActiveView('mcp')
        else if (item.id === 'agent-task') setActiveView('agent')
        else if (item.id === 'show-changes') setActiveView('git')
        else if (item.id === 'open-settings') setActiveView('settings')
        else if (item.id === 'search-workspace') setActiveView('knowledge')
        else if (item.id === 'task-planner') setActiveView('graph')
        else if (item.id === 'remote-sandbox') setActiveView('remote')
        else if (item.id === 'remote-ssh') setActiveView('ssh')
        else if (item.id === 'local-context') setActiveView('knowledge')
        else if (item.id === 'open-activity') setActiveView('activity')
        else if (item.id === 'import-workspace-config') void importWorkspace()
        else if (item.id === 'export-workspace-config') void exportWorkspace()
        else setNotice(item.label + ' 暂无可用操作')
        closePalette()
      }} />
      {notice && <div className="toast" role="status">{notice}</div>}
    </>
  )
}

export default App
