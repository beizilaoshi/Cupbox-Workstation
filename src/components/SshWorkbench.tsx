import { useEffect, useState } from 'react'
import { open } from '@tauri-apps/plugin-dialog'
import type { SshConfig } from '../data/ssh'
import { checkSshConnection, configureSsh, downloadSshTransfer, getSshConfig, previewSshDownload, previewSshTransfer, runSshCommand, setSshPassword, startSshPreview, stopSshPreview, uploadSshTransfer } from '../services/sshGateway'
import { Icon } from './Icon'
import { ProjectTransferPanel } from './ProjectTransferPanel'
import { RemoteDownloadPanel } from './RemoteDownloadPanel'
import './E2bWorkbench.css'
import './SshWorkbench.css'

const blank: SshConfig = { host: '', username: '', port: 22, keyPath: '', remoteDirectory: '~', configured: false, hasPassword: false }

export function SshWorkbench({ active, workspace }: { active: boolean; workspace: string | null }) {
  const [config, setConfig] = useState<SshConfig>(blank)
  const [command, setCommand] = useState('pwd && uname -a')
  const [approved, setApproved] = useState(false)
  const [busy, setBusy] = useState(false)
  const [output, setOutput] = useState('')
  const [error, setError] = useState('')
  const [previewPort, setPreviewPort] = useState(3000)
  const [previewUrl, setPreviewUrl] = useState('')
  const [previewApproved, setPreviewApproved] = useState(false)
  const [password, setPassword] = useState('')

  useEffect(() => {
    let mounted = true
    void getSshConfig().then((next) => mounted && setConfig(next)).catch((cause: unknown) => mounted && setError(cause instanceof Error ? cause.message : '无法加载 SSH 设置'))
    return () => { mounted = false }
  }, [])

  const update = (values: Partial<SshConfig>) => setConfig((current) => ({ ...current, ...values }))
  const save = async () => {
    setBusy(true); setError('')
    try { setConfig(await configureSsh(config)) }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法保存 SSH 设置') }
    finally { setBusy(false) }
  }
  const connect = async () => {
    setBusy(true); setError(''); setOutput('正在检查 SSH 连接…')
    try {
      if (password) {
        await setSshPassword(password)
        setPassword('')
      }
      const saved = await configureSsh(config)
      setConfig(saved)
      const result = await checkSshConnection()
      setConfig(await getSshConfig())
      setOutput(result)
    } catch (cause) { setOutput(''); setError(cause instanceof Error ? cause.message : 'SSH 连接失败') }
    finally { setBusy(false) }
  }
  const savePassword = async () => {
    setBusy(true); setError('')
    try {
      if (!password) throw new Error('请输入 SSH 口令。')
      const hasPassword = await setSshPassword(password)
      setPassword('')
      setConfig((current) => ({ ...current, hasPassword }))
      setOutput('口令已保存在本次应用运行的内存中，未写入设置文件。')
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法设置 SSH 口令') }
    finally { setBusy(false) }
  }
  const clearPassword = async () => {
    setBusy(true); setError('')
    try {
      await setSshPassword('')
      setPassword('')
      setConfig((current) => ({ ...current, hasPassword: false }))
      setOutput('已清除本次运行中的 SSH 口令。')
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法清除 SSH 口令') }
    finally { setBusy(false) }
  }
  const chooseKey = async () => {
    const path = await open({ title: '选择 SSH 私钥', multiple: false, directory: false, filters: [{ name: 'SSH 私钥', extensions: ['*'] }] })
    if (typeof path === 'string') update({ keyPath: path })
  }
  const execute = async () => {
    if (!approved || !config.configured) return
    setBusy(true); setError(''); setOutput('正在远程执行…')
    try { setOutput(await runSshCommand(command)); setApproved(false) }
    catch (cause) { setOutput(''); setError(cause instanceof Error ? cause.message : 'SSH 命令执行失败') }
    finally { setBusy(false) }
  }

  const openPreview = async () => {
    if (!previewApproved) return
    setBusy(true); setError('')
    try { setPreviewUrl(await startSshPreview(previewPort)); setPreviewApproved(false) }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法启动 SSH 端口预览') }
    finally { setBusy(false) }
  }

  const closePreview = async () => {
    setBusy(true); setError('')
    try { await stopSshPreview(); setPreviewUrl('') }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法停止 SSH 端口预览') }
    finally { setBusy(false) }
  }

  return <section className="e2b-workbench" aria-label="SSH 远程执行" style={{ display: active ? 'flex' : 'none' }}>
    <header className="agent-header"><div><div className="mcp-eyebrow">REMOTE EXECUTION · OPENSSH</div><h1>SSH 远程</h1><p>连接你自己的服务器。文件不会自动上传；每条远程命令都要单独确认。</p></div><span className={'agent-live-pill' + (config.configured ? ' running' : '')}><i />{config.configured ? `${config.username}@${config.host}` : '未配置'}</span></header>
    <div className="e2b-columns">
      <div className="e2b-main-column">
        <section className="agent-card"><div className="agent-card-heading"><div><strong>服务器连接</strong><small>调用本机系统 OpenSSH；主机密钥必须已在 known_hosts 中受信</small></div><span className="agent-key-state"><Icon name="lock" />密钥不上传</span></div>
          <div className="e2b-config-grid ssh-config-grid">
            <label>主机名或 SSH 别名<input value={config.host} onChange={(event) => update({ host: event.target.value })} placeholder="dev.example.com" autoComplete="off" /></label>
            <label>用户名<input value={config.username} onChange={(event) => update({ username: event.target.value })} placeholder="ubuntu" autoComplete="off" /></label>
            <label>端口<input type="number" min={1} max={65535} value={config.port} onChange={(event) => update({ port: Number(event.target.value) })} /></label>
            <label>远程工作目录<input value={config.remoteDirectory} onChange={(event) => update({ remoteDirectory: event.target.value })} placeholder="~ 或 /srv/project" /></label>
            <label className="ssh-key-field">私钥文件（可选，留空使用 SSH agent）<span className="ssh-key-row"><input value={config.keyPath} readOnly placeholder="未选择；OpenSSH 可使用默认密钥或 ssh-agent" /><button className="agent-secondary-button" onClick={() => void chooseKey()}>选择文件</button><button className="agent-quiet-button" disabled={!config.keyPath} onClick={() => update({ keyPath: '' })}>清除</button></span></label>
            <label className="ssh-key-field">SSH 口令（仅本次运行）<span className="ssh-key-row"><input type="password" autoComplete="new-password" value={password} onChange={(event) => setPassword(event.target.value)} placeholder={config.hasPassword ? '口令已在当前运行中设置；留空保持' : '输入密码认证口令，不会保存到磁盘'} /><button className="agent-secondary-button" disabled={busy || !password} onClick={() => void savePassword()}>仅存内存</button><button className="agent-quiet-button" disabled={busy || !config.hasPassword} onClick={() => void clearPassword()}>清除口令</button></span></label>
          </div>
          <div className="e2b-actions"><span>仅保存主机、用户名、端口、目录和本机私钥路径。</span><div><button className="agent-secondary-button" disabled={busy || !config.host || !config.username} onClick={() => void connect()}>{busy ? '连接中…' : '保存并检查连接'}</button><button className="agent-primary-button" disabled={busy} onClick={() => void save()}>保存设置</button></div></div>
        </section>
        <section className="agent-card e2b-command-card"><div className="agent-card-heading"><div><strong>远程命令</strong><small>在 {config.host || '远程主机'} 的 {config.remoteDirectory || '~'} 目录执行，最长 180 秒</small></div></div>
          <label>命令<textarea value={command} onChange={(event) => { setCommand(event.target.value); setApproved(false) }} rows={4} maxLength={16384} placeholder="例如：git status --short" disabled={!config.configured} /></label>
          <label className="e2b-approval"><input type="checkbox" checked={approved} onChange={(event) => setApproved(event.target.checked)} disabled={!config.configured || busy} /><span>我已检查并批准在该远程主机执行此命令。</span></label>
          <div className="e2b-actions"><span>SSH 会用远程 shell 解释命令文本。</span><button className="agent-primary-button" disabled={!config.configured || !approved || !command.trim() || busy} onClick={() => void execute()}><Icon name="terminal" />运行远程命令</button></div>
          {output && <pre className="e2b-output">{output}</pre>}
        </section>
        {config.configured && <><ProjectTransferPanel workspace={workspace} destination={config.remoteDirectory} destinationLabel={config.remoteDirectory} preview={previewSshTransfer} upload={uploadSshTransfer} /><RemoteDownloadPanel workspace={workspace} remoteDirectory={config.remoteDirectory} label="SSH" preview={previewSshDownload} download={downloadSshTransfer} /></>}
        {config.configured && <section className="agent-card e2b-preview-card"><div className="agent-card-heading"><div><strong>SSH 端口预览</strong><small>通过 SSH 本地转发连接远程主机的 127.0.0.1 端口；本机预览地址仅监听回环接口。</small></div></div><div className="e2b-preview-controls"><label>远程端口<input type="number" min={1024} max={65535} value={previewPort} onChange={(event) => { setPreviewPort(Number(event.target.value)); setPreviewApproved(false) }} /></label><label className="e2b-approval"><input type="checkbox" checked={previewApproved} onChange={(event) => setPreviewApproved(event.target.checked)} disabled={busy} /><span>我确认此远程端口提供的应用内容可在本机访问，并批准建立 SSH 转发。</span></label><button className="agent-primary-button" disabled={busy || !previewApproved || previewPort < 1024 || previewPort > 65535} onClick={() => void openPreview()}>{previewUrl ? '重启预览' : '开启预览'}</button>{previewUrl && <button className="agent-secondary-button" disabled={busy} onClick={() => void closePreview()}>停止预览</button>}</div>{previewUrl && <><div className="e2b-preview-link"><a href={previewUrl} target="_blank" rel="noreferrer">在浏览器打开 SSH 转发预览</a><code>{previewUrl}</code></div><iframe className="e2b-preview-frame" src={previewUrl} title="SSH 远程应用预览" sandbox="allow-scripts allow-forms allow-same-origin" referrerPolicy="no-referrer" /></>}</section>}
        <div className="e2b-privacy-note"><Icon name="lock" /><span>连接强制校验本机 known_hosts；未知或变更指纹会拒绝连接，不会自动信任。口令只保存在当前应用运行内存，重启后需重新输入；Cupbox 不会把口令写入配置或任务记录。</span></div>
      </div>
      <aside className="e2b-side-card"><strong>连接边界</strong><ul><li>登录：本机 OpenSSH 密钥、ssh-agent 或内存口令</li><li>主机校验：本机 known_hosts，严格匹配</li><li>本机配置：服务器参数与私钥路径</li><li>命令：每次勾选确认后执行</li><li>输出：每路最多保留 512 KiB</li></ul><p>连接检查只运行远程 true。Cupbox 不同步项目文件，也不保存密码或私钥。</p></aside>
    </div>
    {error && <div className="agent-error-toast" role="alert">{error}<button onClick={() => setError('')}>×</button></div>}
  </section>
}
