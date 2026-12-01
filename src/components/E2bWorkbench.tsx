import { useEffect, useState } from 'react'
import type { E2bConfig, E2bSandbox } from '../data/e2b'
import { clearE2bKey, configureE2b, connectE2bSandbox, createE2bSandbox, downloadE2bTransfer, getE2bConfig, killE2bSandbox, previewE2bDownload, previewE2bTransfer, runE2bCommand, startE2bPreview, stopE2bPreview, uploadE2bTransfer } from '../services/e2bGateway'
import { Icon } from './Icon'
import { ProjectTransferPanel } from './ProjectTransferPanel'
import { RemoteDownloadPanel } from './RemoteDownloadPanel'
import './E2bWorkbench.css'

export function E2bWorkbench({ active, workspace }: { active: boolean; workspace: string | null }) {
  const [config, setConfig] = useState<E2bConfig | null>(null)
  const [templateId, setTemplateId] = useState('base')
  const [timeoutSeconds, setTimeoutSeconds] = useState(1800)
  const [apiKey, setApiKey] = useState('')
  const [command, setCommand] = useState('pwd && ls -la')
  const [cwd, setCwd] = useState('/home/user')
  const [sandbox, setSandbox] = useState<E2bSandbox | null>(null)
  const [output, setOutput] = useState('')
  const [approved, setApproved] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [previewPort, setPreviewPort] = useState(3000)
  const [previewUrl, setPreviewUrl] = useState('')
  const [previewApproved, setPreviewApproved] = useState(false)

  useEffect(() => {
    let mounted = true
    void getE2bConfig().then((next) => {
      if (!mounted) return
      setConfig(next)
      setTemplateId(next.templateId || 'base')
      setTimeoutSeconds(next.timeoutSeconds || 1800)
    }).catch((cause: unknown) => mounted && setError(cause instanceof Error ? cause.message : '无法加载 E2B 设置'))
    return () => { mounted = false }
  }, [])

  const save = async () => {
    setBusy(true); setError('')
    try { const next = await configureE2b(templateId.trim(), timeoutSeconds, apiKey); setConfig(next); setApiKey('') }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法保存 E2B 设置') }
    finally { setBusy(false) }
  }

  const create = async () => {
    setBusy(true); setError(''); setOutput('')
    try { const next = await createE2bSandbox(); setSandbox(next); setConfig((current) => current ? { ...current, sandboxId: next.sandboxId } : current) }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法创建 E2B 沙箱') }
    finally { setBusy(false) }
  }

  const reconnect = async () => {
    setBusy(true); setError(''); setOutput('正在恢复 E2B 沙箱…')
    try { const next = await connectE2bSandbox(); setSandbox(next); setConfig((current) => current ? { ...current, sandboxId: next.sandboxId } : current); setOutput('沙箱已恢复连接。') }
    catch (cause) { setOutput(''); setError(cause instanceof Error ? cause.message : '无法恢复 E2B 沙箱') }
    finally { setBusy(false) }
  }

  const execute = async () => {
    if (!approved) return
    setBusy(true); setError(''); setOutput('正在远程执行…')
    try { setOutput(await runE2bCommand(command, cwd)); setApproved(false) }
    catch (cause) { setOutput(''); setError(cause instanceof Error ? cause.message : '远程命令执行失败') }
    finally { setBusy(false) }
  }

  const shutdown = async () => {
    setBusy(true); setError('')
    try { await killE2bSandbox(); setSandbox(null); setPreviewUrl(''); setPreviewApproved(false); setConfig((current) => current ? { ...current, sandboxId: null } : current); setOutput('沙箱已关闭。') }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法关闭沙箱') }
    finally { setBusy(false) }
  }

  const openPreview = async () => {
    if (!previewApproved) return
    setBusy(true); setError('')
    try { setPreviewUrl(await startE2bPreview(previewPort)); setPreviewApproved(false) }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法启动 E2B 端口预览') }
    finally { setBusy(false) }
  }

  const closePreview = async () => {
    setBusy(true); setError('')
    try { await stopE2bPreview(); setPreviewUrl('') }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法停止端口预览') }
    finally { setBusy(false) }
  }

  const clearKey = async () => {
    setBusy(true); setError('')
    try { await clearE2bKey(); setConfig((current) => current ? { ...current, hasKey: false, connected: false, sandboxId: null } : current); setSandbox(null) }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法清除 E2B key') }
    finally { setBusy(false) }
  }

  return <section className="e2b-workbench" aria-label="E2B 云沙箱" style={{ display: active ? 'flex' : 'none' }}>
    <header className="agent-header"><div><div className="mcp-eyebrow">REMOTE SANDBOX · E2B</div><h1>E2B 云沙箱</h1><p>远程 Linux 沙箱由 E2B 托管。项目文件仅在查看清单并批准后传输。</p></div><span className={'agent-live-pill' + (sandbox ? ' running' : '')}><i />{sandbox ? '远程沙箱运行中' : '未启动'}</span></header>
    <div className="e2b-columns">
      <div className="e2b-main-column">
        <section className="agent-card"><div className="agent-card-heading"><div><strong>E2B 连接</strong><small>API key 仅保存在本次应用运行内存</small></div>{config?.hasKey && <span className="agent-key-state"><Icon name="lock" />密钥已载入</span>}</div>
          <div className="e2b-config-grid"><label>模板 ID<input value={templateId} onChange={(event) => setTemplateId(event.target.value)} placeholder="base 或自定义模板 ID" /></label><label>运行上限（秒）<input type="number" min={60} max={86400} step={60} value={timeoutSeconds} onChange={(event) => setTimeoutSeconds(Number(event.target.value))} /></label><label className="e2b-key-field">E2B API key<input type="password" value={apiKey} onChange={(event) => setApiKey(event.target.value)} placeholder={config?.hasKey ? '已在当前运行中设置；留空保持' : '从 E2B 控制台获取'} autoComplete="new-password" /></label></div>
          <div className="e2b-actions"><span>保存模板、时长和沙箱 ID；API key 与访问令牌仅存内存。</span><div><button className="agent-quiet-button" disabled={!config?.hasKey || busy || Boolean(config?.sandboxId)} onClick={() => void clearKey()}>清除密钥</button><button className="agent-secondary-button" disabled={busy} onClick={() => void save()}>保存设置</button></div></div>
        </section>
        <section className="agent-card e2b-sandbox-card"><div className="agent-card-heading"><div><strong>沙箱生命周期</strong><small>创建时默认禁用沙箱出网和公开流量</small></div><span className="agent-scope-tag">{sandbox?.timeoutSeconds ?? timeoutSeconds} 秒上限</span></div>
          {sandbox ? <div className="e2b-active-sandbox"><div><small>Sandbox ID</small><code>{sandbox.sandboxId}</code></div><div><small>模板</small><code>{sandbox.templateId}</code></div>{sandbox.domain && <div><small>域名</small><code>{sandbox.domain}</code></div>}<button className="agent-danger-button" disabled={busy} onClick={() => void shutdown()}>关闭沙箱</button></div> : config?.sandboxId ? <div className="e2b-create-row"><p>本机记录了此前的沙箱 {config.sandboxId}。重新连接会恢复访问令牌；远端沙箱可能仍在计费。</p><div className="e2b-actions"><button className="agent-danger-button" disabled={busy || !config.hasKey} onClick={() => void shutdown()}>关闭记录的沙箱</button><button className="agent-primary-button" disabled={busy || !config.hasKey} onClick={() => void reconnect()}>{busy ? '处理中…' : '重新连接'}</button></div></div> : <div className="e2b-create-row"><p>创建会启动 E2B 云资源并按其账户规则计费。首次只建立空白沙箱，不会上传本地项目。</p><button className="agent-primary-button" disabled={busy || !config?.hasKey || !templateId.trim()} onClick={() => void create()}><Icon name="spark" />{busy ? '处理中…' : '创建云沙箱'}</button></div>}
        </section>
        <section className="agent-card e2b-command-card"><div className="agent-card-heading"><div><strong>远程命令</strong><small>命令在 E2B Linux 环境中执行，与本地命令隔离</small></div></div>
          <label>工作目录<input value={cwd} onChange={(event) => setCwd(event.target.value)} placeholder="/home/user" disabled={!sandbox} /></label><label>命令<textarea value={command} onChange={(event) => { setCommand(event.target.value); setApproved(false) }} rows={3} maxLength={16384} placeholder="例如：python3 --version" disabled={!sandbox} /></label>
          <label className="e2b-approval"><input type="checkbox" checked={approved} onChange={(event) => setApproved(event.target.checked)} disabled={!sandbox || busy} /><span>我已检查并批准在远程沙箱执行上述命令。</span></label>
          <div className="e2b-actions"><span>本次操作只发送命令文本和工作目录。</span><button className="agent-primary-button" disabled={!sandbox || !approved || !command.trim() || busy} onClick={() => void execute()}><Icon name="terminal" />运行远程命令</button></div>
          {output && <pre className="e2b-output">{output}</pre>}
        </section>
        {sandbox && <><label className="e2b-transfer-destination">沙箱项目目录<input value={cwd} onChange={(event) => setCwd(event.target.value)} /></label><ProjectTransferPanel workspace={workspace} destination={cwd} destinationLabel={cwd} preview={previewE2bTransfer} upload={uploadE2bTransfer} /><RemoteDownloadPanel workspace={workspace} remoteDirectory={cwd} label="E2B" preview={previewE2bDownload} download={downloadE2bTransfer} /></>}
        {sandbox && <section className="agent-card e2b-preview-card"><div className="agent-card-heading"><div><strong>远程应用预览</strong><small>HTTP 与 WebSocket 代理仅绑定本机回环地址；HMR 客户端路径需带预览链接中的随机前缀。</small></div></div><div className="e2b-preview-controls"><label>沙箱端口<input type="number" min={1024} max={65535} value={previewPort} onChange={(event) => { setPreviewPort(Number(event.target.value)); setPreviewApproved(false) }} /></label><label className="e2b-approval"><input type="checkbox" checked={previewApproved} onChange={(event) => setPreviewApproved(event.target.checked)} disabled={busy} /><span>我确认此端口可能包含可访问的应用数据，并批准通过 E2B 网关预览。</span></label><button className="agent-primary-button" disabled={busy || !previewApproved || previewPort < 1024 || previewPort > 65535} onClick={() => void openPreview()}>{previewUrl ? '重启预览' : '开启预览'}</button>{previewUrl && <button className="agent-secondary-button" disabled={busy} onClick={() => void closePreview()}>停止预览</button>}</div>{previewUrl && <><div className="e2b-preview-link"><a href={previewUrl} target="_blank" rel="noreferrer">在浏览器打开本机代理预览</a><code>{previewUrl}</code></div><iframe className="e2b-preview-frame" src={previewUrl} title="E2B 沙箱应用预览" sandbox="allow-scripts allow-forms allow-same-origin" referrerPolicy="no-referrer" /></>}</section>}
        <div className="e2b-privacy-note"><Icon name="lock" /><span>关闭应用会清除本机保存的 E2B 沙箱访问令牌，但保留沙箱 ID；重新输入 API key 后可恢复连接。远端资源会持续到关闭或到期。预览支持 HTTP 与 WebSocket：请求体最多 2 MiB、响应体最多 8 MiB；WebSocket 单帧最多 2 MiB、单条消息最多 8 MiB。HMR 客户端必须通过预览链接中的随机路径前缀连接；Cupbox 不会改写任意 HMR 路径。</span></div>
      </div>
      <aside className="e2b-side-card"><strong>当前连接边界</strong><ul><li>本地保存：模板 ID、运行时长、沙箱 ID</li><li>内存保存：E2B API key、沙箱访问令牌</li><li>初始网络：出网关闭、公开访问关闭</li><li>代码传输：清单审阅后逐文件批准</li></ul><p>沙箱运行期间可能按 E2B 账户计划计费；运行到期后行为由沙箱生命周期设置决定。</p></aside>
    </div>
    {error && <div className="agent-error-toast" role="alert">{error}<button onClick={() => setError('')}>×</button></div>}
  </section>
}
