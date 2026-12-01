import { Icon } from './Icon'
import { McpProviderSettings } from './McpProviderSettings'
import './SettingsWorkbench.css'

const routes = [
  { view: 'agent' as const, icon: 'spark' as const, title: '模型与编码 Agent', detail: '设置兼容 API、模型名称和仅本次运行保存的密钥。' },
  { view: 'mcp' as const, icon: 'plug' as const, title: 'MCP 指引', detail: '添加 MCP 服务说明，工具调用仍会逐次请求批准。' },
  { view: 'knowledge' as const, icon: 'search' as const, title: '项目记忆', detail: '管理项目上下文，让 Agent 按需参考。' },
]

export function SettingsWorkbench({ onNavigate }: { onNavigate: (view: 'agent' | 'mcp' | 'knowledge') => void }) {
  return <section className="settings-workbench" aria-label="设置">
    <header className="agent-header"><div><div className="mcp-eyebrow">CUPBOX CONFIGURATION</div><h1>偏好设置</h1><p>只需设置模型、MCP 指引和项目记忆；执行环境可以在聊天中按需选择。</p></div><span className="agent-live-pill"><i />本地优先</span></header>
    <McpProviderSettings />
    <div className="settings-route-grid">{routes.map((item) => <button key={item.view} className="agent-card settings-route" onClick={() => onNavigate(item.view)}><span><Icon name={item.icon} /></span><strong>{item.title}</strong><small>{item.detail}</small><em>打开设置 <Icon name="chevron" /></em></button>)}</div>
    <section className="agent-card settings-policy"><strong>安全与数据边界</strong><ul><li>工作区列表仅保存目录路径；索引和记忆按项目分别保存在本机。</li><li>Agent 文件写入、命令运行、MCP 工具调用和远程文件传输均需逐次确认。</li><li>Git 提交与 worktree 合并各自独立确认；Cupbox 不会自动推送代码。</li><li>SSH 使用系统 OpenSSH 和严格主机密钥校验，私钥保留在本机。</li></ul></section>
  </section>
}
