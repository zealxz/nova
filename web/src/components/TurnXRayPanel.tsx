import React, { useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { Activity, ChevronDown, ChevronRight, Cpu, ShieldCheck, Sparkles } from 'lucide-react';
import type { RecallSignalBreakdown } from '../types';

interface TurnXRayProps {
  elapsedMs: number;
  hits: RecallSignalBreakdown[];
  cacheHitPct: number;
  reasoning?: string | null;
  tainted?: boolean;
}

export const TurnXRayPanel: React.FC<TurnXRayProps> = ({
  elapsedMs,
  hits,
  cacheHitPct,
  reasoning,
  tainted,
}) => {
  const [open, setOpen] = useState(false);

  return (
    <div className="mb-2 rounded-lg border hairline bg-[#10141d]/80 text-xs">
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        className="flex w-full items-center justify-between gap-2 px-3 py-1.5 text-left text-zinc-400 hover:text-zinc-200"
      >
        <span className="flex flex-wrap items-center gap-2">
          {open ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronRight className="h-3.5 w-3.5" />}
          <Activity className="h-3.5 w-3.5 text-teal-400" />
          <span className="font-medium text-zinc-300">Turn X-Ray</span>
          <span className="font-mono text-[11px] text-zinc-400">
            {(elapsedMs / 1000).toFixed(2)}s
          </span>
          <span className="text-zinc-600">·</span>
          <span className="text-teal-300">召回 {hits.length} 项</span>
          <span className="text-zinc-600">·</span>
          <span className="font-mono text-[11px] text-emerald-300">
            缓存命中 {cacheHitPct.toFixed(0)}%
          </span>
          {tainted && (
            <span className="rounded bg-amber-500/15 px-1.5 py-0.5 text-[10px] text-amber-300">
              tainted
            </span>
          )}
        </span>
      </button>

      <AnimatePresence initial={false}>
        {open && (
          <motion.div
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: 'auto', opacity: 1 }}
            exit={{ height: 0, opacity: 0 }}
            transition={{ type: 'spring', stiffness: 320, damping: 32 }}
            className="overflow-hidden border-t hairline"
          >
            <div className="space-y-2.5 p-3">
              {hits.length > 0 && (
                <div className="space-y-1.5">
                  <div className="flex items-center gap-1.5 text-[11px] font-medium text-teal-300">
                    <Sparkles className="h-3 w-3" /> 预召回上下文（四路 RRF 得分）
                  </div>
                  {hits.map((h) => (
                    <div
                      key={h.target_uri}
                      className="flex flex-wrap items-center justify-between gap-2 rounded-md bg-black/30 px-2.5 py-1.5 font-mono text-[11px]"
                    >
                      <span className="text-zinc-200">
                        [{h.layer}] {h.title}
                      </span>
                      <span className="text-zinc-400">
                        FTS {h.fts_score.toFixed(3)} | VEC {h.vec_score.toFixed(3)} | GRP{' '}
                        {h.graph_score.toFixed(3)} | 总 {h.final_score.toFixed(4)}
                      </span>
                    </div>
                  ))}
                </div>
              )}

              {reasoning && (
                <div className="space-y-1">
                  <div className="flex items-center gap-1.5 text-[11px] font-medium text-zinc-400">
                    <Cpu className="h-3 w-3" /> 保留思考链（reasoning_content）
                  </div>
                  <p className="max-h-36 overflow-y-auto whitespace-pre-wrap rounded-md bg-black/30 p-2 text-[11px] leading-relaxed text-zinc-400">
                    {reasoning}
                  </p>
                </div>
              )}

              <div className="flex items-center gap-1.5 text-[11px] text-zinc-500">
                <ShieldCheck className="h-3 w-3 text-emerald-400" />
                Hot 静态前缀跨轮未变更，保护上游 Prompt Cache 连续命中。
              </div>
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
};
