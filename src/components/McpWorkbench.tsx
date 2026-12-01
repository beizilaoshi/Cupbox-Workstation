import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { emptyCapabilities, type McpApprovalPreview, type McpApprovalRecord, type McpCapabilities, type McpEnvironmentVariable, type McpServiceDefinition, type McpServiceSummary, type McpTool } from '../data/mcp'
import { connectMcpService, disconnectMcpService, getMcpCapabilities, listMcpHistory, listMcpServices, prepareMcpResourceRead, prepareMcpToolCall, removeMcpService, resolveMcpApproval, saveMcpService, setMcpAgentToolEnabled } from '../services/mcpGateway'
import { Icon } from './Icon'
import './McpWorkbench.css'

type ViewTab = 'tools' | 'resources' | 'prompts' | 'history'

function newId(): string {
  return globalThis.crypto?.randomUUID?.() ?? `mcp-${Date.now()}-${Math.random().toString(16).slice(2)}`
}

function freshEnvironment(): McpEnvironmentVariable {
  return { id: newId(), key: '', value: '', secret: false }
}

function describeCommand(service: McpServiceSummary): string {
  return [service.command, ...service.args].map((part) => `"${part.replaceAll('"', '\\"')}"`).join(' ')
}

function formatTime(value: string): string {
  const millis = Number(value.replace('unix-ms:', ''))
  return Number.isFinite(millis) ? new Date(millis).toLocaleTimeString() : value
}

export function McpWorkbench({ onNotice }: { onNotice: (message: string) => void }) {
  const [services, setServices] = useState<McpServiceSummary[]>([])
  const [history, setHistory] = useState<McpApprovalRecord[]>([])
  const [capabilities, setCapabilities] = useState<Record<string, McpCapabilities>>({})
  const [selectedId, setSelectedId] = useState('')
  const [tab, setTab] = useState<ViewTab>('tools')
  const [loading, setLoading] = useState(true)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [editorOpen, setEditorOpen] = useState(false)
  const [editingId, setEditingId] = useState<string | null>(null)
  const [formName, setFormName] = useState('')
  const [formCommand, setFormCommand] = useState('')
  const [formArgs, setFormArgs] = useState('')
  const [formCwd, setFormCwd] = useState('')
  const [environment, setEnvironment] = useState<McpEnvironmentVariable[]>([])
  const [connectOpen, setConnectOpen] = useState(false)
  const [secretValues, setSecretValues] = useState<Record<string, string>>({})
  const [toolDraft, setToolDraft] = useState<{ tool: McpTool; text: string } | null>(null)
  const [pending, setPending] = useState<McpApprovalPreview | null>(null)
  const [result, setResult] = useState<unknown>(null)
  const pendingRef = useRef<McpApprovalPreview | null>(null)
  const mountedRef = useRef(true)

  const refresh = useCallback(async () => {
    const [nextServices, nextHistory] = await Promise.all([listMcpServices(), listMcpHistory()])
    setServices(nextServices)
    setHistory(nextHistory)
    setSelectedId((current) => current && nextServices.some((service) => service.id === current) ? current : nextServices[0]?.id ?? '')
    const connected = nextServices.filter((service) => service.status === 'connected' && !capabilities[service.id])
    if (connected.length > 0) {
      const entries = await Promise.all(connected.map(async (service) => {
        try { return [service.id, await getMcpCapabilities(service.id)] as const }
        catch { return [service.id, emptyCapabilities] as const }
      }))
      setCapabilities((current) => ({ ...current, ...Object.fromEntries(entries) }))
    }
  }, [capabilities])

  useEffect(() => {
    let active = true
    refresh().catch((cause: unknown) => active && setError(cause instanceof Error ? cause.message : '无法加载 MCP 服务'))
      .finally(() => active && setLoading(false))
    const timer = window.setInterval(() => { if (active) void refresh().catch(() => undefined) }, 1500)
    return () => {
      active = false
      window.clearInterval(timer)
    }
  }, [refresh])

  useEffect(() => { pendingRef.current = pending }, [pending])

  useEffect(() => {
    mountedRef.current = true
    return () => {
      mountedRef.current = false
      const outstanding = pendingRef.current
      pendingRef.current = null
      if (outstanding) void resolveMcpApproval(outstanding.id, false).catch(() => undefined)
    }
  }, [])

  const selected = services.find((service) => service.id === selectedId) ?? null
  const currentCapabilities = selected ? capabilities[selected.id] ?? emptyCapabilities : emptyCapabilities
  const connectedCount = services.filter((service) => service.status === 'connected').length
  const secretKeys = useMemo(() => environment.filter((item) => item.secret && item.key.trim()).map((item) => item.key.trim()), [environment])

  const startCreate = () => {
    setEditingId(null)
    setFormName('')
    setFormCommand('')
    setFormArgs('')
    setFormCwd('')
    setEnvironment([])
    setEditorOpen(true)
  }

  const startEdit = (service: McpServiceSummary) => {
    setEditingId(service.id)
    setFormName(service.name)
    setFormCommand(service.command)
    setFormArgs(service.args.join('\n'))
    setFormCwd(service.cwd ?? '')
    const rows = [
      ...Object.entries(service.env).map(([key, value]) => ({ id: newId(), key, value, secret: false })),
      ...service.secretKeys.map((key) => ({ id: newId(), key, value: '', secret: true })),
    ]
    setEnvironment(rows)
    setEditorOpen(true)
  }

  const closeEditor = () => {
    setEditorOpen(false)
    setEnvironment((items) => items.map((item) => item.secret ? { ...item, value: '' } : item))
  }

  const save = async () => {
    const env = Object.fromEntries(environment.filter((item) => item.key.trim() && !item.secret).map((item) => [item.key.trim(), item.value]))
    const definition: McpServiceDefinition = {
      id: editingId ?? newId(),
      name: formName.trim(),
      command: formCommand.trim(),
      args: formArgs.split(/\r?\n/).map((argument) => argument.trim()).filter(Boolean),
      cwd: formCwd.trim() || null,
      env,
      secretKeys,
      agentTools: editingId ? services.find((service) => service.id === editingId)?.agentTools ?? [] : [],
    }
    setBusy(true)
    setError('')
    try {
      await saveMcpService(definition)
      await refresh()
      setSelectedId(definition.id)
      setEditorOpen(false)
      setEnvironment((items) => items.map((item) => item.secret ? { ...item, value: '' } : item))
      onNotice('MCP 服务配置已保存；敏感变量未写入本地配置。')
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : '无法保存 MCP 服务')
    } finally { setBusy(false) }
  }

  const beginConnect = () => {
    if (!selected) return
    setSecretValues(Object.fromEntries(selected.secretKeys.map((key) => [key, ''])))
    setConnectOpen(true)
  }

  const connect = async () => {
    if (!selected) return
    setBusy(true)
    setError('')
    try {
      const found = await connectMcpService(selected.id, secretValues)
      setCapabilities((current) => ({ ...current, [selected.id]: found }))
      setConnectOpen(false)
      setSecretValues({})
      await refresh()
      onNotice(`已连接 ${selected.name}，发现 ${found.tools.length} 个工具和 ${found.resources.length} 个资源。`)
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : '连接 MCP 服务失败')
      await refresh().catch(() => undefined)
    } finally { setBusy(false) }
  }

  const disconnect = async (service: McpServiceSummary) => {
    setBusy(true)
    setError('')
    try {
      await disconnectMcpService(service.id)
      setCapabilities((current) => { const next = { ...current }; delete next[service.id]; return next })
      await refresh()
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法断开 MCP 服务') }
    finally { setBusy(false) }
  }

  const cancelConnect = async () => {
    if (!selected) return
    setConnectOpen(false)
    setSecretValues({})
    try { await disconnectMcpService(selected.id) }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法取消 MCP 连接') }
    finally { setBusy(false); await refresh().catch(() => undefined) }
  }

  const remove = async (service: McpServiceSummary) => {
    if (!window.confirm(`移除服务“${service.name}”的本地配置？`)) return
    try {
      await removeMcpService(service.id)
      setCapabilities((current) => { const next = { ...current }; delete next[service.id]; return next })
      await refresh()
      onNotice('已移除 MCP 服务配置。')
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法移除服务') }
  }

  const prepareTool = async () => {
    if (!selected || !toolDraft) return
    try {
      const args = JSON.parse(toolDraft.text) as unknown
      const preview = await prepareMcpToolCall(selected.id, toolDraft.tool.name, args)
      if (!mountedRef.current) { void resolveMcpApproval(preview.id, false).catch(() => undefined); return }
      pendingRef.current = preview
      setPending(preview)
      setToolDraft(null)
      setResult(null)
      setError('')
    } catch (cause) { setError(cause instanceof Error ? cause.message : '参数必须是有效 JSON') }
  }

  const prepareResource = async (uri: string) => {
    if (!selected) return
    try {
      const preview = await prepareMcpResourceRead(selected.id, uri)
      if (!mountedRef.current) { void resolveMcpApproval(preview.id, false).catch(() => undefined); return }
      pendingRef.current = preview
      setPending(preview)
      setResult(null)
      setError('')
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法准备资源读取审批') }
  }

  const resolve = async (approved: boolean) => {
    if (!pending) return
    setBusy(true)
    try {
      const output = await resolveMcpApproval(pending.id, approved)
      if (approved) setResult(output)
      pendingRef.current = null
      setPending(null)
      await refresh()
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : '处理审批失败')
      pendingRef.current = null
      setPending(null)
      await refresh().catch(() => undefined)
    }
    finally { setBusy(false) }
  }

  const updateEnvironment = (id: string, patch: Partial<McpEnvironmentVariable>) => setEnvironment((items) => items.map((item) => item.id === id ? { ...item, ...patch } : item))

  const toggleAgentTool = async (tool: McpTool, enabled: boolean) => {
    if (!selected) return
    setBusy(true); setError('')
    try {
      await setMcpAgentToolEnabled(selected.id, tool.name, enabled)
      setServices((current) => current.map((service) => service.id === selected.id ? { ...service, agentTools: enabled ? [...new Set([...service.agentTools, tool.name])] : service.agentTools.filter((name) => name !== tool.name) } : service))
      onNotice(enabled ? `已允许 Agent 请求 ${tool.name}；每次调用仍需审批。` : `已撤销 Agent 对 ${tool.name} 的访问。`)
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法更新 Agent 工具授权') }
    finally { setBusy(false) }
  }

  return (
    <section className="mcp-workbench" aria-label="MCP 服务管理">
      <header className="mcp-header">
        <div><div className="mcp-eyebrow">LOCAL INTEGRATIONS</div><h1>MCP 服务</h1><p>连接本机 MCP 工具。服务以你的当前账户权限运行，每次工具调用都要经过确认。</p></div>
        <button className="mcp-primary-button" onClick={startCreate}><Icon name="plus" />添加服务</button>
      </header>

      <div className="mcp-layout">
        <aside className="mcp-service-list">
          <div className="mcp-list-heading"><span>服务目录</span><small>{connectedCount} 已连接</small></div>
          {loading ? <div className="mcp-muted-empty">正在读取本地服务配置…</div> : services.length === 0 ? <div className="mcp-muted-empty"><Icon name="plug" /><strong>还没有 MCP 服务</strong><span>添加 stdio 服务后，先检查命令，再手动连接。</span></div> : services.map((service) => <button key={service.id} className={'mcp-service-item' + (service.id === selectedId ? ' selected' : '')} onClick={() => { setSelectedId(service.id); closeEditor() }}>
            <i className={'mcp-status-dot ' + service.status} /><span className="mcp-service-copy"><strong>{service.name}</strong><small>{service.command}</small></span><span className="mcp-service-state">{service.status === 'connected' ? '已连接' : service.status === 'connecting' ? '连接中' : service.status === 'error' ? '错误' : '已断开'}</span>
          </button>)}
          <div className="mcp-local-note"><Icon name="lock" /><span>服务配置只保存在本机，不会自动连接。</span></div>
        </aside>

        <div className="mcp-detail">
          {editorOpen ? <div className="mcp-editor">
            <div className="mcp-detail-top"><div><div className="mcp-eyebrow">SERVICE DEFINITION</div><h2>{editingId ? '编辑服务' : '添加本地服务'}</h2></div><button className="mcp-icon-button" onClick={closeEditor} aria-label="关闭编辑">×</button></div>
            <div className="mcp-form-grid">
              <label>服务名称<input value={formName} onChange={(event) => setFormName(event.target.value)} placeholder="例如：Filesystem" /></label>
              <label>程序路径或名称<input value={formCommand} onChange={(event) => setFormCommand(event.target.value)} placeholder="例如：npx、python 或可执行文件路径" /></label>
              <label className="mcp-wide-field">参数 <small>每行一个参数，不经过 shell 解析</small><textarea value={formArgs} onChange={(event) => setFormArgs(event.target.value)} rows={4} placeholder={'-y\n@modelcontextprotocol/server-filesystem\nC:\\Projects'} /></label>
              <label className="mcp-wide-field">工作目录<input value={formCwd} onChange={(event) => setFormCwd(event.target.value)} placeholder="可选；留空则继承应用目录" /></label>
              <div className="mcp-wide-field mcp-env-editor"><div className="mcp-env-heading"><span>环境变量</span><button className="mcp-text-button" onClick={() => setEnvironment((items) => [...items, freshEnvironment()])}><Icon name="plus" />添加变量</button></div>
                {environment.map((item) => <div className="mcp-env-row" key={item.id}><input aria-label="变量名" value={item.key} onChange={(event) => updateEnvironment(item.id, { key: event.target.value })} placeholder="变量名"/><input aria-label={item.secret ? '敏感变量值' : '变量值'} value={item.value} type={item.secret ? 'password' : 'text'} onChange={(event) => updateEnvironment(item.id, { value: event.target.value })} placeholder={item.secret ? '仅当前运行保留' : '变量值'} /><label className="mcp-secret-toggle"><input type="checkbox" checked={item.secret} onChange={(event) => updateEnvironment(item.id, { secret: event.target.checked })} />敏感</label><button className="mcp-icon-button" onClick={() => setEnvironment((items) => items.filter((row) => row.id !== item.id))} aria-label="移除此变量">×</button></div>)}
                <small>勾选“敏感”的值只在内存中传给服务；保存配置时不会保留，之后每次连接都要重新输入。</small>
              </div>
            </div>
            <div className="mcp-form-actions"><button className="mcp-secondary-button" onClick={closeEditor}>取消</button><button className="mcp-primary-button" disabled={busy || !formName.trim() || !formCommand.trim()} onClick={save}>{busy ? '正在保存…' : '保存服务'}</button></div>
          </div> : selected ? <>
            <div className="mcp-detail-top"><div><div className="mcp-eyebrow">STDIO MCP SERVER</div><h2>{selected.name}</h2><code className="mcp-command-inline">{describeCommand(selected)}</code><p className="mcp-cwd-copy">{selected.cwd ? `工作目录：${selected.cwd}` : '工作目录：继承应用启动目录'}</p></div>
              <div className="mcp-service-actions">{selected.status === 'connected' ? <button className="mcp-secondary-button" disabled={busy} onClick={() => void disconnect(selected)}>断开服务</button> : <button className="mcp-primary-button" disabled={busy} onClick={beginConnect}><Icon name="plug" />连接</button>}<button className="mcp-icon-button" title="编辑服务" aria-label="编辑服务" onClick={() => startEdit(selected)}><Icon name="settings" /></button><button className="mcp-icon-button danger" title="移除服务" aria-label="移除服务" onClick={() => void remove(selected)} disabled={selected.status === 'connected'}>×</button></div>
            </div>
            {selected.error && <div className="mcp-error-banner">{selected.error}</div>}
            {selected.status === 'connected' ? <>
              <div className="mcp-capability-tabs" role="tablist">{(['tools', 'resources', 'prompts', 'history'] as ViewTab[]).map((key) => <button key={key} role="tab" aria-selected={tab === key} className={tab === key ? 'active' : ''} onClick={() => setTab(key)}>{key === 'tools' ? `工具 ${currentCapabilities.tools.length}` : key === 'resources' ? `资源 ${currentCapabilities.resources.length}` : key === 'prompts' ? `提示 ${currentCapabilities.prompts.length}` : `审批记录 ${history.length}`}</button>)}</div>
              <div className="mcp-capability-list">
                {tab === 'tools' && (currentCapabilities.tools.length ? currentCapabilities.tools.map((tool) => <article className="mcp-capability-card" key={tool.name}><div><strong>{tool.name}</strong><p>{tool.description || '该工具没有提供说明。'}</p><label className="mcp-agent-tool-toggle"><input type="checkbox" checked={selected.agentTools.includes(tool.name)} disabled={busy} onChange={(event) => void toggleAgentTool(tool, event.target.checked)} />允许 Agent 请求此工具 <small>调用时仍需逐次审批</small></label><details><summary>输入参数结构</summary><pre>{JSON.stringify(tool.inputSchema, null, 2)}</pre></details></div><button className="mcp-small-button" onClick={() => { setToolDraft({ tool, text: '{\n  \n}' }); setError('') }}>手动调用…</button></article>) : <div className="mcp-muted-empty">此服务没有公布工具。</div>)}
                {tab === 'resources' && (currentCapabilities.resources.length ? currentCapabilities.resources.map((resource) => <article className="mcp-capability-card" key={resource.uri}><div><strong>{resource.name}</strong><code>{resource.uri}</code><p>{resource.description || resource.mimeType || '可读取的 MCP 资源'}</p></div><button className="mcp-small-button" onClick={() => void prepareResource(resource.uri)}>读取…</button></article>) : <div className="mcp-muted-empty">此服务没有公布资源。</div>)}
                {tab === 'prompts' && (currentCapabilities.prompts.length ? currentCapabilities.prompts.map((prompt) => <article className="mcp-prompt-card" key={prompt.name}><strong>{prompt.name}</strong><p>{prompt.description || '该提示模板没有提供说明。'}</p>{prompt.arguments.length > 0 && <small>参数：{prompt.arguments.map((argument) => argument.name + (argument.required ? ' *' : '')).join('、')}</small>}</article>) : <div className="mcp-muted-empty">此服务没有公布提示模板。</div>)}
                {tab === 'history' && (history.length ? history.map((record) => <article className="mcp-history-row" key={record.id}><i className={'mcp-history-status ' + record.status} /><span><strong>{record.target}</strong><small>{record.kind === 'tool' ? '工具调用' : '资源读取'} · {record.decision === 'approved' ? '已批准' : '已拒绝'} · {formatTime(record.createdAt)}</small></span><em>{record.status === 'succeeded' ? '完成' : record.status === 'failed' ? '失败' : '已取消'}</em></article>) : <div className="mcp-muted-empty">本次运行还没有审批记录。</div>)}
              </div>
              <div className="mcp-disclosure"><Icon name="lock" /><span>MCP 服务以当前账户权限运行。Cupbox 不会限制其文件、网络或命令能力；请只连接你信任的服务。</span></div>
            </> : <div className="mcp-disconnected-panel"><span className="mcp-large-plug"><Icon name="plug" /></span><h3>服务尚未连接</h3><p>连接时会启动上方显示的程序。Cupbox 不会启动配置中的服务，直到你点击“连接”并确认。</p><button className="mcp-primary-button" onClick={beginConnect}><Icon name="plug" />查看连接确认</button></div>}
          </> : <div className="mcp-muted-empty mcp-no-selection"><Icon name="plug" /><strong>选择或添加 MCP 服务</strong><span>服务连接状态和能力清单会显示在这里。</span></div>}
          {error && <div className="mcp-error-toast" role="alert">{error}<button onClick={() => setError('')} aria-label="关闭错误">×</button></div>}
          {result !== null && <div className="mcp-result-panel"><div><strong>操作结果</strong><button className="mcp-icon-button" onClick={() => setResult(null)} aria-label="关闭结果">×</button></div><pre>{typeof result === 'string' ? result : JSON.stringify(result, null, 2)}</pre></div>}
        </div>
      </div>

      {connectOpen && selected && <div className="mcp-modal-backdrop"><section className="mcp-modal" role="dialog" aria-modal="true" aria-labelledby="mcp-connect-title"><div className="mcp-modal-heading"><span className="mcp-warning-icon">!</span><div><div className="mcp-eyebrow">START LOCAL PROCESS</div><h2 id="mcp-connect-title">连接前请检查启动命令</h2></div></div><p>连接将启动此程序。它会以当前 Windows 账户权限访问本机、网络和文件。Cupbox 不会为 MCP 服务提供沙箱。</p><code className="mcp-command-block">{describeCommand(selected)}</code><div className="mcp-confirm-detail">{selected.cwd ? `工作目录：${selected.cwd}` : '工作目录：继承应用启动目录'}<br/>环境变量：{[...Object.keys(selected.env), ...selected.secretKeys].join(', ') || '无'}</div>{selected.secretKeys.map((key) => <label className="mcp-secret-input" key={key}>{key}<input type="password" autoComplete="off" value={secretValues[key] ?? ''} onChange={(event) => setSecretValues((current) => ({ ...current, [key]: event.target.value }))} placeholder="仅当前连接使用" /></label>)}<div className="mcp-modal-actions"><button className="mcp-secondary-button" onClick={() => busy ? void cancelConnect() : (setConnectOpen(false), setSecretValues({}))}>{busy ? '取消连接' : '取消'}</button><button className="mcp-primary-button" disabled={busy || selected.secretKeys.some((key) => !secretValues[key]?.trim())} onClick={() => void connect()}>{busy ? '正在连接…' : '启动并连接'}</button></div></section></div>}

      {toolDraft && <div className="mcp-modal-backdrop"><section className="mcp-modal" role="dialog" aria-modal="true" aria-labelledby="mcp-tool-args-title"><div className="mcp-eyebrow">TOOL ARGUMENTS</div><h2 id="mcp-tool-args-title">{toolDraft.tool.name} 的参数</h2><p>{toolDraft.tool.description || '填写该工具所需的 JSON 对象。下一步会先显示完整调用内容供你审批。'}</p><textarea className="mcp-json-editor" autoFocus value={toolDraft.text} onChange={(event) => setToolDraft({ ...toolDraft, text: event.target.value })} rows={12} spellCheck={false}/><div className="mcp-modal-actions"><button className="mcp-secondary-button" onClick={() => setToolDraft(null)}>取消</button><button className="mcp-primary-button" onClick={() => void prepareTool()}>查看并审批</button></div></section></div>}

      {pending && <div className="mcp-modal-backdrop"><section className="mcp-modal mcp-approval-modal" role="dialog" aria-modal="true" aria-labelledby="mcp-approval-title"><div className="mcp-modal-heading"><span className="mcp-warning-icon">?</span><div><div className="mcp-eyebrow">HUMAN APPROVAL REQUIRED</div><h2 id="mcp-approval-title">确认 MCP 操作</h2></div></div><p><strong>{pending.serviceName}</strong> 请求执行{pending.kind === 'tool' ? '工具调用' : '资源读取'}。</p><code className="mcp-command-block">{pending.target}</code><pre className="mcp-approval-preview">{JSON.stringify(pending.preview, null, 2)}</pre><div className="mcp-modal-actions"><button className="mcp-secondary-button" disabled={busy} onClick={() => void resolve(false)}>拒绝</button><button className="mcp-primary-button" disabled={busy} onClick={() => void resolve(true)}>{busy ? '正在执行…' : '批准并执行'}</button></div></section></div>}
    </section>
  )
}
