import { useEffect, useState } from 'react'
import { save } from '@tauri-apps/plugin-dialog'
import type { IndexSummary, SearchHit, SymbolHit } from '../data/localContext'
import { buildLocalIndex, deleteLocalIndex, deleteWorkspaceMemory, exportWorkspaceMemory, getLocalIndexExcludes, getLocalIndexSummary, getWorkspaceMemory, saveLocalIndexExcludes, saveWorkspaceMemory, searchLocalIndex, searchLocalSymbols } from '../services/localContextGateway'
import { Icon } from './Icon'
import './LocalContextWorkbench.css'

export function LocalContextWorkbench({ workspace, active }: { workspace: string | null; active: boolean }) {
  const [summary, setSummary] = useState<IndexSummary | null>(null)
  const [query, setQuery] = useState('')
  const [hits, setHits] = useState<SearchHit[]>([])
  const [symbols, setSymbols] = useState<SymbolHit[]>([])
  const [searchMode, setSearchMode] = useState<'text' | 'symbol'>('text')
  const [memory, setMemory] = useState('')
  const [excludesText, setExcludesText] = useState('')
  const [busy, setBusy] = useState(false)
  const [message, setMessage] = useState('')
  const [error, setError] = useState('')

  useEffect(() => {
    let mounted = true
    setSummary(null); setHits([]); setMemory(''); setMessage(''); setError('')
    if (!workspace) return () => { mounted = false }
    void Promise.all([getLocalIndexSummary(workspace), getWorkspaceMemory(workspace), getLocalIndexExcludes(workspace)]).then(([nextSummary, nextMemory, excludes]) => {
      if (!mounted) return
      setSummary(nextSummary); setMemory(nextMemory.content); setExcludesText(excludes.paths.join('\n'))
    }).catch((cause: unknown) => mounted && setError(cause instanceof Error ? cause.message : '无法载入本地索引'))
    return () => { mounted = false }
  }, [workspace])

  const build = async () => {
    if (!workspace) return
    setBusy(true); setError(''); setMessage('正在扫描允许的文本文件…')
    try { const next = await buildLocalIndex(workspace); setSummary(next); setHits([]); setSymbols([]); setMessage(`索引完成：${next.files.toLocaleString()} 个文件，${next.symbolCount.toLocaleString()} 个符号；本次重新读取 ${next.updatedFiles.toLocaleString()} 个文件。`) }
    catch (cause) { setMessage(''); setError(cause instanceof Error ? cause.message : '无法建立本地索引') }
    finally { setBusy(false) }
  }

  const search = async () => {
    if (!workspace || !query.trim()) return
    setBusy(true); setError(''); setMessage('')
    try { if (searchMode === 'symbol') setSymbols(await searchLocalSymbols(workspace, query.trim())); else setHits(await searchLocalIndex(workspace, query.trim())) }
    catch (cause) { setHits([]); setError(cause instanceof Error ? cause.message : '本地检索失败') }
    finally { setBusy(false) }
  }

  const saveMemory = async () => {
    if (!workspace) return
    setBusy(true); setError(''); setMessage('')
    try { await saveWorkspaceMemory(workspace, memory); setMessage('项目记忆已保存在本机。') }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法保存项目记忆') }
    finally { setBusy(false) }
  }

  const removeIndex = async () => {
    if (!workspace) return
    setBusy(true); setError('')
    try { await deleteLocalIndex(workspace); setSummary(null); setHits([]); setMessage('本地索引已删除。') }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法删除索引') }
    finally { setBusy(false) }
  }

  const removeMemory = async () => {
    if (!workspace) return
    setBusy(true); setError('')
    try { await deleteWorkspaceMemory(workspace); setMemory(''); setMessage('项目记忆已删除。') }
    catch (cause) { setError(cause instanceof Error ? cause.message : '无法删除项目记忆') }
    finally { setBusy(false) }
  }

  const saveExcludes = async () => {
    if (!workspace) return
    setBusy(true); setError(''); setMessage('')
    try {
      const next = await saveLocalIndexExcludes(workspace, excludesText.split(/\r?\n/))
      setExcludesText(next.paths.join('\n'))
      setMessage('排除规则已保存在本机。刷新索引后生效。')
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法保存排除规则') }
    finally { setBusy(false) }
  }

  const exportMemory = async () => {
    if (!workspace || !memory) return
    try {
      const destination = await save({ title: '导出项目记忆', defaultPath: 'Cupbox-Project-Memory.md', filters: [{ name: 'Markdown', extensions: ['md'] }, { name: '文本', extensions: ['txt'] }] })
      if (!destination) return
      setBusy(true); setError('')
      await exportWorkspaceMemory(memory, destination)
      setMessage('项目记忆已导出。')
    } catch (cause) { setError(cause instanceof Error ? cause.message : '无法导出项目记忆') }
    finally { setBusy(false) }
  }

  return <section className="local-context-workbench" aria-label="本地索引与记忆" style={{ display: active ? 'flex' : 'none' }}>
    <header className="agent-header"><div><div className="mcp-eyebrow">LOCAL CODE INDEX · PROJECT MEMORY</div><h1>索引与记忆</h1><p>建立仅保存在此设备的文本索引，并手动维护项目约定和背景信息。</p></div><span className="agent-live-pill"><i />{summary ? '本地索引可用' : '尚未建立索引'}</span></header>
    {!workspace ? <div className="agent-card local-context-empty">先打开本地工作区，再为项目建立隔离的本地索引与记忆。</div> : <div className="local-context-columns">
      <div className="local-context-main">
        <section className="agent-card"><div className="agent-card-heading"><div><strong>仓库文本索引</strong><small>{workspace}</small></div><span className="agent-scope-tag">不上传 · 跳过隐藏目录和构建目录</span></div>
          <div className="local-index-summary">{summary ? <><span>{summary.files.toLocaleString()} 个文件</span><span>{summary.symbolCount.toLocaleString()} 个代码符号</span><span>{formatBytes(summary.bytes)} 文本</span><span>更新于 {summary.indexedAt}</span></> : <span>建立索引后即可搜索代码符号、文本行与文件路径。</span>}</div>
          <div className="local-context-actions"><button className="agent-primary-button" disabled={busy} onClick={() => void build()}><Icon name="search" />{busy ? '处理中…' : summary ? '刷新索引' : '建立索引'}</button>{summary && <button className="agent-quiet-button" disabled={busy} onClick={() => void removeIndex()}>删除索引</button>}</div>
          <details className="local-index-excludes"><summary>自定义排除路径</summary><p>每行一个工作区相对路径，可写文件或目录；如 <code>fixtures/generated</code>。内置的隐藏目录和依赖目录仍会跳过。</p><textarea value={excludesText} onChange={(event) => setExcludesText(event.target.value)} rows={3} maxLength={51200} placeholder={'fixtures\nlarge-datasets\nsecrets/local.json'} disabled={busy} /><div className="local-context-actions"><span>{excludesText.split(/\r?\n/).filter((line) => line.trim()).length} 条</span><button className="agent-secondary-button" disabled={busy} onClick={() => void saveExcludes()}>保存排除规则</button></div></details>
          <div className="local-search-controls"><div className="local-search-mode"><button className={searchMode === 'text' ? 'active' : ''} onClick={() => setSearchMode('text')}>文本行</button><button className={searchMode === 'symbol' ? 'active' : ''} onClick={() => setSearchMode('symbol')}>代码符号</button></div><div className="local-search-row"><input value={query} onChange={(event) => setQuery(event.target.value)} onKeyDown={(event) => event.key === 'Enter' && void search()} placeholder={searchMode === 'symbol' ? '搜索函数、类型、模块名称' : '输入关键词或短语'} disabled={!summary || busy} /><button className="agent-secondary-button" disabled={!summary || !query.trim() || busy} onClick={() => void search()}>搜索</button></div></div>
          <div className="local-search-results">{searchMode === 'text' ? hits.map((hit, index) => <article key={`${hit.path}:${hit.line}:${index}`}><header><code>{hit.path}</code><span>第 {hit.line} 行</span></header><pre>{hit.snippet}</pre></article>) : symbols.map((hit) => <article key={`${hit.path}:${hit.line}:${hit.name}`}><header><code>{hit.path}</code><span>{hit.kind} · 第 {hit.line} 行</span></header><pre>{hit.name}</pre></article>)}{summary && query && (searchMode === 'text' ? hits.length === 0 : symbols.length === 0) && !busy && <div className="local-context-empty">没有匹配结果，或还未执行搜索。</div>}</div>
        </section>
        <section className="agent-card"><div className="agent-card-heading"><div><strong>项目记忆</strong><small>纯文本 Markdown · 仅由你编辑和保存</small></div><span className="agent-key-state"><Icon name="lock" />仅本机存储</span></div><textarea className="local-memory-editor" value={memory} onChange={(event) => setMemory(event.target.value)} maxLength={131072} rows={9} placeholder={'# 项目约定\n\n记录架构、模块路径、编码规范或验收要求。Agent 不会自动写入此处。'} /><div className="local-context-actions"><span>{new TextEncoder().encode(memory).length.toLocaleString()} / 131,072 字节</span><div><button className="agent-quiet-button" disabled={busy || !memory} onClick={() => void removeMemory()}>删除记忆</button><button className="agent-secondary-button" disabled={busy || !memory} onClick={() => void exportMemory()}>导出 Markdown</button><button className="agent-primary-button" disabled={busy} onClick={() => void saveMemory()}><Icon name="check" />保存记忆</button></div></div></section>
      </div>
      <aside className="agent-card local-index-policy"><strong>索引范围</strong><ul><li>UTF-8 文本文件，每个文件最多 512 KB</li><li>隐藏目录、符号链接、构建与依赖目录会跳过</li><li>自定义排除路径按工作区保存</li><li>最多 20,000 个文件与 24 MB 文本内容</li><li>Agent 可按需检索索引并读取项目记忆；仅相关片段进入已确认的模型上下文</li></ul></aside>
    </div>}
    {message && <div className="local-context-message" role="status">{message}</div>}{error && <div className="agent-error-toast" role="alert">{error}<button onClick={() => setError('')}>×</button></div>}
  </section>
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
}
