import React, { useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { ChevronDown, ChevronRight, Cpu, Sparkles } from 'lucide-react';
import { localizeHit, type Dict, type Locale } from '../i18n';
import type { RecallSignalBreakdown } from '../types';

interface TurnXRayProps {
  elapsedMs: number;
  hits: RecallSignalBreakdown[];
  cacheHitPct: number;
  reasoning?: string | null;
  showXRay: boolean;
  locale: Locale;
  dict: Dict;
}

export const TurnXRayPanel: React.FC<TurnXRayProps> = ({
  elapsedMs,
  hits,
  cacheHitPct,
  reasoning,
  showXRay,
  locale,
  dict,
}) => {
  const [open, setOpen] = useState(false);

  return (
    <div className="mb-2.5 overflow-hidden rounded-xl border hairline text-xs" style={{ backgroundColor: 'var(--bg-input)' }}>
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        className="flex w-full items-center justify-between gap-2 px-3 py-1.5 text-left transition hover:bg-white/5"
        style={{ color: 'var(--text-secondary)' }}
      >
        <span className="flex flex-wrap items-center gap-2">
          {open ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronRight className="h-3.5 w-3.5" />}
          <Sparkles className="h-3.5 w-3.5" style={{ color: 'var(--accent)' }} />
          <span className="font-medium" style={{ color: 'var(--text-primary)' }}>
            {hits.length > 0 ? `${hits.length} ${dict.xrayMemoryUsed}` : dict.xrayNoMemory}
          </span>
          {elapsedMs > 0 && (
            <span className="font-mono text-[11px]" style={{ color: 'var(--text-muted)' }}>
              {(elapsedMs / 1000).toFixed(2)}s
            </span>
          )}
          {showXRay && cacheHitPct > 0 && (
            <span
              className="rounded-full px-1.5 py-0.5 font-mono text-[10px]"
              style={{ backgroundColor: 'var(--accent-soft)', color: 'var(--accent)' }}
            >
              {dict.xrayCacheHit} {cacheHitPct.toFixed(0)}%
            </span>
          )}
        </span>
        <span className="text-[11px]" style={{ color: 'var(--text-muted)' }}>
          {dict.xrayToggle}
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
                  {hits.map((raw) => {
                    const h = localizeHit(raw, locale);
                    return (
                    <div
                      key={h.target_uri}
                      className="flex flex-wrap items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-[11px]"
                      style={{ backgroundColor: 'var(--bg-surface)' }}
                    >
                      <span className="font-medium" style={{ color: 'var(--text-primary)' }}>
                        {h.title}
                      </span>
                      {showXRay ? (
                        <span className="font-mono text-[10px]" style={{ color: 'var(--text-muted)' }}>
                          FTS {h.fts_score.toFixed(2)} · VEC {h.vec_score.toFixed(2)} · GRP {h.graph_score.toFixed(2)} · {h.final_score.toFixed(4)}
                        </span>
                      ) : (
                        <span className="text-[10px]" style={{ color: 'var(--accent)' }}>
                          {h.layer === 'L2' ? dict.sceneBadge : dict.memoryBadge}
                        </span>
                      )}
                    </div>
                    );
                  })}
                </div>
              )}

              {reasoning && (
                <div className="space-y-1">
                  <div
                    className="flex items-center gap-1.5 text-[11px] font-medium"
                    style={{ color: 'var(--text-secondary)' }}
                  >
                    <Cpu className="h-3 w-3" /> {dict.thinkingLabel}
                  </div>
                  <p
                    className="max-h-40 overflow-y-auto whitespace-pre-wrap rounded-lg p-2.5 text-[11px] leading-relaxed"
                    style={{ backgroundColor: 'var(--bg-surface)', color: 'var(--text-secondary)' }}
                  >
                    {reasoning}
                  </p>
                </div>
              )}
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
};
