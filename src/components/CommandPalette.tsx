import { useEffect, useMemo, useRef, useState } from 'react'
import type { KeyboardEvent as ReactKeyboardEvent } from 'react'
import type { CommandItem } from '../data/commands'
import { Icon } from './Icon'

type CommandPaletteProps = {
  open: boolean
  items: CommandItem[]
  onClose: () => void
  onSelect: (item: CommandItem) => void
}

export function CommandPalette({ open, items, onClose, onSelect }: CommandPaletteProps) {
  const [query, setQuery] = useState('')
  const [activeIndex, setActiveIndex] = useState(0)
  const inputRef = useRef<HTMLInputElement>(null)
  const dialogRef = useRef<HTMLElement>(null)

  const filteredItems = useMemo(() => {
    const normalizedQuery = query.trim().toLocaleLowerCase()
    if (!normalizedQuery) return items
    return items.filter((item) => [item.label, item.description, item.group, ...item.keywords].join(' ').toLocaleLowerCase().includes(normalizedQuery))
  }, [items, query])

  useEffect(() => {
    if (!open) return
    setQuery('')
    setActiveIndex(0)
    const frame = window.requestAnimationFrame(() => inputRef.current?.focus())
    return () => window.cancelAnimationFrame(frame)
  }, [open])

  useEffect(() => {
    const activeItem = filteredItems[activeIndex]
    if (open && activeItem) {
      document.getElementById('command-' + activeItem.id)?.scrollIntoView({ block: 'nearest' })
    }
  }, [activeIndex, filteredItems, open])

  if (!open) return null

  const handleKeyDown = (event: ReactKeyboardEvent<HTMLElement>) => {
    if (event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) return
    if (event.key === 'Escape') {
      event.preventDefault()
      onClose()
      return
    }
    if (event.key === 'ArrowDown') {
      event.preventDefault()
      setActiveIndex((index) => filteredItems.length ? (index + 1) % filteredItems.length : 0)
      return
    }
    if (event.key === 'ArrowUp') {
      event.preventDefault()
      setActiveIndex((index) => filteredItems.length ? (index - 1 + filteredItems.length) % filteredItems.length : 0)
      return
    }
    if (event.key === 'Enter' && filteredItems[activeIndex]) {
      event.preventDefault()
      onSelect(filteredItems[activeIndex])
      return
    }
    if (event.key !== 'Tab') return
    const focusable = dialogRef.current?.querySelectorAll<HTMLElement>('input:not([disabled]), button:not([disabled])')
    if (!focusable?.length) return
    const first = focusable[0]
    const last = focusable[focusable.length - 1]
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault()
      last.focus()
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault()
      first.focus()
    }
  }

  if (!open) return null

  const groupedItems = filteredItems.reduce<Array<{ group: string; items: Array<{ item: CommandItem; index: number }> }>>((groups, item, index) => {
    const current = groups[groups.length - 1]
    if (current?.group === item.group) current.items.push({ item, index })
    else groups.push({ group: item.group, items: [{ item, index }] })
    return groups
  }, [])

  return (
    <div className="command-backdrop" onMouseDown={(event) => { if (event.target === event.currentTarget) onClose() }}>
      <section ref={dialogRef} className="command-dialog" role="dialog" aria-modal="true" aria-label="命令面板" onKeyDown={handleKeyDown}>
        <div className="command-search-row"><Icon name="search" /><input ref={inputRef} className="command-search" value={query} onChange={(event) => { setQuery(event.target.value); setActiveIndex(0) }} placeholder="搜索命令或操作…" aria-label="搜索命令" aria-controls="command-results" aria-activedescendant={filteredItems[activeIndex] ? 'command-' + filteredItems[activeIndex].id : undefined} /><kbd>ESC</kbd></div>
        <div className="command-list" id="command-results" role="listbox" aria-label="命令结果">
          {groupedItems.length ? groupedItems.map(({ group, items: groupItems }) => <div className="command-group" key={group}>
            <div className="command-group-label">{group}</div>
            {groupItems.map(({ item, index }) => <button type="button" key={item.id} id={'command-' + item.id} className={'command-row' + (index === activeIndex ? ' selected' : '')} role="option" aria-selected={index === activeIndex} onMouseEnter={() => setActiveIndex(index)} onClick={() => onSelect(item)}><span className="command-row-icon"><Icon name={item.icon} /></span><span className="command-row-copy"><strong>{item.label}</strong><span>{item.description}</span></span><Icon name="chevron" /></button>)}
          </div>) : <div className="command-empty">没有找到匹配的命令</div>}
        </div>
        <footer className="command-footer"><span><kbd>↑</kbd><kbd>↓</kbd> 导航</span><span><kbd>↵</kbd> 选择</span><span><kbd>ESC</kbd> 关闭</span></footer>
      </section>
    </div>
  )
}
