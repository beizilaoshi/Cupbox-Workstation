export type CommandItem = {
  id: string
  label: string
  description: string
  group: string
  icon: 'folder' | 'search' | 'git' | 'plug' | 'settings' | 'spark' | 'layers' | 'cloud' | 'terminal' | 'activity'
  keywords: string[]
}

export const commands: CommandItem[] = [
  { id: 'open-workspace', label: '打开本地工作区', description: '选择一个项目文件夹', group: '工作区', icon: 'folder', keywords: ['文件夹', '项目', 'open'] },
  { id: 'search-workspace', label: '搜索工作区', description: '查找文件和代码', group: '工作区', icon: 'search', keywords: ['查找', '代码', 'search'] },
  { id: 'import-workspace-config', label: '导入工作区配置', description: '从本地 JSON 恢复最近项目列表', group: '工作区', icon: 'folder', keywords: ['配置', '导入', 'import', 'json'] },
  { id: 'export-workspace-config', label: '导出工作区配置', description: '将最近项目列表保存为本地 JSON', group: '工作区', icon: 'folder', keywords: ['配置', '导出', 'export', 'json'] },
  { id: 'local-context', label: '打开本地索引与记忆', description: '为当前项目建立本地检索索引并编辑项目记忆', group: '工作区', icon: 'search', keywords: ['索引', '检索', '记忆', '搜索', '本地'] },
  { id: 'show-changes', label: '查看代码变更', description: '审阅当前工作区的差异', group: '开发', icon: 'git', keywords: ['diff', 'git', '版本'] },
  { id: 'agent-task', label: '启动 Agent 编码', description: '创建一个经过审批的编码任务', group: '开发', icon: 'spark', keywords: ['agent', '编码', '任务', '模型'] },
  { id: 'task-planner', label: '打开任务拆解', description: '编辑当前项目的任务 DAG 和依赖', group: '开发', icon: 'layers', keywords: ['dag', '拆解', '并行', '依赖'] },
  { id: 'manage-mcp', label: '管理 MCP 服务', description: '配置工具和服务连接', group: '集成', icon: 'plug', keywords: ['工具', '连接', 'server'] },
  { id: 'remote-sandbox', label: '打开 E2B 云沙箱', description: '配置并管理隔离的远程 Linux 沙箱', group: '执行环境', icon: 'cloud', keywords: ['e2b', '远程', '云沙箱', 'sandbox'] },
  { id: 'remote-ssh', label: '打开 SSH 远程', description: '连接自己的远程 Linux 服务器并逐次审批命令', group: '执行环境', icon: 'terminal', keywords: ['ssh', '服务器', '远程', 'linux'] },
  { id: 'open-activity', label: '查看运行记录', description: '查看 Agent 任务和 MCP 审批记录', group: '应用', icon: 'activity', keywords: ['历史', '记录', '日志', 'activity'] },
  { id: 'open-settings', label: '打开设置', description: '自定义 Cupbox 工作站', group: '应用', icon: 'settings', keywords: ['偏好', '配置', 'preferences'] },
]
