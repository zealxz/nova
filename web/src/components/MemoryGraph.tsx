import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  Brain,
  Clock,
  Layers,
  Pin,
  RotateCcw,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  ZoomIn,
  ZoomOut,
} from 'lucide-react';
import { localizeHit, localizeKindBadge, type Dict, type Locale } from '../i18n';
import type { GraphNodeView, GraphSnapshot, RecallSignalBreakdown } from '../types';

interface MemoryGraphProps {
  graph: GraphSnapshot;
  activeHits: RecallSignalBreakdown[];
  activeQuery?: string;
  onSelectNode?: (node: GraphNodeView) => void;
  selectedNodeId?: string | null;
  theme: 'dark' | 'light';
  locale: Locale;
  showXRay: boolean;
  dict: Dict;
  compact?: boolean;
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

const VIEW_W = 920;
const VIEW_H = 500;

function nodeIcon(node: GraphNodeView) {
  if (node.layer === 'L2') return <Layers className="h-3.5 w-3.5 shrink-0" />;
  if (node.decay_exempt || node.kind === 'constraint') {
    return <ShieldAlert className="h-3.5 w-3.5 shrink-0" />;
  }
  if (node.kind === 'foresight') return <Clock className="h-3.5 w-3.5 shrink-0" />;
  if (node.kind === 'preference') return <Sparkles className="h-3.5 w-3.5 shrink-0" />;
  return <Brain className="h-3.5 w-3.5 shrink-0" />;
}

export const MemoryGraph: React.FC<MemoryGraphProps> = ({
  graph,
  activeHits,
  activeQuery,
  onSelectNode,
  selectedNodeId = null,
  theme,
  locale,
  showXRay,
  dict,
  compact = false,
}) => {
  const stageWrapRef = useRef<HTMLDivElement | null>(null);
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
  const [fitScale, setFitScale] = useState(1);

  const hitUris = useMemo(() => new Set(activeHits.map((h) => h.target_uri)), [activeHits]);

  // Measure container width so the 920x500 coordinate stage scales crisply to any viewport
  useEffect(() => {
    const el = stageWrapRef.current;
    if (!el) return;
    const update = () => {
      const rect = el.getBoundingClientRect();
      if (rect.width > 0) {
        setFitScale(rect.width / VIEW_W);
      }
    };
    update();
    const ro = new ResizeObserver(update);
    ro.observe(el);
    return () => ro.disconnect();
  }, [graph.nodes.length]);

  const synthEdges = useMemo(() => {
    const idSet = new Set(graph.nodes.map((n) => n.id));
    return graph.edges.filter((e) => idSet.has(e.source_key) && idSet.has(e.target_id));
  }, [graph]);

  const neighbors = useMemo(() => {
    const map = new Map<string, Set<string>>();
    for (const n of graph.nodes) map.set(n.id, new Set([n.id]));
    for (const e of synthEdges) {
      map.get(e.source_key)?.add(e.target_id);
      map.get(e.target_id)?.add(e.source_key);
    }
    return map;
  }, [graph.nodes, synthEdges]);

  // Group trigger concepts cleanly by target scene so filaments never crisscross into spaghetti
  const triggersByTarget = useMemo(() => {
    const idMap = new Map(graph.nodes.map((n) => [n.id, n]));
    const grouped = new Map<string, Array<{ label: string; targetId: string; active: boolean }>>();
    const seen = new Set<string>();
    for (const e of graph.edges) {
      if (e.relation !== 'triggers' || seen.has(e.source_key)) continue;
      const dst = idMap.get(e.target_id);
      if (!dst) continue;
      const arr = grouped.get(dst.id) ?? [];
      if (arr.length >= 4) continue;
      seen.add(e.source_key);
      arr.push({
        label: e.source_key,
        targetId: dst.id,
        active: hitUris.has(dst.uri),
      });
      grouped.set(dst.id, arr);
    }
    return grouped;
  }, [graph, hitUris]);

  // Physics spring relaxation with real neighbor coupling when dragging
  const triggerPhysicsWake = useRef<(() => void) | null>(null);

  useEffect(() => {
    const prev = new Map(simRef.current.map((s) => [s.id, s]));
    const scenes = graph.nodes.filter((n) => n.layer === 'L2');
    const atoms = graph.nodes.filter((n) => n.layer !== 'L2');

    // Order atoms beneath their synthesizing parent scene for natural minimal edge crossings
    const parentByAtom = new Map<string, string>();
    for (const e of synthEdges) {
      parentByAtom.set(e.target_id, e.source_key);
    }
    const sceneOrder = new Map(scenes.map((s, idx) => [s.id, idx]));
    const sortedAtoms = [...atoms].sort((a, b) => {
      const pa = sceneOrder.get(parentByAtom.get(a.id) ?? '') ?? 99;
      const pb = sceneOrder.get(parentByAtom.get(b.id) ?? '') ?? 99;
      return pa - pb;
    });

    const next: SimNode[] = [];
    scenes.forEach((node, idx) => {
      const old = prev.get(node.id);
      const x = old?.x ?? ((idx + 1) / (scenes.length + 1)) * (VIEW_W - 140) + 70;
      const y = old?.y ?? 162;
      next.push({ id: node.id, node, x, y, vx: 0, vy: 0, w: 266, h: 92 });
    });
    sortedAtoms.forEach((node, idx) => {
      const old = prev.get(node.id);
      const row = Math.floor(idx / 4);
      const col = idx % 4;
      const cols = Math.min(4, sortedAtoms.length - row * 4);
      const x = old?.x ?? ((col + 1) / (cols + 1)) * (VIEW_W - 80) + 40;
      const y = old?.y ?? 356 + row * 116;
      next.push({ id: node.id, node, x, y, vx: 0, vy: 0, w: 204, h: 96 });
    });
    simRef.current = next;
    setRenderNodes([...next]);

    let frame = 0;
    let raf = 0;
    let running = false;

    const step = () => {
      const nodes = simRef.current;
      const byId = new Map(nodes.map((n) => [n.id, n]));
      let totalMotion = 0;

      // Pairwise soft repulsion so glass cards never overlap
      for (let i = 0; i < nodes.length; i++) {
        for (let j = i + 1; j < nodes.length; j++) {
          const a = nodes[i];
          const b = nodes[j];
          const dx = b.x - a.x;
          const dy = b.y - a.y;
          const minDx = (a.w + b.w) * 0.54;
          const minDy = (a.h + b.h) * 0.66;
          const dist = Math.hypot(dx, dy) || 1;
          if (Math.abs(dx) < minDx && Math.abs(dy) < minDy) {
            const push = 1.9;
            const nx = dx / dist;
            const ny = dy / dist;
            if (!(dragRef.current?.type === 'node' && dragRef.current.nodeId === a.id)) {
              a.vx -= nx * push;
              a.vy -= ny * push;
            }
            if (!(dragRef.current?.type === 'node' && dragRef.current.nodeId === b.id)) {
              b.vx += nx * push;
              b.vy += ny * push;
            }
          }
        }
      }

      // Spring coupling along semantic synthesis edges (pulls connected neighbors gently when dragging!)
      for (const e of synthEdges) {
        const src = byId.get(e.source_key);
        const dst = byId.get(e.target_id);
        if (!src || !dst) continue;
        const dx = dst.x - src.x;
        const dy = dst.y - src.y;
        const dist = Math.hypot(dx, dy) || 1;
        const target = 200;
        const k = (dist - target) * 0.011;
        const fx = (dx / dist) * k;
        const fy = (dy / dist) * k;
        if (!(dragRef.current?.type === 'node' && dragRef.current.nodeId === src.id)) {
          src.vx += fx * 0.4;
          src.vy += fy * 0.4;
        }
        if (!(dragRef.current?.type === 'node' && dragRef.current.nodeId === dst.id)) {
          dst.vx -= fx * 0.65;
          dst.vy -= fy * 0.65;
        }
      }

      // Tier gravity keeps L2 Scenes in the upper band and L1 Atoms cleanly spaced below
      let atomIdx = 0;
      for (const n of nodes) {
        const currentAtomIdx = n.node.layer === 'L2' ? -1 : atomIdx++;
        if (dragRef.current?.type === 'node' && dragRef.current.nodeId === n.id) {
          n.vx = 0;
          n.vy = 0;
          continue;
        }
        const targetY =
          n.node.layer === 'L2' ? 164 : 358 + Math.floor(currentAtomIdx / 4) * 112;
        n.vy += (targetY - n.y) * 0.019;
        n.vx += (VIEW_W * 0.5 - n.x) * 0.0014;
        n.vx *= 0.81;
        n.vy *= 0.81;
        n.x = Math.max(n.w / 2 + 14, Math.min(VIEW_W - n.w / 2 - 14, n.x + n.vx));
        n.y = Math.max(110, Math.min(VIEW_H - n.h / 2 - 16, n.y + n.vy));
        totalMotion += Math.abs(n.vx) + Math.abs(n.vy);
      }

      setRenderNodes(nodes.map((n) => ({ ...n })));
      frame += 1;
      if (dragRef.current?.type === 'node' || (frame < 160 && totalMotion > 0.14)) {
        raf = requestAnimationFrame(step);
      } else {
        running = false;
      }
    };

    const wake = () => {
      frame = 0;
      if (!running) {
        running = true;
        raf = requestAnimationFrame(step);
      }
    };
    triggerPhysicsWake.current = wake;
    wake();

    return () => {
      running = false;
      cancelAnimationFrame(raf);
      triggerPhysicsWake.current = null;
    };
  }, [graph.nodes, synthEdges]);

  // Non-passive wheel zoom listener so Chromium logs 0 passive-listener warnings
  const hasNodes = graph.nodes.length > 0;
  useEffect(() => {
    const el = stageWrapRef.current;
    if (!el || !hasNodes || compact) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const factor = e.deltaY < 0 ? 1.09 : 0.92;
      setZoom((z) => Math.max(0.7, Math.min(2.0, Number((z * factor).toFixed(2)))));
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => el.removeEventListener('wheel', onWheel);
  }, [hasNodes, compact]);

  const toStageCoords = (clientX: number, clientY: number) => {
    const el = stageWrapRef.current;
    if (!el) return { x: 0, y: 0 };
    const rect = el.getBoundingClientRect();
    const sx = ((clientX - rect.left) / Math.max(1, rect.width)) * VIEW_W;
    const sy = ((clientY - rect.top) / Math.max(1, rect.height)) * VIEW_H;
    return { x: (sx - pan.x) / zoom, y: (sy - pan.y) / zoom };
  };

  const handleNodePointerDown = (e: React.PointerEvent, nodeId: string) => {
    e.stopPropagation();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    const pt = toStageCoords(e.clientX, e.clientY);
    dragRef.current = {
      type: 'node',
      nodeId,
      startX: pt.x,
      startY: pt.y,
      origPanX: pan.x,
      origPanY: pan.y,
      moved: false,
    };
    triggerPhysicsWake.current?.();
  };

  const handleCanvasPointerDown = (e: React.PointerEvent) => {
    if (compact) return;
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
      const pt = toStageCoords(e.clientX, e.clientY);
      if (Math.hypot(pt.x - d.startX, pt.y - d.startY) > 3) d.moved = true;
      const target = simRef.current.find((n) => n.id === d.nodeId);
      if (target) {
        target.x = Math.max(target.w / 2 + 12, Math.min(VIEW_W - target.w / 2 - 12, pt.x));
        target.y = Math.max(104, Math.min(VIEW_H - target.h / 2 - 12, pt.y));
        setRenderNodes(simRef.current.map((n) => ({ ...n })));
        triggerPhysicsWake.current?.();
      }
    } else if (d.type === 'pan') {
      const scale = Math.max(0.25, fitScale);
      const dx = (e.clientX - d.startX) / scale;
      const dy = (e.clientY - d.startY) / scale;
      if (Math.hypot(dx, dy) > 3) d.moved = true;
      setPan({ x: d.origPanX + dx, y: d.origPanY + dy });
    }
  };

  const handlePointerUp = () => {
    dragRef.current = null;
    triggerPhysicsWake.current?.();
  };

  if (graph.nodes.length === 0) {
    return (
      <div
        className="nova-surface flex h-52 flex-col items-center justify-center rounded-2xl text-xs"
        style={{ color: 'var(--text-secondary)' }}
      >
        <Layers className="mb-2 h-5 w-5 opacity-60" />
        <span>{dict.nodeInspectorEmpty}</span>
      </div>
    );
  }

  const byId = new Map(renderNodes.map((n) => [n.id, n]));
  const isDark = theme === 'dark';
  const accent = isDark ? '#2dd4bf' : '#0f766e';

  // Position trigger concept pills directly above their owning scene with a guaranteed non-overlapping horizontal pass
  const positionedTriggers: Array<{
    label: string;
    targetId: string;
    active: boolean;
    x: number;
    y: number;
  }> = [];
  const sceneNodes = [...renderNodes.filter((n) => n.node.layer === 'L2')].sort(
    (a, b) => a.x - b.x
  );
  sceneNodes.forEach((scene) => {
    const group = triggersByTarget.get(scene.id) ?? [];
    const span = Math.min(280, Math.max(160, group.length * 76));
    group.forEach((tp, i) => {
      const ratio = group.length === 1 ? 0.5 : i / (group.length - 1);
      const px = Math.max(54, Math.min(VIEW_W - 54, scene.x - span / 2 + ratio * span));
      positionedTriggers.push({ ...tp, x: px, y: 68 });
    });
  });
  // Enforce minimum center-to-center spacing so neighboring scene trigger pills never collide
  if (positionedTriggers.length > 1) {
    positionedTriggers.sort((a, b) => a.x - b.x);
    const minGap = 96;
    for (let i = 1; i < positionedTriggers.length; i++) {
      if (positionedTriggers[i].x - positionedTriggers[i - 1].x < minGap) {
        positionedTriggers[i].x = positionedTriggers[i - 1].x + minGap;
      }
    }
    const overflow = positionedTriggers[positionedTriggers.length - 1].x - (VIEW_W - 52);
    if (overflow > 0) {
      for (const tp of positionedTriggers) tp.x = Math.max(52, tp.x - overflow);
      for (let i = positionedTriggers.length - 2; i >= 0; i--) {
        if (positionedTriggers[i + 1].x - positionedTriggers[i].x < minGap) {
          positionedTriggers[i].x = Math.max(52, positionedTriggers[i + 1].x - minGap);
        }
      }
    }
  }

  const stageHeightPx = Math.max(compact ? 195 : 320, Math.round(VIEW_H * fitScale));

  return (
    <div
      className={`relative min-w-0 overflow-hidden bg-grid-subtle ${
        compact ? 'rounded-2xl border hairline' : 'nova-surface rounded-2xl'
      }`}
      style={{ backgroundColor: compact ? 'var(--bg-input)' : undefined }}
    >
      {/* Floating Header Controls */}
      {!compact && (
        <div className="flex flex-wrap items-center justify-between gap-2 border-b hairline px-4 py-2.5 text-xs">
          <div className="flex items-center gap-2 font-semibold" style={{ color: 'var(--text-primary)' }}>
            <Sparkles className="h-3.5 w-3.5" style={{ color: 'var(--accent)' }} />
            <span>{dict.brainHeadline}</span>
            <span
              className="hidden rounded-full border hairline px-2.5 py-0.5 text-[10px] font-normal sm:inline"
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
              onClick={() => setZoom((z) => Math.max(0.7, Number((z - 0.15).toFixed(2))))}
              className="rounded-lg border hairline p-1.5 transition hover:bg-white/10"
              style={{ color: 'var(--text-secondary)' }}
            >
              <ZoomOut className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              aria-label={dict.zoomIn}
              title={dict.zoomIn}
              onClick={() => setZoom((z) => Math.min(2.0, Number((z + 0.15).toFixed(2))))}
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
      )}

      {/* Synchronized SVG Filament Layer + Frosted HTML Neural Glass Node Stage */}
      <div
        ref={stageWrapRef}
        className={`relative w-full overflow-hidden touch-none select-none ${
          compact ? 'cursor-default' : 'cursor-grab active:cursor-grabbing'
        }`}
        style={{ height: `${stageHeightPx}px` }}
        onPointerDown={handleCanvasPointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerCancel={handlePointerUp}
      >
        <div
          className="origin-top-left"
          style={{
            width: `${VIEW_W}px`,
            height: `${VIEW_H}px`,
            transform: `scale(${fitScale})`,
          }}
        >
          {/* Layer 1: Vector Bezier Filaments & Animated Glowing Energy Pulses */}
          <svg
            viewBox={`0 0 ${VIEW_W} ${VIEW_H}`}
            width={VIEW_W}
            height={VIEW_H}
            className="pointer-events-none absolute inset-0 block"
            role="img"
            aria-label="Nova Living Memory Graph"
          >
            <defs>
              <filter id="nova-energy-glow" x="-40%" y="-40%" width="180%" height="180%">
                <feGaussianBlur stdDeviation="3.8" result="blur" />
                <feMerge>
                  <feMergeNode in="blur" />
                  <feMergeNode in="SourceGraphic" />
                </feMerge>
              </filter>
            </defs>

            <g transform={`translate(${pan.x}, ${pan.y}) scale(${zoom})`}>
              {/* Optional Active Prompt Origin Filaments -> Active Trigger Concepts */}
              {activeQuery &&
                positionedTriggers
                  .filter((tp) => tp.active)
                  .map((tp) => {
                    const qPath = `M ${VIEW_W / 2} 28 C ${VIEW_W / 2} 46, ${tp.x} 42, ${tp.x} ${tp.y - 12}`;
                    return (
                      <g key={`q-${tp.label}`}>
                        <path
                          d={qPath}
                          fill="none"
                          stroke={accent}
                          strokeOpacity={0.55}
                          strokeWidth={1.3}
                        />
                        <circle r={2.8} fill={accent} filter="url(#nova-energy-glow)">
                          <animateMotion dur="1.3s" repeatCount="indefinite" path={qPath} />
                        </circle>
                      </g>
                    );
                  })}

              {/* Trigger Concept Filaments -> Owning L2 Scene */}
              {positionedTriggers.map((tp, idx) => {
                const target = byId.get(tp.targetId);
                if (!target) return null;
                const yStart = tp.y + 13;
                const yEnd = target.y - target.h / 2;
                const midY = (yStart + yEnd) / 2;
                const edgePath = `M ${tp.x} ${yStart} C ${tp.x} ${midY}, ${target.x} ${midY}, ${target.x} ${yEnd}`;
                return (
                  <g key={`tp-edge-${tp.label}-${idx}`}>
                    <path
                      d={edgePath}
                      fill="none"
                      stroke={
                        tp.active
                          ? accent
                          : isDark
                            ? 'rgba(255,255,255,0.09)'
                            : 'rgba(24,25,31,0.10)'
                      }
                      strokeWidth={tp.active ? 1.8 : 1}
                      strokeDasharray={tp.active ? 'none' : '3 4'}
                    />
                    {tp.active && (
                      <circle r={3.4} fill={accent} filter="url(#nova-energy-glow)">
                        <animateMotion
                          dur={`${1.45 + (idx % 3) * 0.18}s`}
                          repeatCount="indefinite"
                          path={edgePath}
                        />
                      </circle>
                    )}
                  </g>
                );
              })}

              {/* L2 Scene -> L1 Memory Atom Synthesis Filaments */}
              {synthEdges.map((edge, i) => {
                const src = byId.get(edge.source_key);
                const dst = byId.get(edge.target_id);
                if (!src || !dst) return null;
                const active = hitUris.has(src.node.uri) && hitUris.has(dst.node.uri);
                const y1 = src.y < dst.y ? src.y + src.h / 2 : src.y - src.h / 2;
                const y2 = src.y < dst.y ? dst.y - dst.h / 2 : dst.y + dst.h / 2;
                const midY = (y1 + y2) / 2;
                const d = `M ${src.x} ${y1} C ${src.x} ${midY}, ${dst.x} ${midY}, ${dst.x} ${y2}`;
                const dimmed =
                  hoveredId !== null &&
                  !neighbors.get(hoveredId)?.has(src.id) &&
                  !neighbors.get(hoveredId)?.has(dst.id);

                return (
                  <g key={`synth-${i}`} opacity={dimmed ? 0.18 : 1}>
                    <path
                      d={d}
                      fill="none"
                      stroke={
                        active
                          ? accent
                          : isDark
                            ? 'rgba(255,255,255,0.16)'
                            : 'rgba(24,25,31,0.16)'
                      }
                      strokeWidth={active ? 2.4 : 1.15}
                      strokeDasharray={active ? 'none' : '4 5'}
                    />
                    {active && (
                      <circle r={4.2} fill={accent} filter="url(#nova-energy-glow)">
                        <animateMotion
                          dur={`${1.35 + (i % 3) * 0.22}s`}
                          repeatCount="indefinite"
                          path={d}
                        />
                      </circle>
                    )}
                  </g>
                );
              })}
            </g>
          </svg>

          {/* Layer 2: Crisp Frosted HTML Neural Glass Overlay (Zero SVG text truncation!) */}
          <div
            className="pointer-events-none absolute inset-0 origin-top-left"
            style={{ transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})` }}
          >
            {/* Active Prompt Origin Pill */}
            {activeQuery && (
              <div
                className="nova-glass-island absolute -translate-x-1/2 rounded-full px-3.5 py-1 text-[11px] font-medium"
                style={{
                  left: `${VIEW_W / 2}px`,
                  top: '8px',
                  maxWidth: '460px',
                  borderColor: activeHits.length > 0 ? 'var(--accent)' : 'var(--border-hairline)',
                  color: 'var(--text-primary)',
                }}
              >
                <span className="mr-1.5 font-mono text-[9.5px] uppercase" style={{ color: 'var(--accent)' }}>
                  {dict.queryOriginLabel}
                </span>
                <span className="truncate">{activeQuery.length > 52 ? `${activeQuery.slice(0, 50)}…` : activeQuery}</span>
              </div>
            )}

            {/* Trigger Concept Capsules Clustered Above Each Scene */}
            {positionedTriggers.map((tp) => (
              <div
                key={`pill-${tp.targetId}-${tp.label}`}
                className="absolute -translate-x-1/2 -translate-y-1/2 whitespace-nowrap rounded-full border px-2.5 py-0.5 text-[11px] font-medium transition-all"
                style={{
                  left: `${tp.x}px`,
                  top: `${tp.y}px`,
                  borderColor: tp.active ? 'var(--accent)' : 'var(--border-hairline)',
                  backgroundColor: tp.active ? 'var(--accent-soft)' : 'var(--bg-glass)',
                  color: tp.active ? 'var(--accent)' : 'var(--text-muted)',
                  boxShadow: tp.active ? '0 0 18px -4px var(--accent-glow)' : 'none',
                }}
              >
                #{tp.label}
              </div>
            ))}

            {/* Draggable Frosted Neural Glass Scene & Atom Cards */}
            {renderNodes.map((sn) => {
              const { node, x, y, w, h } = sn;
              const isRecalled = hitUris.has(node.uri);
              const isSelected = selectedNodeId === node.id;
              const isL2 = node.layer === 'L2';
              const dimmed =
                (hoveredId !== null && !neighbors.get(hoveredId)?.has(node.id)) ||
                (activeHits.length > 0 && !isRecalled && !isSelected && hoveredId === null);

              const kindLabel = localizeKindBadge(node.kind, dict);
              const badgeText = isL2
                ? dict.graphBadgeScene
                : node.decay_exempt
                  ? `${dict.graphBadgeSafeguard} · ${kindLabel}`
                  : kindLabel;

              return (
                <div
                  key={node.id}
                  data-recalled={isRecalled ? 'true' : 'false'}
                  data-safeguard={node.decay_exempt ? 'true' : 'false'}
                  data-selected={isSelected ? 'true' : 'false'}
                  onPointerDown={(e) => handleNodePointerDown(e, node.id)}
                  onClick={(e) => {
                    e.stopPropagation();
                    if (!dragRef.current?.moved && onSelectNode) onSelectNode(node);
                  }}
                  onMouseEnter={() => setHoveredId(node.id)}
                  onMouseLeave={() => setHoveredId(null)}
                  className="nova-node-card pointer-events-auto absolute flex flex-col justify-between rounded-2xl px-3.5 py-2.5 cursor-grab active:cursor-grabbing"
                  style={{
                    left: `${x - w / 2}px`,
                    top: `${y - h / 2}px`,
                    width: `${w}px`,
                    minHeight: `${h}px`,
                    opacity: dimmed ? 0.48 : 1,
                  }}
                >
                  {isRecalled && (
                    <span
                      className="sonar-ring-card pointer-events-none absolute -inset-1 rounded-[18px] border"
                      style={{ borderColor: 'var(--accent)' }}
                    />
                  )}

                  <div className="flex items-center justify-between gap-1.5">
                    <span
                      className="inline-flex items-center gap-1 text-[9.5px] font-bold tracking-wider uppercase"
                      style={{
                        color: isRecalled
                          ? 'var(--accent)'
                          : node.decay_exempt
                            ? 'var(--amber)'
                            : 'var(--text-muted)',
                      }}
                    >
                      {nodeIcon(node)}
                      <span>{badgeText}</span>
                    </span>
                    {node.decay_exempt && (
                      <Pin className="h-3 w-3 shrink-0" style={{ color: 'var(--amber)' }} />
                    )}
                  </div>

                  <div
                    className="mt-1 line-clamp-2 text-[13px] font-semibold leading-snug"
                    style={{ color: 'var(--text-primary)' }}
                  >
                    {node.label}
                  </div>

                  <div
                    className="mt-1 line-clamp-1 text-[10.5px]"
                    style={{ color: 'var(--text-secondary)' }}
                  >
                    {showXRay
                      ? `${node.layer} · salience ${node.salience.toFixed(2)}`
                      : node.decay_exempt
                        ? dict.pinnedSafeguard
                        : node.summary}
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </div>

      {/* Matched Context Highlights Strip */}
      {activeHits.length > 0 && !compact && (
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
                      className="shrink-0 rounded-full px-2 py-0.5 font-mono text-[10px] tabular-nums"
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
                      className="mt-1.5 grid grid-cols-4 gap-1.5 font-mono text-[10px] tabular-nums"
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
