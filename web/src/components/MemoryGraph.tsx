import React, { useEffect, useMemo, useRef, useState } from 'react';
import { RotateCcw, ShieldCheck, Sparkles, ZoomIn, ZoomOut, Layers } from 'lucide-react';
import { localizeHit, localizeKindBadge, type Dict, type Locale } from '../i18n';
import type { GraphNodeView, GraphSnapshot, RecallSignalBreakdown } from '../types';

interface MemoryGraphProps {
  graph: GraphSnapshot;
  activeHits: RecallSignalBreakdown[];
  onSelectNode: (node: GraphNodeView) => void;
  selectedNodeId: string | null;
  theme: 'dark' | 'light';
  locale: Locale;
  showXRay: boolean;
  dict: Dict;
}

interface SimNode {
  id: string;
  node: GraphNodeView;
  x: number;
  y: number;
  vx: number;
  vy: number;
  w: number;
  h: number;
}

const VIEW_W = 860;
const VIEW_H = 440;

function truncateVisual(text: string, maxUnits: number): string {
  let units = 0;
  let out = '';
  for (const ch of text) {
    const w = ch.charCodeAt(0) > 0x2e80 ? 2 : 1;
    if (units + w > maxUnits) return `${out.trimEnd()}…`;
    out += ch;
    units += w;
  }
  return text;
}

export const MemoryGraph: React.FC<MemoryGraphProps> = ({
  graph,
  activeHits,
  onSelectNode,
  selectedNodeId,
  theme,
  locale,
  showXRay,
  dict,
}) => {
  const svgRef = useRef<SVGSVGElement | null>(null);
  const simRef = useRef<SimNode[]>([]);
  const dragRef = useRef<{
    type: 'node' | 'pan';
    nodeId?: string;
    startX: number;
    startY: number;
    origPanX: number;
    origPanY: number;
    moved: boolean;
  } | null>(null);

  const [renderNodes, setRenderNodes] = useState<SimNode[]>([]);
  const [hoveredId, setHoveredId] = useState<string | null>(null);
  const [zoom, setZoom] = useState(1);
  const [pan, setPan] = useState({ x: 0, y: 0 });

  const hitUris = useMemo(() => new Set(activeHits.map((h) => h.target_uri)), [activeHits]);

  // Build adjacency for force springs & hover spotlight
  const synthEdges = useMemo(() => {
    const idSet = new Set(graph.nodes.map((n) => n.id));
    return graph.edges.filter((e) => idSet.has(e.source_key) && idSet.has(e.target_id));
  }, [graph]);

  const triggerPills = useMemo(() => {
    const idMap = new Map(graph.nodes.map((n) => [n.id, n]));
    const seen = new Set<string>();
    const out: Array<{ label: string; targetId: string; active: boolean }> = [];
    for (const e of graph.edges) {
      if (e.relation === 'triggers' && !seen.has(e.source_key)) {
        const dst = idMap.get(e.target_id);
        if (dst && out.length < 8) {
          seen.add(e.source_key);
          out.push({
            label: e.source_key,
            targetId: dst.id,
            active: hitUris.has(dst.uri),
          });
        }
      }
    }
    return out;
  }, [graph, hitUris]);

  const neighbors = useMemo(() => {
    const map = new Map<string, Set<string>>();
    for (const n of graph.nodes) map.set(n.id, new Set([n.id]));
    for (const e of synthEdges) {
      map.get(e.source_key)?.add(e.target_id);
      map.get(e.target_id)?.add(e.source_key);
    }
    return map;
  }, [graph.nodes, synthEdges]);

  // Initialize & run lightweight force-directed spring relaxation (settles smoothly to 0% idle CPU)
  useEffect(() => {
    const prev = new Map(simRef.current.map((s) => [s.id, s]));
    const scenes = graph.nodes.filter((n) => n.layer === 'L2');
    const atoms = graph.nodes.filter((n) => n.layer !== 'L2');

    const next: SimNode[] = [];
    scenes.forEach((node, idx) => {
      const old = prev.get(node.id);
      const x = old?.x ?? ((idx + 1) / (scenes.length + 1)) * (VIEW_W - 140) + 70;
      const y = old?.y ?? 124;
      next.push({ id: node.id, node, x, y, vx: 0, vy: 0, w: 214, h: 64 });
    });
    atoms.forEach((node, idx) => {
      const old = prev.get(node.id);
      const row = Math.floor(idx / 4);
      const col = idx % 4;
      const cols = Math.min(4, atoms.length - row * 4);
      const x = old?.x ?? ((col + 1) / (cols + 1)) * (VIEW_W - 100) + 50;
      const y = old?.y ?? 285 + row * 102;
      next.push({ id: node.id, node, x, y, vx: 0, vy: 0, w: 174, h: 66 });
    });
    simRef.current = next;
    setRenderNodes([...next]);

    let frame = 0;
    let raf = 0;
    const step = () => {
      const nodes = simRef.current;
      const byId = new Map(nodes.map((n) => [n.id, n]));
      let totalMotion = 0;

      // Pairwise soft repulsion so cards never collide
      for (let i = 0; i < nodes.length; i++) {
        for (let j = i + 1; j < nodes.length; j++) {
          const a = nodes[i];
          const b = nodes[j];
          const dx = b.x - a.x;
          const dy = b.y - a.y;
          const minDx = (a.w + b.w) * 0.54;
          const minDy = (a.h + b.h) * 0.72;
          const dist = Math.hypot(dx, dy) || 1;
          if (Math.abs(dx) < minDx && Math.abs(dy) < minDy) {
            const push = 1.65;
            const nx = dx / dist;
            const ny = dy / dist;
            a.vx -= nx * push;
            a.vy -= ny * push;
            b.vx += nx * push;
            b.vy += ny * push;
          }
        }
      }

      // Spring attraction along semantic synthesis edges
      for (const e of synthEdges) {
        const src = byId.get(e.source_key);
        const dst = byId.get(e.target_id);
        if (!src || !dst) continue;
        const dx = dst.x - src.x;
        const dy = dst.y - src.y;
        const dist = Math.hypot(dx, dy) || 1;
        const target = 185;
        const k = (dist - target) * 0.008;
        const fx = (dx / dist) * k;
        const fy = (dy / dist) * k;
        src.vx += fx * 0.35;
        src.vy += fy * 0.35;
        dst.vx -= fx * 0.65;
        dst.vy -= fy * 0.65;
      }

      // Gentle tier gravity (keeps L2 Scenes above L1 Atoms with clean multi-row spacing)
      let atomIdx = 0;
      for (const n of nodes) {
        const currentAtomIdx = n.node.layer === 'L2' ? -1 : atomIdx++;
        if (dragRef.current?.type === 'node' && dragRef.current.nodeId === n.id) {
          n.vx = 0;
          n.vy = 0;
          continue;
        }
        const targetY =
          n.node.layer === 'L2' ? 120 : 254 + Math.floor(currentAtomIdx / 4) * 96;
        n.vy += (targetY - n.y) * 0.018;
        n.vx += (VIEW_W * 0.5 - n.x) * 0.0018;
        n.vx *= 0.82;
        n.vy *= 0.82;
        n.x = Math.max(n.w / 2 + 16, Math.min(VIEW_W - n.w / 2 - 16, n.x + n.vx));
        n.y = Math.max(76, Math.min(VIEW_H - n.h / 2 - 14, n.y + n.vy));
        totalMotion += Math.abs(n.vx) + Math.abs(n.vy);
      }

      setRenderNodes(nodes.map((n) => ({ ...n })));
      frame += 1;
      if (frame < 140 && (totalMotion > 0.15 || dragRef.current?.type === 'node')) {
        raf = requestAnimationFrame(step);
      }
    };

    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [graph.nodes, synthEdges]);

  const toSvgCoords = (clientX: number, clientY: number) => {
    const svg = svgRef.current;
    if (!svg) return { x: 0, y: 0 };
    const rect = svg.getBoundingClientRect();
    const sx = ((clientX - rect.left) / Math.max(1, rect.width)) * VIEW_W;
    const sy = ((clientY - rect.top) / Math.max(1, rect.height)) * VIEW_H;
    return { x: (sx - pan.x) / zoom, y: (sy - pan.y) / zoom };
  };

  const handleNodePointerDown = (e: React.PointerEvent, nodeId: string) => {
    e.stopPropagation();
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    const pt = toSvgCoords(e.clientX, e.clientY);
    dragRef.current = {
      type: 'node',
      nodeId,
      startX: pt.x,
      startY: pt.y,
      origPanX: pan.x,
      origPanY: pan.y,
      moved: false,
    };
  };

  const handleCanvasPointerDown = (e: React.PointerEvent) => {
    dragRef.current = {
      type: 'pan',
      startX: e.clientX,
      startY: e.clientY,
      origPanX: pan.x,
      origPanY: pan.y,
      moved: false,
    };
  };

  const handlePointerMove = (e: React.PointerEvent) => {
    const d = dragRef.current;
    if (!d) return;
    if (d.type === 'node' && d.nodeId) {
      const pt = toSvgCoords(e.clientX, e.clientY);
      if (Math.hypot(pt.x - d.startX, pt.y - d.startY) > 3) d.moved = true;
      const target = simRef.current.find((n) => n.id === d.nodeId);
      if (target) {
        target.x = Math.max(target.w / 2 + 12, Math.min(VIEW_W - target.w / 2 - 12, pt.x));
        target.y = Math.max(66, Math.min(VIEW_H - target.h / 2 - 12, pt.y));
        setRenderNodes(simRef.current.map((n) => ({ ...n })));
      }
    } else if (d.type === 'pan') {
      const dx = e.clientX - d.startX;
      const dy = e.clientY - d.startY;
      if (Math.hypot(dx, dy) > 3) d.moved = true;
      setPan({ x: d.origPanX + dx, y: d.origPanY + dy });
    }
  };

  const handlePointerUp = () => {
    dragRef.current = null;
  };

  const hasNodes = graph.nodes.length > 0;
  useEffect(() => {
    const svg = svgRef.current;
    if (!svg || !hasNodes) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const factor = e.deltaY < 0 ? 1.1 : 0.91;
      setZoom((z) => Math.max(0.65, Math.min(2.1, Number((z * factor).toFixed(2)))));
    };
    svg.addEventListener('wheel', onWheel, { passive: false });
    return () => svg.removeEventListener('wheel', onWheel);
  }, [hasNodes]);

  if (graph.nodes.length === 0) {
    return (
      <div
        className="nova-surface flex h-64 flex-col items-center justify-center rounded-2xl text-sm"
        style={{ color: 'var(--text-secondary)' }}
      >
        <Layers className="mb-2 h-5 w-5 opacity-60" />
        <span>{dict.nodeInspectorEmpty}</span>
      </div>
    );
  }

  const byId = new Map(renderNodes.map((n) => [n.id, n]));
  const isDark = theme === 'dark';
  const accent = isDark ? '#2dd4bf' : '#0d9488';
  const amber = isDark ? '#f59e0b' : '#d97706';

  return (
    <div className="nova-surface relative min-w-0 overflow-hidden rounded-2xl bg-grid-subtle">
      {/* Header Bar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b hairline px-4 py-2.5 text-xs">
        <div className="flex items-center gap-2 font-semibold" style={{ color: 'var(--text-primary)' }}>
          <Sparkles className="h-3.5 w-3.5" style={{ color: 'var(--accent)' }} />
          <span>{dict.brainHeadline}</span>
          <span
            className="hidden rounded-full border hairline px-2 py-0.5 text-[10px] font-normal sm:inline"
            style={{ color: 'var(--text-muted)' }}
          >
            {dict.dragHint}
          </span>
        </div>

        <div className="flex items-center gap-1.5">
          <button
            type="button"
            aria-label={dict.zoomOut}
            title={dict.zoomOut}
            onClick={() => setZoom((z) => Math.max(0.65, Number((z - 0.15).toFixed(2))))}
            className="rounded-lg border hairline p-1.5 transition hover:bg-white/10"
            style={{ color: 'var(--text-secondary)' }}
          >
            <ZoomOut className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            aria-label={dict.zoomIn}
            title={dict.zoomIn}
            onClick={() => setZoom((z) => Math.min(2.1, Number((z + 0.15).toFixed(2))))}
            className="rounded-lg border hairline p-1.5 transition hover:bg-white/10"
            style={{ color: 'var(--text-secondary)' }}
          >
            <ZoomIn className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            aria-label={dict.resetView}
            title={dict.resetView}
            onClick={() => {
              setZoom(1);
              setPan({ x: 0, y: 0 });
            }}
            className="rounded-lg border hairline p-1.5 transition hover:bg-white/10"
            style={{ color: 'var(--text-secondary)' }}
          >
            <RotateCcw className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {/* Interactive Physics SVG Viewport */}
      <div className="min-w-0 overflow-hidden p-2 sm:p-3">
        <svg
          ref={svgRef}
          viewBox={`0 0 ${VIEW_W} ${VIEW_H}`}
          className="block h-auto w-full touch-none select-none cursor-grab active:cursor-grabbing"
          role="img"
          aria-label="Nova Living Memory Graph"
          onPointerDown={handleCanvasPointerDown}
          onPointerMove={handlePointerMove}
          onPointerUp={handlePointerUp}
          onPointerCancel={handlePointerUp}
        >
          <defs>
            <filter id="nova-glow" x="-30%" y="-30%" width="160%" height="160%">
              <feGaussianBlur stdDeviation="4" result="blur" />
              <feMerge>
                <feMergeNode in="blur" />
                <feMergeNode in="SourceGraphic" />
              </feMerge>
            </filter>
          </defs>

          <g transform={`translate(${pan.x}, ${pan.y}) scale(${zoom})`}>
            {/* Top semantic trigger concept pills + animated filaments to L2 Scenes */}
            {triggerPills.map((tp, idx) => {
              const px = ((idx + 1) / (triggerPills.length + 1)) * (VIEW_W - 60) + 30;
              const py = 26;
              const target = byId.get(tp.targetId);
              const edgePath = target
                ? `M ${px} ${py + 12} C ${px} ${(py + target.y - target.h / 2) / 2}, ${target.x} ${(py + target.y - target.h / 2) / 2}, ${target.x} ${target.y - target.h / 2}`
                : '';
              return (
                <g key={`tp-${tp.label}`}>
                  {edgePath && (
                    <>
                      <path
                        d={edgePath}
                        fill="none"
                        stroke={
                          tp.active
                            ? accent
                            : isDark
                              ? 'rgba(255,255,255,0.08)'
                              : 'rgba(15,23,42,0.09)'
                        }
                        strokeWidth={tp.active ? 1.5 : 0.9}
                        strokeDasharray={tp.active ? 'none' : '3 4'}
                      />
                      {tp.active && (
                        <circle r={3.2} fill={accent} filter="url(#nova-glow)">
                          <animateMotion dur="1.6s" repeatCount="indefinite" path={edgePath} />
                        </circle>
                      )}
                    </>
                  )}
                  <rect
                    x={px - 44}
                    y={py - 11}
                    width={88}
                    height={22}
                    rx={11}
                    fill={
                      tp.active
                        ? isDark
                          ? 'rgba(45, 212, 191, 0.18)'
                          : 'rgba(13, 148, 136, 0.14)'
                        : isDark
                          ? 'rgba(255,255,255,0.045)'
                          : 'rgba(15,23,42,0.05)'
                    }
                    stroke={
                      tp.active
                        ? accent
                        : isDark
                          ? 'rgba(255,255,255,0.12)'
                          : 'rgba(15,23,42,0.14)'
                    }
                    strokeWidth={1}
                  />
                  <text
                    x={px}
                    y={py + 4}
                    textAnchor="middle"
                    fontSize="10"
                    fontWeight={tp.active ? '600' : '400'}
                    fill={tp.active ? accent : isDark ? '#9ca3af' : '#4b5563'}
                  >
                    #{truncateVisual(tp.label, 11)}
                  </text>
                </g>
              );
            })}

            {/* Synthesis Bezier edges anchored cleanly to card borders + flowing energy particles */}
            {synthEdges.map((edge, i) => {
              const src = byId.get(edge.source_key);
              const dst = byId.get(edge.target_id);
              if (!src || !dst) return null;
              const active = hitUris.has(src.node.uri) || hitUris.has(dst.node.uri);
              const y1 = src.y < dst.y ? src.y + src.h / 2 : src.y - src.h / 2;
              const y2 = src.y < dst.y ? dst.y - dst.h / 2 : dst.y + dst.h / 2;
              const midY = (y1 + y2) / 2;
              const d = `M ${src.x} ${y1} C ${src.x} ${midY}, ${dst.x} ${midY}, ${dst.x} ${y2}`;
              const dimmed =
                hoveredId !== null &&
                !neighbors.get(hoveredId)?.has(src.id) &&
                !neighbors.get(hoveredId)?.has(dst.id);

              return (
                <g key={`edge-${i}`} opacity={dimmed ? 0.2 : 1}>
                  <path
                    d={d}
                    fill="none"
                    stroke={
                      active
                        ? accent
                        : isDark
                          ? 'rgba(255,255,255,0.16)'
                          : 'rgba(15,23,42,0.18)'
                    }
                    strokeWidth={active ? 2.2 : 1.1}
                    strokeDasharray={active ? 'none' : '4 4'}
                  />
                  {active && (
                    <circle r={4} fill={accent} filter="url(#nova-glow)">
                      <animateMotion
                        dur={`${1.4 + (i % 3) * 0.25}s`}
                        repeatCount="indefinite"
                        path={d}
                      />
                    </circle>
                  )}
                </g>
              );
            })}

            {/* Interactive draggable physics cards */}
            {renderNodes.map((sn) => {
              const { node, x, y, w, h } = sn;
              const isRecalled = hitUris.has(node.uri);
              const isSelected = selectedNodeId === node.id;
              const isHovered = hoveredId === node.id;
              const isL2 = node.layer === 'L2';
              const dimmed =
                hoveredId !== null && !neighbors.get(hoveredId)?.has(node.id);

              const stroke = isRecalled
                ? accent
                : node.decay_exempt
                  ? amber
                  : isSelected
                    ? isDark
                      ? '#f4f4f5'
                      : '#111827'
                    : isDark
                      ? 'rgba(255,255,255,0.16)'
                      : 'rgba(15,23,42,0.16)';

              const fill = isRecalled
                ? isDark
                  ? 'rgba(20, 184, 166, 0.16)'
                  : 'rgba(13, 148, 136, 0.11)'
                : isL2
                  ? isDark
                    ? 'rgba(23, 32, 48, 0.94)'
                    : '#eef8f6'
                  : isDark
                    ? '#121622'
                    : '#ffffff';

              const kindLabel = localizeKindBadge(node.kind, dict);
              const badgeText = isL2
                ? dict.graphBadgeScene
                : node.decay_exempt
                  ? `${dict.graphBadgeSafeguard} · ${kindLabel}`
                  : kindLabel;

              return (
                <g
                  key={node.id}
                  transform={`translate(${x - w / 2}, ${y - h / 2})`}
                  opacity={dimmed ? 0.32 : 1}
                  className="cursor-grab active:cursor-grabbing"
                  onPointerDown={(e) => handleNodePointerDown(e, node.id)}
                  onClick={(e) => {
                    e.stopPropagation();
                    if (!dragRef.current?.moved) onSelectNode(node);
                  }}
                  onMouseEnter={() => setHoveredId(node.id)}
                  onMouseLeave={() => setHoveredId(null)}
                >
                  {isRecalled && (
                    <rect
                      x={-4}
                      y={-4}
                      width={w + 8}
                      height={h + 8}
                      rx={15}
                      fill="none"
                      stroke={accent}
                      strokeWidth={1.6}
                      className="sonar-ring"
                    />
                  )}
                  <rect
                    width={w}
                    height={h}
                    rx={13}
                    fill={fill}
                    stroke={stroke}
                    strokeWidth={isRecalled || isSelected || isHovered ? 2 : 1}
                    filter={isRecalled ? 'url(#nova-glow)' : undefined}
                  />
                  <text
                    x={13}
                    y={21}
                    fontSize="9.5"
                    fontWeight="700"
                    letterSpacing="0.04em"
                    fill={
                      isRecalled
                        ? accent
                        : node.decay_exempt
                          ? amber
                          : isDark
                            ? '#94a3b8'
                            : '#64748b'
                    }
                  >
                    {badgeText}
                  </text>
                  <text
                    x={13}
                    y={41}
                    fontSize="12"
                    fontWeight="600"
                    fill={isDark ? '#f4f4f6' : '#151821'}
                  >
                    {truncateVisual(node.label, isL2 ? 27 : 22)}
                  </text>
                  <text
                    x={13}
                    y={56}
                    fontSize="9.5"
                    fill={isDark ? '#717a8c' : '#6b7280'}
                  >
                    {showXRay
                      ? `${node.layer} · salience ${node.salience.toFixed(2)}`
                      : node.decay_exempt
                        ? dict.pinnedSafeguard
                        : truncateVisual(node.summary, isL2 ? 32 : 25)}
                  </text>
                </g>
              );
            })}
          </g>
        </svg>
      </div>

      {/* Matched Memory Highlights (Natural language default, optional Developer X-Ray bars) */}
      {activeHits.length > 0 && (
        <div className="border-t hairline px-4 py-3">
          <div
            className="mb-2 flex items-center gap-1.5 text-xs font-semibold"
            style={{ color: 'var(--accent)' }}
          >
            <ShieldCheck className="h-3.5 w-3.5" />
            <span>{dict.memoryMatchesTitle}</span>
          </div>
          <div className="grid gap-2 md:grid-cols-2">
            {activeHits.map((rawHit) => {
              const hit = localizeHit(rawHit, locale);
              return (
              <div
                key={hit.target_uri}
                className="nova-elevated rounded-xl px-3 py-2 text-xs"
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="truncate font-medium" style={{ color: 'var(--text-primary)' }}>
                    {hit.title}
                  </span>
                  <span
                    className="shrink-0 rounded-full px-2 py-0.5 font-mono text-[10px]"
                    style={{ backgroundColor: 'var(--accent-soft)', color: 'var(--accent)' }}
                  >
                    {showXRay
                      ? hit.final_score.toFixed(4)
                      : hit.layer === 'L2'
                        ? dict.sceneBadge
                        : dict.memoryBadge}
                  </span>
                </div>
                {showXRay && (
                  <div
                    className="mt-1.5 grid grid-cols-4 gap-1.5 font-mono text-[10px]"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    <div>FTS {hit.fts_score.toFixed(3)}</div>
                    <div>VEC {hit.vec_score.toFixed(3)}</div>
                    <div>GRP {hit.graph_score.toFixed(3)}</div>
                    <div>TMP {hit.temporal_score.toFixed(3)}</div>
                  </div>
                )}
              </div>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
};
