import { useMemo, useRef, useState } from 'react'
import type { PointerEvent as ReactPointerEvent } from 'react'
import type { TaskNode, TaskNodeState } from '../data/taskGraph'

type PositionedNode = { node: TaskNode; x: number; y: number; dependents: number }
type Point = { x: number; y: number }
type DragState = { id: string; pointerX: number; pointerY: number; x: number; y: number; currentX: number; currentY: number; moved: boolean }

const statusLabel: Record<TaskNodeState, string> = {
  todo: '待整理', ready: '可开始', blocked: '受阻', running: '运行中',
  failed: '失败', review: '待审阅', done: '已完成',
}
const cardWidth = 226
const cardHeight = 88
const columnGap = 276
const rowGap = 116

function layoutNodes(nodes: TaskNode[], preview: Record<string, Point>) {
  const byId = new Map(nodes.map((node) => [node.id, node]))
  const depths = new Map<string, number>()
  const depthOf = (id: string, visiting = new Set<string>()): number => {
    const cached = depths.get(id)
    if (cached !== undefined) return cached
    if (visiting.has(id)) return 0
    const node = byId.get(id)
    if (!node) return 0
    const nextVisiting = new Set(visiting).add(id)
    const dependencies = node.dependsOn.filter((dependency) => byId.has(dependency))
    const depth = dependencies.length ? Math.max(...dependencies.map((dependency) => depthOf(dependency, nextVisiting))) + 1 : 0
    depths.set(id, depth)
    return depth
  }

  nodes.forEach((node) => depthOf(node.id))
  const rows = new Map<number, number>()
  const dependents = new Map<string, number>()
  nodes.forEach((node) => node.dependsOn.forEach((dependency) => dependents.set(dependency, (dependents.get(dependency) ?? 0) + 1)))
  const positioned: PositionedNode[] = nodes.map((node) => {
    const depth = depths.get(node.id) ?? 0
    const row = rows.get(depth) ?? 0
    rows.set(depth, row + 1)
    return {
      node,
      x: preview[node.id]?.x ?? node.canvasX ?? 32 + depth * columnGap,
      y: preview[node.id]?.y ?? node.canvasY ?? 28 + row * rowGap,
      dependents: dependents.get(node.id) ?? 0,
    }
  })
  const width = Math.max(320, 64 + Math.max(0, ...positioned.map((item) => item.x)) + cardWidth + 32)
  const height = Math.max(170, 56 + Math.max(0, ...positioned.map((item) => item.y)) + cardHeight + 28)
  return { positioned, byId: new Map(positioned.map((item) => [item.node.id, item])), width, height }
}

export function TaskDagCanvas({
  nodes,
  onSelect,
  onMove,
  onConnect,
  onResetLayout,
}: {
  nodes: TaskNode[]
  onSelect: (id: string) => void
  onMove: (id: string, point: Point) => void
  onConnect: (prerequisiteId: string, dependentId: string) => boolean
  onResetLayout: () => void
}) {
  const [dragPreview, setDragPreview] = useState<Record<string, Point>>({})
  const [zoom, setZoom] = useState(1)
  const [connectMode, setConnectMode] = useState(false)
  const [connectSource, setConnectSource] = useState<string | null>(null)
  const dragRef = useRef<DragState | null>(null)
  const suppressClick = useRef(false)
  const layout = useMemo(() => layoutNodes(nodes, dragPreview), [nodes, dragPreview])
  const scaledWidth = layout.width * zoom
  const scaledHeight = layout.height * zoom

  const selectNode = (id: string) => {
    if (suppressClick.current) { suppressClick.current = false; return }
    if (!connectMode) { onSelect(id); return }
    if (!connectSource) { setConnectSource(id); return }
    if (connectSource === id) { setConnectSource(null); return }
    if (onConnect(connectSource, id)) setConnectSource(null)
  }

  const startDrag = (event: ReactPointerEvent<HTMLButtonElement>, positioned: PositionedNode) => {
    if (connectMode || event.button !== 0) return
    event.preventDefault()
    event.currentTarget.setPointerCapture(event.pointerId)
    dragRef.current = { id: positioned.node.id, pointerX: event.clientX, pointerY: event.clientY, x: positioned.x, y: positioned.y, currentX: positioned.x, currentY: positioned.y, moved: false }
  }

  const moveDrag = (event: ReactPointerEvent<HTMLButtonElement>) => {
    const drag = dragRef.current
    if (!drag) return
    const dx = (event.clientX - drag.pointerX) / zoom
    const dy = (event.clientY - drag.pointerY) / zoom
    if (Math.abs(dx) + Math.abs(dy) > 3) drag.moved = true
    if (!drag.moved) return
    drag.currentX = Math.max(0, Math.min(10000, drag.x + dx))
    drag.currentY = Math.max(0, Math.min(10000, drag.y + dy))
    setDragPreview((current) => ({ ...current, [drag.id]: { x: drag.currentX, y: drag.currentY } }))
  }

  const endDrag = () => {
    const drag = dragRef.current
    if (!drag) return
    if (drag.moved) {
      onMove(drag.id, { x: drag.currentX, y: drag.currentY })
      suppressClick.current = true
    }
    dragRef.current = null
    setDragPreview({})
  }

  const leaveConnectMode = () => { setConnectMode(false); setConnectSource(null) }

  return <section className="task-dag-canvas-section" aria-label="任务依赖画布">
    <div className="task-dag-canvas-heading">
      <div><strong>多 Agent 任务画布</strong><span>{connectMode ? connectSource ? `已选前置任务“${nodes.find((node) => node.id === connectSource)?.title ?? ''}”，再点一个任务建立依赖` : '先点前置任务，再点后续任务；方向为前置 → 后续' : '拖动节点整理布局；依赖变化会同步更新调度状态'}</span></div>
      <div className="task-dag-toolbar">
        <button type="button" className={connectMode ? 'active' : ''} onClick={() => connectMode ? leaveConnectMode() : setConnectMode(true)}>{connectMode ? '取消连线' : '连依赖'}</button>
        <button type="button" aria-label="缩小画布" onClick={() => setZoom((value) => Math.max(.55, Math.round((value - .1) * 100) / 100))}>−</button>
        <span>{Math.round(zoom * 100)}%</span>
        <button type="button" aria-label="放大画布" onClick={() => setZoom((value) => Math.min(1.5, Math.round((value + .1) * 100) / 100))}>＋</button>
        <button type="button" onClick={() => { setZoom(1); setDragPreview({}); leaveConnectMode(); onResetLayout() }}>重置布局</button>
      </div>
    </div>
    <div className="task-dag-canvas-legend"><span className="task-dag-legend-ready">可开始</span><span className="task-dag-legend-running">运行中</span><span className="task-dag-legend-review">待审阅</span><span>滚轮/滚动条浏览，拖拽节点</span></div>
    <div className="task-dag-canvas-scroll" role="region" aria-label="可滚动的多 Agent 任务画布" tabIndex={0}>
      <div className="task-dag-canvas-zoom-frame" style={{ width: scaledWidth, height: scaledHeight }}>
        <div className="task-dag-canvas" style={{ width: layout.width, height: layout.height, transform: `scale(${zoom})` }}>
          <svg className="task-dag-edges" width={layout.width} height={layout.height} aria-hidden="true">
            <defs><marker id="task-dag-arrow" markerWidth="8" markerHeight="8" refX="6" refY="4" orient="auto" markerUnits="strokeWidth"><path d="M0,0 L8,4 L0,8 z" /></marker></defs>
            {nodes.flatMap((node) => node.dependsOn.map((dependency) => {
              const from = layout.byId.get(dependency)
              const to = layout.byId.get(node.id)
              if (!from || !to) return null
              const startX = from.x + cardWidth
              const startY = from.y + 44
              const endX = to.x - 8
              const endY = to.y + 44
              const bendX = Math.max(startX + 18, (startX + endX) / 2)
              return <path key={`${dependency}-${node.id}`} d={`M ${startX} ${startY} C ${bendX} ${startY}, ${bendX} ${endY}, ${endX} ${endY}`} />
            }))}
          </svg>
          {layout.positioned.map((positioned) => {
            const { node, x, y, dependents } = positioned
            const isSource = connectSource === node.id
            return <button type="button" key={node.id} className={`task-dag-card task-dag-card-${node.state}${connectMode ? ' connect-mode' : ''}${isSource ? ' connect-source' : ''}`} style={{ left: x, top: y }} onPointerDown={(event) => startDrag(event, positioned)} onPointerMove={moveDrag} onPointerUp={endDrag} onPointerCancel={endDrag} onClick={() => selectNode(node.id)} aria-label={`${node.title}，${statusLabel[node.state]}，${node.dependsOn.length} 项依赖，${dependents} 个后续任务`}>
              <span className="task-dag-card-status"><i />{statusLabel[node.state]}</span>
              <strong>{node.title || '未命名任务'}</strong>
              <small>{node.dependsOn.length ? `${node.dependsOn.length} 项前置依赖` : '无前置依赖'} · {dependents ? `${dependents} 个后续任务` : '末端任务'}</small>
              {node.branch && <code>{node.branch}</code>}
            </button>
          })}
        </div>
      </div>
    </div>
  </section>
}
