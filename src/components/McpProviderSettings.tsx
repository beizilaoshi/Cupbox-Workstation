import { useCallback, useEffect, useState } from 'react'
import { getMcpProviderStatus, rotateMcpProviderToken, startMcpProvider, stopMcpProvider, type McpProviderStatus } from '../services/mcpProviderGateway'

export function McpProviderSettings() {
  const [status, setStatus] = useState<McpProviderStatus | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')

  const refresh = useCallback(async () => {
    try { setStatus(await getMcpProviderStatus()); setError('') }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法读取 MCP 接入状态') }
  }, [])

  useEffect(() => { void refresh() }, [refresh])

  const perform = async (action: () => Promise<McpProviderStatus>, success: string) => {
    setBusy(true); setError(''); setNotice('')
    try { setStatus(await action()); setNotice(success) }
    catch (cause) { setError(cause instanceof Error ? cause.message : 'MCP 接入操作失败'); await refresh() }
    finally { setBusy(false) }
  }

  const copy = async (value: string, label: string) => {
    try { await navigator.clipboard.writeText(value); setNotice(`${label}已复制。`); setError('') }
    catch { setError('剪贴板不可用，请检查系统权限。') }
  }

  const stdioConfig = status ? JSON.stringify({
    mcpServers: {
      cupbox: {
        command: status.stdioCommand,
        env: { CUPBOX_MCP_URL: status.url, CUPBOX_MCP_TOKEN: status.token },
      },
    },
  }, null, 2) : ''

  const httpConfig = status ? JSON.stringify({
    url: status.url,
    headers: { Authorization: `Bearer ${status.token}` },
  }, null, 2) : ''

  return <section className="agent-card external-mcp-card" aria-label="外部 AI 接入">
    <div className="external-mcp-heading"><div><div className="mcp-eyebrow">MCP SERVER · LOCAL ONLY</div><h2>让其他 AI 调用 Cupbox</h2><p>连接 Claude、Cursor、Cline 等 MCP 客户端。Cupbox 保持运行时可用。</p></div><span className={'agent-live-pill' + (status?.running ? ' running' : '')}><i />{status?.running ? '已开启' : '已关闭'}</span></div>
    <div className="external-mcp-boundary">只监听本机 127.0.0.1；外部 AI 调用已授权的 MCP 工具时，仍会在 Cupbox 中逐次请求批准。</div>
    <div className="external-mcp-actions">
      {status?.running ? <button className="agent-secondary-button" disabled={busy} onClick={() => void perform(stopMcpProvider, 'MCP 服务已关闭。')}>关闭接入</button> : <button className="agent-primary-button" disabled={busy} onClick={() => void perform(startMcpProvider, 'MCP 服务已启动。')}>{busy ? '正在启动…' : '开启接入'}</button>}
      <button className="agent-secondary-button" disabled={busy || !status?.token} onClick={() => void perform(rotateMcpProviderToken, '访问令牌已更新，旧配置已失效。')}>轮换令牌</button>
    </div>
    {status && <div className="external-mcp-configs">
      <label>Streamable HTTP 地址<code>{status.url}</code></label>
      <button className="agent-quiet-button" disabled={!status.token} onClick={() => void copy(httpConfig, 'HTTP 连接配置')}>复制 HTTP 配置</button>
      <button className="agent-quiet-button" disabled={!status.token} onClick={() => void copy(stdioConfig, 'stdio 客户端配置')}>复制 stdio 客户端配置</button>
    </div>}
    <small className="external-mcp-help">首次使用请先开启服务，再把对应配置粘贴到其他 AI 的 MCP 设置中。仅启用“允许 Agent 请求此工具”的已连接服务会对外提供。</small>
    {notice && <div className="external-mcp-notice" role="status">{notice}</div>}
    {error && <div className="external-mcp-error" role="alert">{error}</div>}
  </section>
}
