import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  AlertTriangle,
  Building2,
  Columns2,
  Loader2,
  Maximize2,
  Network,
  X,
  ZoomIn,
  ZoomOut,
} from 'lucide-react';
import { api } from '../../api/client';
import type {
  MoneyGraphEdge,
  MoneyGraphNode,
  MoneyGraphResponse,
  NavTarget,
} from '../../types/api';
import { formatYen, truncateText } from '../../utils/format';

interface MoneyCallGraphProps {
  projectId: string;
  fiscalYear: number | null;
  highlightBlockId?: string | null;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}

interface PositionedNode {
  node: MoneyGraphNode;
  x: number;
  y: number;
  w: number;
  h: number;
  cx: number;
  cy: number;
}

const NODE_W = 248;
const NODE_H = 74;
const COL_GAP = 108;
const ROW_GAP = 16;
const PAD_X = 40;
const PAD_Y = 48;

function getNodeColors(node: MoneyGraphNode): {
  stroke: string;
  stripe: string;
  badgeBg: string;
  badgeColor: string;
  badgeLabel: string;
} {
  if (node.kind === 'ministry') {
    return {
      stroke: 'var(--accent-primary)',
      stripe: 'var(--accent-primary)',
      badgeBg: 'var(--accent-ref-bg)',
      badgeColor: 'var(--accent-primary)',
      badgeLabel: '所管省庁',
    };
  }
  if (node.kind === 'project') {
    return {
      stroke: 'var(--accent-budget)',
      stripe: 'var(--accent-budget)',
      badgeBg: 'var(--accent-budget-bg)',
      badgeColor: 'var(--accent-budget)',
      badgeLabel: '行政事業',
    };
  }
  const highRisk = (node.single_bid_ratio ?? 0) >= 0.5 || node.depth >= 4;
  if (highRisk) {
    return {
      stroke: 'var(--note-rose)',
      stripe: 'var(--note-rose)',
      badgeBg: 'var(--note-rose-bg)',
      badgeColor: 'var(--note-rose)',
      badgeLabel: node.depth >= 3 ? `再委託 L${node.depth - 1}` : '支出ブロック',
    };
  }
  if (node.depth >= 3) {
    return {
      stroke: 'var(--accent-fund)',
      stripe: 'var(--accent-fund)',
      badgeBg: 'var(--accent-fund-bg)',
      badgeColor: 'var(--accent-fund)',
      badgeLabel: `再委託 L${node.depth - 1}`,
    };
  }
  return {
    stroke: 'var(--accent-recipient)',
    stripe: 'var(--accent-recipient)',
    badgeBg: 'var(--accent-recipient-bg)',
    badgeColor: 'var(--accent-recipient)',
    badgeLabel: '直接支出ブロック',
  };
}

export function MoneyCallGraph({
  projectId,
  fiscalYear,
  highlightBlockId,
  onNavigate,
}: MoneyCallGraphProps) {
  const [graph, setGraph] = useState<MoneyGraphResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [selectedNodeId, setSelectedNodeId] = useState<string | null>(null);
  const [hoveredNodeId, setHoveredNodeId] = useState<string | null>(null);

  const containerRef = useRef<HTMLDivElement | null>(null);
  const [transform, setTransform] = useState({ x: 24, y: 20, scale: 1 });
  const dragRef = useRef({
    dragging: false,
    startX: 0,
    startY: 0,
    origX: 0,
    origY: 0,
    moved: false,
  });
  const [isDragging, setIsDragging] = useState(false);

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError(null);
    setSelectedNodeId(null);

    api
      .getProjectMoneyGraph(projectId, fiscalYear, controller.signal)
      .then((res) => {
        setGraph(res);
        if (highlightBlockId) {
          const match = res.nodes.find((n) => n.block_id === highlightBlockId);
          if (match) setSelectedNodeId(match.id);
        }
      })
      .catch((err) => {
        if (err?.name !== 'AbortError') {
          setError(err?.message || '資金フローグラフの取得に失敗しました');
        }
      })
      .finally(() => setLoading(false));

    return () => controller.abort();
  }, [projectId, fiscalYear, highlightBlockId]);

  // Deterministic depth-layered layout
  const layout = useMemo(() => {
    if (!graph || graph.nodes.length === 0) {
      return {
        nodeMap: new Map<string, PositionedNode>(),
        nodes: [] as PositionedNode[],
        depths: [] as number[],
        worldW: 800,
        worldH: 420,
        maxEdgeAmount: 1,
      };
    }

    const byDepth = new Map<number, MoneyGraphNode[]>();
    for (const n of graph.nodes) {
      const list = byDepth.get(n.depth) || [];
      list.push(n);
      byDepth.set(n.depth, list);
    }

    const depths = Array.from(byDepth.keys()).sort((a, b) => a - b);
    for (const d of depths) {
      byDepth.get(d)!.sort((a, b) => b.amount - a.amount);
    }

    const maxRows = Math.max(1, ...depths.map((d) => byDepth.get(d)!.length));
    const contentH = maxRows * NODE_H + (maxRows - 1) * ROW_GAP;
    const worldH = Math.max(380, contentH + PAD_Y * 2 + 24);
    const worldW = Math.max(760, depths.length * NODE_W + (depths.length - 1) * COL_GAP + PAD_X * 2);

    const nodeMap = new Map<string, PositionedNode>();
    const positioned: PositionedNode[] = [];

    depths.forEach((depth, colIdx) => {
      const colNodes = byDepth.get(depth)!;
      const colH = colNodes.length * NODE_H + (colNodes.length - 1) * ROW_GAP;
      const startY = Math.max(PAD_Y + 22, Math.round((worldH - colH) / 2));
      const x = PAD_X + colIdx * (NODE_W + COL_GAP);

      colNodes.forEach((node, rowIdx) => {
        const y = startY + rowIdx * (NODE_H + ROW_GAP);
        const pn: PositionedNode = {
          node,
          x,
          y,
          w: NODE_W,
          h: NODE_H,
          cx: x + NODE_W / 2,
          cy: y + NODE_H / 2,
        };
        nodeMap.set(node.id, pn);
        positioned.push(pn);
      });
    });

    const maxEdgeAmount = Math.max(1, ...graph.edges.map((e) => Math.max(0, e.amount)));

    return { nodeMap, nodes: positioned, depths, worldW, worldH, maxEdgeAmount };
  }, [graph]);

  const fitToViewport = useCallback(() => {
    const el = containerRef.current;
    if (!el) return;
    const vw = el.clientWidth;
    const vh = el.clientHeight;
    if (vw <= 0 || vh <= 0) return;
    const scaleX = (vw - 36) / layout.worldW;
    const scaleY = (vh - 36) / layout.worldH;
    const nextScale = Math.max(0.38, Math.min(1.08, Math.min(scaleX, scaleY)));
    const nextX = Math.round((vw - layout.worldW * nextScale) / 2);
    const nextY = Math.max(12, Math.round((vh - layout.worldH * nextScale) / 2));
    setTransform({ x: nextX, y: nextY, scale: nextScale });
  }, [layout.worldW, layout.worldH]);

  useEffect(() => {
    if (!graph) return;
    const raf = window.requestAnimationFrame(() => fitToViewport());
    return () => window.cancelAnimationFrame(raf);
  }, [graph, fitToViewport]);

  const zoomBy = (factor: number) => {
    const el = containerRef.current;
    if (!el) return;
    const cx = el.clientWidth / 2;
    const cy = el.clientHeight / 2;
    setTransform((prev) => {
      const nextScale = Math.max(0.3, Math.min(2.4, prev.scale * factor));
      const ratio = nextScale / prev.scale;
      return {
        scale: nextScale,
        x: cx - (cx - prev.x) * ratio,
        y: cy - (cy - prev.y) * ratio,
      };
    });
  };

  const handleWheel = (e: React.WheelEvent<HTMLDivElement>) => {
    e.preventDefault();
    const el = containerRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const px = e.clientX - rect.left;
    const py = e.clientY - rect.top;
    const factor = e.deltaY < 0 ? 1.1 : 0.91;
    setTransform((prev) => {
      const nextScale = Math.max(0.3, Math.min(2.4, prev.scale * factor));
      const ratio = nextScale / prev.scale;
      return {
        scale: nextScale,
        x: px - (px - prev.x) * ratio,
        y: py - (py - prev.y) * ratio,
      };
    });
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest('[data-graph-node="true"]')) return;
    if ((e.target as HTMLElement).closest('[data-graph-overlay="true"]')) return;
    dragRef.current = {
      dragging: true,
      startX: e.clientX,
      startY: e.clientY,
      origX: transform.x,
      origY: transform.y,
      moved: false,
    };
    setIsDragging(true);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragRef.current.dragging) return;
    const dx = e.clientX - dragRef.current.startX;
    const dy = e.clientY - dragRef.current.startY;
    if (Math.abs(dx) > 3 || Math.abs(dy) > 3) dragRef.current.moved = true;
    setTransform((prev) => ({
      ...prev,
      x: dragRef.current.origX + dx,
      y: dragRef.current.origY + dy,
    }));
  };

  const handlePointerUp = () => {
    if (dragRef.current.dragging && !dragRef.current.moved) {
      setSelectedNodeId(null);
    }
    dragRef.current.dragging = false;
    setIsDragging(false);
  };

  const selectedNode = useMemo(() => {
    if (!selectedNodeId || !graph) return null;
    return graph.nodes.find((n) => n.id === selectedNodeId) || null;
  }, [selectedNodeId, graph]);

  const activeFocusId = hoveredNodeId || selectedNodeId;
  const connectedIds = useMemo(() => {
    const s = new Set<string>();
    if (!activeFocusId || !graph) return s;
    s.add(activeFocusId);
    for (const e of graph.edges) {
      if (e.source === activeFocusId || e.target === activeFocusId) {
        s.add(e.source);
        s.add(e.target);
      }
    }
    return s;
  }, [activeFocusId, graph]);

  const renderedEdges = useMemo(() => {
    if (!graph) return [];
    const out: Array<{
      edge: MoneyGraphEdge;
      d: string;
      midX: number;
      midY: number;
      strokeWidth: number;
      color: string;
    }> = [];

    for (const edge of graph.edges) {
      const src = layout.nodeMap.get(edge.source);
      const dst = layout.nodeMap.get(edge.target);
      if (!src || !dst) continue;
      const x1 = src.x + src.w;
      const y1 = src.cy;
      const x2 = dst.x;
      const y2 = dst.cy;
      const dx = Math.max(40, x2 - x1);
      const d = `M ${x1} ${y1} C ${x1 + dx * 0.48} ${y1}, ${x2 - dx * 0.48} ${y2}, ${x2} ${y2}`;
      const ratio = Math.sqrt(Math.max(0, edge.amount) / layout.maxEdgeAmount);
      const strokeWidth = Math.max(1.5, Math.min(6.5, 1.5 + ratio * 5));
      out.push({
        edge,
        d,
        midX: (x1 + x2) / 2,
        midY: (y1 + y2) / 2,
        strokeWidth,
        color: edge.is_subcontract ? 'var(--accent-fund)' : 'var(--accent-budget)',
      });
    }
    return out;
  }, [graph, layout.nodeMap, layout.maxEdgeAmount]);

  if (loading) {
    return (
      <div className="flex-1 flex items-center justify-center gap-2 text-xs py-16" style={{ color: 'var(--text-muted)' }}>
        <Loader2 className="w-4 h-4 animate-spin" />
        <span>資金フロー Call Graph を構築中…</span>
      </div>
    );
  }

  if (error || !graph) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center p-8 text-center space-y-2">
        <div className="text-sm font-semibold" style={{ color: 'var(--note-rose)' }}>
          資金フローグラフを読み込めませんでした
        </div>
        <div className="text-xs" style={{ color: 'var(--text-muted)' }}>
          {error || 'グラフデータが存在しません'}
        </div>
      </div>
    );
  }

  const colLabels = (depth: number) => {
    if (depth === 0) return '所管省庁';
    if (depth === 1) return '対象事業';
    if (depth === 2) return '直接支出先ブロック (L1)';
    return `再委託・資金流転 (L${depth - 1})`;
  };

  return (
    <div className="flex flex-col flex-1 min-h-0 h-full select-none">
      {/* Toolbar */}
      <div
        className="px-3 py-1.5 border-b flex items-center justify-between gap-2 flex-wrap shrink-0"
        style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-subtle)' }}
      >
        <div className="flex items-center gap-2.5 flex-wrap text-[11px]">
          <span className="inline-flex items-center gap-1 font-semibold" style={{ color: 'var(--accent-budget)' }}>
            <Network className="w-3.5 h-3.5" />
            Money Call Graph
          </span>
          <span className="font-mono-ide" style={{ color: 'var(--text-secondary)' }}>
            ノード {graph.nodes.length} · フロー {graph.edges.length}
          </span>
          <span
            className="font-mono-ide px-1.5 py-0.5 rounded border text-[10.5px]"
            style={{
              backgroundColor: graph.max_depth >= 3 ? 'var(--note-amber-bg)' : 'var(--bg-canvas)',
              borderColor: graph.max_depth >= 3 ? 'var(--note-amber-border)' : 'var(--border-default)',
              color: graph.max_depth >= 3 ? 'var(--note-amber)' : 'var(--text-secondary)',
            }}
          >
            最大階層: {graph.max_depth}段階
            {graph.max_depth >= 3 && <AlertTriangle className="w-3 h-3 inline ml-1 -mt-0.5" />}
          </span>
        </div>

        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() => zoomBy(1.18)}
            title="拡大"
            className="p-1 rounded border cursor-pointer hover:bg-white/5"
            style={{ borderColor: 'var(--border-default)', color: 'var(--text-secondary)' }}
          >
            <ZoomIn className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            onClick={() => zoomBy(0.84)}
            title="縮小"
            className="p-1 rounded border cursor-pointer hover:bg-white/5"
            style={{ borderColor: 'var(--border-default)', color: 'var(--text-secondary)' }}
          >
            <ZoomOut className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            onClick={fitToViewport}
            title="全体を表示"
            className="h-6 px-2 rounded border text-[10.5px] inline-flex items-center gap-1 cursor-pointer hover:bg-white/5"
            style={{ borderColor: 'var(--border-default)', color: 'var(--text-secondary)' }}
          >
            <Maximize2 className="w-3 h-3" />
            Fit ({Math.round(transform.scale * 100)}%)
          </button>
        </div>
      </div>

      {/* Interactive SVG Canvas */}
      <div
        ref={containerRef}
        onWheel={handleWheel}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerLeave={handlePointerUp}
        className="relative flex-1 min-h-[340px] overflow-hidden"
        style={{
          backgroundColor: 'var(--bg-canvas)',
          cursor: isDragging ? 'grabbing' : 'grab',
        }}
      >
        <svg className="w-full h-full block">
          <defs>
            <marker id="flow-arrow-budget" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
              <path d="M 0 1 L 10 5 L 0 9 z" fill="var(--accent-budget)" />
            </marker>
            <marker id="flow-arrow-sub" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
              <path d="M 0 1 L 10 5 L 0 9 z" fill="var(--accent-fund)" />
            </marker>
          </defs>

          <g transform={`translate(${transform.x}, ${transform.y}) scale(${transform.scale})`}>
            {/* Column Headers */}
            {layout.depths.map((depth, colIdx) => (
              <g key={`col-${depth}`} transform={`translate(${PAD_X + colIdx * (NODE_W + COL_GAP)}, 24)`}>
                <text
                  x={0}
                  y={0}
                  fontSize={11}
                  fontWeight={600}
                  fill="var(--text-muted)"
                  className="font-mono-ide"
                >
                  {colLabels(depth)}
                </text>
              </g>
            ))}

            {/* Edges */}
            {renderedEdges.map(({ edge, d, midX, midY, strokeWidth, color }) => {
              const dimmed =
                activeFocusId !== null &&
                edge.source !== activeFocusId &&
                edge.target !== activeFocusId;
              return (
                <g key={edge.id} style={{ opacity: dimmed ? 0.16 : 0.85, transition: 'opacity 140ms' }}>
                  <path
                    d={d}
                    fill="none"
                    stroke={color}
                    strokeWidth={strokeWidth}
                    strokeDasharray={edge.is_subcontract ? '6 3' : undefined}
                    markerEnd={edge.is_subcontract ? 'url(#flow-arrow-sub)' : 'url(#flow-arrow-budget)'}
                  />
                  {edge.amount > 0 && (
                    <g transform={`translate(${midX}, ${midY})`}>
                      <rect
                        x={-36}
                        y={-9}
                        width={72}
                        height={18}
                        rx={4}
                        fill="var(--bg-surface)"
                        stroke="var(--border-default)"
                        strokeWidth={1}
                      />
                      <text
                        x={0}
                        y={3.5}
                        textAnchor="middle"
                        fontSize={9.5}
                        fill="var(--text-primary)"
                        className="font-mono-ide"
                      >
                        {formatYen(edge.amount)}
                      </text>
                    </g>
                  )}
                </g>
              );
            })}

            {/* Nodes */}
            {layout.nodes.map((pn) => {
              const { node } = pn;
              const palette = getNodeColors(node);
              const isSelected = selectedNodeId === node.id;
              const dimmed = activeFocusId !== null && !connectedIds.has(node.id);
              const sbPct =
                node.single_bid_ratio !== null ? Math.round(node.single_bid_ratio * 100) : null;

              return (
                <g
                  key={node.id}
                  data-graph-node="true"
                  transform={`translate(${pn.x}, ${pn.y})`}
                  onMouseEnter={() => setHoveredNodeId(node.id)}
                  onMouseLeave={() => setHoveredNodeId(null)}
                  onClick={(e) => {
                    e.stopPropagation();
                    setSelectedNodeId(node.id);
                  }}
                  style={{
                    cursor: 'pointer',
                    opacity: dimmed ? 0.28 : 1,
                    transition: 'opacity 140ms',
                  }}
                >
                  <rect
                    width={pn.w}
                    height={pn.h}
                    rx={8}
                    fill="var(--bg-elevated)"
                    stroke={isSelected ? 'var(--accent-primary)' : palette.stroke}
                    strokeWidth={isSelected ? 2.2 : 1.2}
                  />
                  {/* Left Accent Stripe */}
                  <rect width={4} height={pn.h} rx={2} fill={palette.stripe} />

                  {/* Top Row: Badge + Amount */}
                  <text
                    x={12}
                    y={18}
                    fontSize={9.5}
                    fontWeight={600}
                    fill={palette.badgeColor}
                    className="font-mono-ide"
                  >
                    {palette.badgeLabel}
                  </text>
                  <text
                    x={pn.w - 10}
                    y={18}
                    textAnchor="end"
                    fontSize={10.5}
                    fontWeight={700}
                    fill="var(--accent-budget)"
                    className="font-mono-ide"
                  >
                    {formatYen(node.amount)}
                  </text>

                  {/* Node Label */}
                  <text
                    x={12}
                    y={39}
                    fontSize={12}
                    fontWeight={600}
                    fill="var(--text-primary)"
                  >
                    {truncateText(node.label, 19)}
                  </text>

                  {/* Footer Meta */}
                  <text
                    x={12}
                    y={59}
                    fontSize={9.5}
                    fill="var(--text-muted)"
                    className="font-mono-ide"
                  >
                    {node.recipient_count > 0 ? `${node.recipient_count}支出先` : node.contract_method || ''}
                    {sbPct !== null && sbPct > 0 ? ` · 一者/随契 ${sbPct}%` : ''}
                  </text>
                </g>
              );
            })}
          </g>
        </svg>

        {/* Selected Node Overlay Detail Card */}
        {selectedNode && (
          <div
            data-graph-overlay="true"
            className="absolute right-3 bottom-3 w-80 max-h-[70%] overflow-y-auto rounded-xl border p-3 space-y-2.5 z-20"
            style={{
              backgroundColor: 'var(--bg-elevated)',
              borderColor: 'var(--border-default)',
              boxShadow: 'var(--shadow-popover)',
            }}
          >
            <div className="flex items-start justify-between gap-2">
              <div className="min-w-0">
                <div className="font-mono-ide text-[10px]" style={{ color: 'var(--accent-budget)' }}>
                  {getNodeColors(selectedNode).badgeLabel} · Depth {selectedNode.depth}
                </div>
                <div className="text-xs font-bold leading-snug" style={{ color: 'var(--text-primary)' }}>
                  {selectedNode.label}
                </div>
              </div>
              <button
                type="button"
                onClick={() => setSelectedNodeId(null)}
                className="p-1 rounded hover:bg-white/10 cursor-pointer"
                style={{ color: 'var(--text-muted)' }}
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>

            <div className="grid grid-cols-2 gap-1.5 text-[11px] font-mono-ide">
              <div className="p-1.5 rounded border" style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}>
                <div className="text-[9.5px]" style={{ color: 'var(--text-muted)' }}>支出・規模</div>
                <div className="font-bold" style={{ color: 'var(--accent-budget)' }}>
                  {formatYen(selectedNode.amount)}
                </div>
              </div>
              <div className="p-1.5 rounded border" style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}>
                <div className="text-[9.5px]" style={{ color: 'var(--text-muted)' }}>一者応札/随契率</div>
                <div
                  className="font-bold"
                  style={{
                    color:
                      (selectedNode.single_bid_ratio ?? 0) >= 0.5
                        ? 'var(--note-rose)'
                        : 'var(--text-primary)',
                  }}
                >
                  {selectedNode.single_bid_ratio !== null
                    ? `${Math.round(selectedNode.single_bid_ratio * 100)}%`
                    : '—'}
                </div>
              </div>
            </div>

            {selectedNode.top_recipients.length > 0 && (
              <div className="space-y-1.5">
                <div className="text-[10.5px] font-semibold" style={{ color: 'var(--text-secondary)' }}>
                  主な支出先法人（クリックで逆引き）
                </div>
                <div className="space-y-1">
                  {selectedNode.top_recipients.map((r, i) => (
                    <div
                      key={`${r.corporate_number || r.recipient_name}-${i}`}
                      className="p-2 rounded-md border text-[11px] space-y-1"
                      style={{
                        backgroundColor: 'var(--bg-canvas)',
                        borderColor: 'var(--border-subtle)',
                      }}
                    >
                      <div className="flex items-center justify-between gap-1.5">
                        <span className="font-semibold truncate" style={{ color: 'var(--text-primary)' }}>
                          {r.recipient_name}
                        </span>
                        <span className="font-mono-ide font-semibold shrink-0" style={{ color: 'var(--accent-budget)' }}>
                          {formatYen(r.amount)}
                        </span>
                      </div>
                      <div className="flex items-center justify-between gap-1 text-[10px]">
                        <span className="truncate" style={{ color: 'var(--text-muted)' }}>
                          {r.contract_method || '契約方式不明'}
                          {r.is_single_bid ? ' · 一者応札' : ''}
                        </span>
                        {r.corporate_number && (
                          <div className="flex items-center gap-1 shrink-0">
                            <button
                              type="button"
                              onClick={() =>
                                onNavigate(
                                  {
                                    kind: 'recipient',
                                    id: r.corporate_number,
                                    title: r.recipient_name,
                                    fiscalYear,
                                  },
                                  false
                                )
                              }
                              className="inline-flex items-center gap-0.5 px-1.5 py-0.5 rounded font-mono-ide cursor-pointer hover:underline"
                              style={{
                                backgroundColor: 'var(--accent-recipient-bg)',
                                color: 'var(--accent-recipient)',
                              }}
                            >
                              <Building2 className="w-2.5 h-2.5" />
                              逆引き
                            </button>
                            <button
                              type="button"
                              onClick={() =>
                                onNavigate(
                                  {
                                    kind: 'recipient',
                                    id: r.corporate_number,
                                    title: r.recipient_name,
                                    fiscalYear,
                                  },
                                  true
                                )
                              }
                              title="右ペイン（分割）で開く"
                              className="p-1 rounded cursor-pointer hover:bg-white/10"
                              style={{ color: 'var(--text-muted)' }}
                            >
                              <Columns2 className="w-3 h-3" />
                            </button>
                          </div>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
