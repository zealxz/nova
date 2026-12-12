import React, { useMemo, useState } from 'react';
import { motion } from 'framer-motion';
import { ShieldCheck, Sparkles, Layers } from 'lucide-react';
import type { GraphNodeView, GraphSnapshot, RecallSignalBreakdown } from '../types';

interface MemoryGraphProps {
  graph: GraphSnapshot;
  activeHits: RecallSignalBreakdown[];
  onSelectNode: (node: GraphNodeView) => void;
  selectedNodeId: string | null;
}

interface PositionedNode {
  node: GraphNodeView;
  x: number;
  y: number;
}

export const MemoryGraph: React.FC<MemoryGraphProps> = ({
  graph,
  activeHits,
  onSelectNode,
  selectedNodeId,
}) => {
  const [hoveredId, setHoveredId] = useState<string | null>(null);

  const hitUris = useMemo(() => new Set(activeHits.map((h) => h.target_uri)), [activeHits]);

  // Deterministic two-tier spatial layout: L2 Living Scenes in upper orbit, L1 Bi-Temporal Atoms below
  const layout = useMemo(() => {
    const scenes = graph.nodes.filter((n) => n.layer === 'L2');
    const atoms = graph.nodes.filter((n) => n.layer !== 'L2');
    const width = 760;
    const positioned: PositionedNode[] = [];
    const byId = new Map<string, PositionedNode>();

    scenes.forEach((node, idx) => {
      const x = ((idx + 1) / (scenes.length + 1)) * width;
      const y = 92;
      const p = { node, x, y };
      positioned.push(p);
      byId.set(node.id, p);
    });

    atoms.forEach((node, idx) => {
      const row = Math.floor(idx / 4);
      const col = idx % 4;
      const colsInRow = Math.min(4, atoms.length - row * 4);
      const x = ((col + 1) / (colsInRow + 1)) * width;
      const y = 235 + row * 112;
      const p = { node, x, y };
      positioned.push(p);
      byId.set(node.id, p);
    });

    const links: Array<{ x1: number; y1: number; x2: number; y2: number; relation: string; active: boolean }> = [];
    for (const edge of graph.edges) {
      const src = byId.get(edge.source_key);
      const dst = byId.get(edge.target_id);
      if (src && dst) {
        const active = hitUris.has(src.node.uri) || hitUris.has(dst.node.uri);
        const srcHalfH = src.node.layer === 'L2' ? 30 : 33;
        const dstHalfH = dst.node.layer === 'L2' ? 30 : 33;
        const y1 = src.y < dst.y ? src.y + srcHalfH : src.y - srcHalfH;
        const y2 = src.y < dst.y ? dst.y - dstHalfH : dst.y + dstHalfH;
        links.push({
          x1: src.x,
          y1,
          x2: dst.x,
          y2,
          relation: edge.relation,
          active,
        });
      }
    }

    const rawTriggers: Array<{ label: string; active: boolean }> = [];
    const seenTriggers = new Set<string>();
    for (const edge of graph.edges) {
      if (edge.relation === 'triggers' && !seenTriggers.has(edge.source_key)) {
        const dst = byId.get(edge.target_id);
        if (dst && rawTriggers.length < 7) {
          seenTriggers.add(edge.source_key);
          rawTriggers.push({
            label: edge.source_key,
            active: hitUris.has(dst.node.uri),
          });
        }
      }
    }
    const triggerBadges = rawTriggers.map((tb, idx) => ({
      label: tb.label,
      x: ((idx + 1) / (rawTriggers.length + 1)) * width,
      y: 26,
      active: tb.active,
    }));

    const height = Math.max(360, 260 + Math.ceil(atoms.length / 4) * 112);
    return { positioned, links, triggerBadges, width, height };
  }, [graph, hitUris]);

  if (graph.nodes.length === 0) {
    return (
      <div className="flex h-72 flex-col items-center justify-center rounded-xl border hairline bg-[#10131a] text-sm text-zinc-400">
        <Layers className="mb-2 h-5 w-5 text-zinc-500" />
        暂无记忆节点，发送对话或执行 `nova init --seed-demo` 初始化记忆图谱。
      </div>
    );
  }

  return (
    <div className="relative overflow-hidden rounded-xl border hairline bg-[#0c0f15] bg-grid-subtle">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b hairline bg-[#10131a]/90 px-4 py-2.5 text-xs text-zinc-400">
        <div className="flex items-center gap-2 font-medium text-zinc-200">
          <Sparkles className="h-3.5 w-3.5 text-teal-400" />
          Inspectable Brain · 实时四层记忆图谱
        </div>
        <div className="flex items-center gap-4">
          <span className="flex items-center gap-1.5">
            <span className="h-2 w-2 rounded-full bg-teal-400" /> L2 场景 / 命中脉冲
          </span>
          <span className="flex items-center gap-1.5">
            <span className="h-2 w-2 rounded-full bg-amber-400" /> 硬约束免疫衰减
          </span>
          <span className="flex items-center gap-1.5">
            <span className="h-2 w-2 rounded-full bg-zinc-400" /> L1 原子记忆
          </span>
        </div>
      </div>

      <div className="min-w-0 overflow-hidden p-2 sm:p-3">
        <svg
          viewBox={`0 0 ${layout.width} ${layout.height}`}
          className="block h-auto w-full"
          role="img"
          aria-label="Nova Living Memory Graph"
        >
          {/* Trigger concept badges -> L2 Scenes */}
          {layout.triggerBadges.map((tb, i) => (
            <g key={`tb-${i}`}>
              <rect
                x={tb.x - 36}
                y={tb.y - 11}
                width={72}
                height={22}
                rx={11}
                fill={tb.active ? 'rgba(45, 212, 191, 0.16)' : 'rgba(255,255,255,0.04)'}
                stroke={tb.active ? '#2dd4bf' : 'rgba(255,255,255,0.12)'}
                strokeWidth={1}
              />
              <text
                x={tb.x}
                y={tb.y + 4}
                textAnchor="middle"
                fontSize="10"
                fill={tb.active ? '#5eead4' : '#a1a1aa'}
              >
                #{tb.label}
              </text>
            </g>
          ))}

          {/* Synthesis & relation edges (anchored to card borders) */}
          {layout.links.map((lk, i) => {
            const midY = (lk.y1 + lk.y2) / 2;
            const d = `M ${lk.x1} ${lk.y1} C ${lk.x1} ${midY}, ${lk.x2} ${midY}, ${lk.x2} ${lk.y2}`;
            return (
              <motion.path
                key={`lk-${i}`}
                d={d}
                fill="none"
                stroke={lk.active ? '#2dd4bf' : 'rgba(255,255,255,0.16)'}
                strokeWidth={lk.active ? 2 : 1.2}
                strokeDasharray={lk.active ? 'none' : '4 4'}
                initial={{ opacity: 0.35 }}
                animate={{ opacity: lk.active ? 0.95 : 0.55 }}
                transition={{ duration: 0.35 }}
              />
            );
          })}

          {/* Memory nodes */}
          {layout.positioned.map(({ node, x, y }) => {
            const isRecalled = hitUris.has(node.uri);
            const isSelected = selectedNodeId === node.id;
            const isHovered = hoveredId === node.id;
            const isL2 = node.layer === 'L2';
            const strokeColor = isRecalled
              ? '#2dd4bf'
              : node.decay_exempt
                ? '#f59e0b'
                : isSelected
                  ? '#e4e4e7'
                  : 'rgba(255,255,255,0.16)';
            const fillColor = isRecalled
              ? 'rgba(20, 184, 166, 0.16)'
              : isL2
                ? 'rgba(30, 41, 59, 0.85)'
                : '#131720';
            const cardW = isL2 ? 204 : 164;
            const cardH = isL2 ? 60 : 66;

            return (
              <g
                key={node.id}
                transform={`translate(${x - cardW / 2}, ${y - cardH / 2})`}
                className={`cursor-pointer transition-transform ${isRecalled ? 'node-recalled' : ''}`}
                onClick={() => onSelectNode(node)}
                onMouseEnter={() => setHoveredId(node.id)}
                onMouseLeave={() => setHoveredId(null)}
              >
                <rect
                  width={cardW}
                  height={cardH}
                  rx={12}
                  fill={fillColor}
                  stroke={strokeColor}
                  strokeWidth={isRecalled || isSelected || isHovered ? 1.8 : 1}
                />
                <text
                  x={12}
                  y={20}
                  fontSize="10"
                  fontWeight="600"
                  fill={isRecalled ? '#5eead4' : node.decay_exempt ? '#fbbf24' : '#94a3b8'}
                >
                  {node.layer} · {node.kind.toUpperCase()}
                  {node.decay_exempt ? ' · 免疫衰减' : ''}
                </text>
                <text x={12} y={39} fontSize="12" fontWeight="600" fill="#f4f4f5">
                  {node.label.length > 13 ? `${node.label.slice(0, 12)}…` : node.label}
                </text>
                <text x={12} y={54} fontSize="9.5" fill="#71717a">
                  salience {node.salience.toFixed(2)}
                </text>
              </g>
            );
          })}
        </svg>
      </div>

      {activeHits.length > 0 && (
        <div className="border-t hairline bg-[#10131a]/95 px-4 py-3">
          <div className="mb-2 flex items-center gap-1.5 text-xs font-medium text-teal-300">
            <ShieldCheck className="h-3.5 w-3.5" />
            四路并行召回得分拆解（RRF × Salience）
          </div>
          <div className="grid gap-2 md:grid-cols-2">
            {activeHits.map((hit) => (
              <div
                key={hit.target_uri}
                className="rounded-lg border hairline bg-[#0c0f15] px-3 py-2 text-xs"
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="truncate font-medium text-zinc-100">
                    [{hit.layer}] {hit.title}
                  </span>
                  <span className="font-mono text-[11px] text-teal-300">
                    {hit.final_score.toFixed(4)}
                  </span>
                </div>
                <div className="mt-1.5 grid grid-cols-4 gap-1.5 font-mono text-[10px] text-zinc-400">
                  <div>FTS {hit.fts_score.toFixed(3)}</div>
                  <div>VEC {hit.vec_score.toFixed(3)}</div>
                  <div>GRP {hit.graph_score.toFixed(3)}</div>
                  <div>TMP {hit.temporal_score.toFixed(3)}</div>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
};
