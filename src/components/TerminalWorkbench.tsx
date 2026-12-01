import { useState } from 'react'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { Icon } from './Icon'

type TerminalEntry = { command: string; output: string; when: string }

export function TerminalWorkbench({ workspace }: { workspace: string | null }) {
  const [collapsed, setCollapsed] = useState(false)
  const [command, setCommand] = useState('')
  const [approved, setApproved] = useState(false)
  const [busy, setBusy] = useState(false)
  const [entries, setEntries] = useState<TerminalEntry[]>([])
  const [error, setError] = useState('')
  const run = async () => {
    if (!workspace || !command.trim() || !approved || !isTauri()) return
    setBusy(true); setError('')
    try {
      const output = await invoke<string>('terminal_run_local', { workspace, command })
      setEntries((current) => [...current.slice(-19), { command, output, when: new Date().toLocaleTimeString() }])
      setCommand(''); setApproved(false)
    } catch (cause) { setError(cause instanceof Error ? cause.message : '本地命令执行失败') }
    finally { setBusy(false) }
  }
  return <section className={'terminal-panel' + (collapsed ? ' is-collapsed' : '')} aria-label="本地终端">
    <div className="terminal-heading"><div className="terminal-tabs"><span className="terminal-tab active"><Icon name="terminal" />本地命令</span><span className="terminal-cwd">{workspace ?? '未打开工作区'}</span></div><span className="terminal-note">PowerShell · 每条命令单独审批 · 最长 180 秒</span><button type="button" className="terminal-toggle" onClick={() => setCollapsed((value) => !value)} aria-label={collapsed ? '展开本地终端' : '收起本地终端'} aria-expanded={!collapsed}><Icon name="chevron" /></button></div>
    {!collapsed && <><div className="terminal-history" aria-live="polite">{entries.length === 0 ? <div className="terminal-empty">输入一条 PowerShell 命令；执行前会显示命令文本并要求确认。</div> : entries.map((entry, index) => <article key={`${entry.when}:${index}`}><div><span className="terminal-prompt">›</span><code>{entry.command}</code><time>{entry.when}</time></div><pre>{entry.output}</pre></article>)}</div>
    <form className="terminal-run-row" onSubmit={(event) => { event.preventDefault(); void run() }}><label htmlFor="local-terminal-command">命令</label><input id="local-terminal-command" value={command} maxLength={16384} disabled={!workspace || busy} onChange={(event) => { setCommand(event.target.value); setApproved(false) }} placeholder="例如：git status --short" /><label className="terminal-approve"><input type="checkbox" checked={approved} disabled={!workspace || busy || !command.trim()} onChange={(event) => setApproved(event.target.checked)} />批准</label><button type="submit" disabled={!workspace || busy || !approved}>{busy ? '运行中…' : '运行'}</button></form>
    {error && <div className="terminal-error" role="alert">{error}<button onClick={() => setError('')}>×</button></div>}</>}
  </section>
}
