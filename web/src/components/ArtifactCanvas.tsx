import React, { useMemo, useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import {
  Brain,
  Code2,
  Copy,
  Check,
  Eye,
  FileText,
  ShieldAlert,
  CheckCircle2,
  XCircle,
} from 'lucide-react';
import {
  localizeGraphSnapshot,
  localizeHit,
  localizeProposal,
  type Dict,
  type Locale,
} from '../i18n';
import type {
  Artifact,
  GraphSnapshot,
  L3Proposal,
  PendingApproval,
  RecallSignalBreakdown,
} from '../types';
import { MarkdownArticle } from './MarkdownArticle';
import { MemoryGraph } from './MemoryGraph';
import { MermaidDiagram } from './MermaidDiagram';

interface ArtifactCanvasProps {
  artifact: Artifact | null;
  approvals: PendingApproval[];
  proposals: L3Proposal[];
  graph: GraphSnapshot;
  activeHits: RecallSignalBreakdown[];
  activeQuery?: string;
  highlightNodeIds?: string[];
  recallLatencyMs?: number | null;
  showXRay: boolean;
  theme: 'dark' | 'light';
  locale: Locale;
  dict: Dict;
  onDecideApproval: (id: string, approved: boolean) => void;
  onResolveProposal: (id: string, approved: boolean) => void;
  onOpenFullBrain?: () => void;
}

export const ArtifactCanvas: React.FC<ArtifactCanvasProps> = ({
  artifact,
  approvals,
  proposals,
  graph,
  activeHits,
  activeQuery,
  highlightNodeIds = [],
  recallLatencyMs = null,
  showXRay,
  theme,
  locale,
  dict,
  onDecideApproval,
  onResolveProposal,
  onOpenFullBrain,
}) => {
  const [viewMode, setViewMode] = useState<'preview' | 'source'>('preview');
  const [copied, setCopied] = useState(false);

  const pendingProposals = useMemo(
    () => proposals.filter((p) => p.status === 'pending').map((p) => localizeProposal(p, locale)),
    [proposals, locale]
  );
  const localizedGraph = useMemo(() => localizeGraphSnapshot(graph, locale), [graph, locale]);

  const handleCopy = async () => {
    if (!artifact) return;
    try {
      await navigator.clipboard.writeText(artifact.content);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // ignore clipboard errors
    }
  };

  return (
    <aside className="nova-rail flex h-full flex-col border-l hairline">
      <div className="flex items-center justify-between border-b hairline px-4 py-3">
        <div
          className="flex items-center gap-2 text-xs font-semibold tracking-wide uppercase"
          style={{ color: 'var(--text-primary)' }}
        >
          <FileText className="h-3.5 w-3.5" style={{ color: 'var(--accent)' }} />
          <span>{dict.canvasTitle}</span>
        </div>
        {artifact && (
          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={() => setViewMode(viewMode === 'preview' ? 'source' : 'preview')}
              className="inline-flex items-center gap-1 rounded-md border hairline px-2 py-1 text-[11px] transition hover:bg-white/10"
              style={{ color: 'var(--text-secondary)' }}
            >
              {viewMode === 'preview' ? <Code2 className="h-3 w-3" /> : <Eye className="h-3 w-3" />}
              {viewMode === 'preview' ? dict.source : dict.preview}
            </button>
            <button
              type="button"
              onClick={handleCopy}
              className="inline-flex items-center gap-1 rounded-md border hairline px-2 py-1 text-[11px] transition hover:bg-white/10"
              style={{ color: 'var(--text-secondary)' }}
            >
              {copied ? (
                <Check className="h-3 w-3" style={{ color: 'var(--accent)' }} />
              ) : (
                <Copy className="h-3 w-3" />
              )}
              {copied ? dict.copied : dict.copy}
            </button>
          </div>
        )}
      </div>

      <div className="scrollbar-thin flex-1 space-y-4 overflow-y-auto p-4">
        {/* Live Memory Pulse Companion Graph synchronized in real time with Chat */}
        {localizedGraph.nodes.length > 0 && (
          <section className="space-y-2">
            <div className="flex items-center justify-between gap-2 text-[11px]">
              <button
                type="button"
                onClick={onOpenFullBrain}
                className="inline-flex items-center gap-1.5 font-semibold transition hover:opacity-80"
                style={{ color: 'var(--text-primary)' }}
              >
                <Brain className="h-3.5 w-3.5" style={{ color: 'var(--accent)' }} />
                <span>{dict.liveContextTitle}</span>
              </button>
              {recallLatencyMs !== null && (
                <span
                  className="rounded-full px-2 py-0.5 font-mono text-[10px] tabular-nums"
                  style={{ backgroundColor: 'var(--accent-soft)', color: 'var(--accent)' }}
                >
                  {activeHits.length > 0
                    ? `${activeHits.length} ${dict.xrayMemoryUsed} · ${recallLatencyMs} ms`
                    : `0 ms`}
                </span>
              )}
            </div>

            <MemoryGraph
              graph={localizedGraph}
              activeHits={activeHits}
              activeQuery={activeQuery}
              highlightNodeIds={highlightNodeIds}
              theme={theme}
              locale={locale}
              showXRay={showXRay}
              dict={dict}
              compact
              onSelectNode={onOpenFullBrain ? () => onOpenFullBrain() : undefined}
            />

            {activeHits.length > 0 ? (
              <div className="space-y-1.5">
                {activeHits.map((raw) => {
                  const h = localizeHit(raw, locale);
                  return (
                    <div
                      key={h.target_uri}
                      className="nova-elevated flex items-center justify-between gap-2 rounded-xl px-2.5 py-1.5 text-[11px]"
                    >
                      <span className="truncate font-medium" style={{ color: 'var(--text-primary)' }}>
                        {h.title}
                      </span>
                      <span
                        className="shrink-0 rounded-full px-1.5 py-0.5 font-mono text-[10px]"
                        style={{ backgroundColor: 'var(--accent-soft)', color: 'var(--accent)' }}
                      >
                        {h.layer === 'L2' ? dict.sceneBadge : dict.memoryBadge}
                      </span>
                    </div>
                  );
                })}
              </div>
            ) : (
              <p className="text-[11px] leading-relaxed" style={{ color: 'var(--text-muted)' }}>
                {dict.liveContextIdle}
              </p>
            )}
          </section>
        )}

        {/* Live taintgate & external side-effect HITL approval cards */}
        <AnimatePresence>
          {approvals.map((apr) => (
            <motion.div
              key={apr.approval_id}
              initial={{ opacity: 0, y: 8, scale: 0.98 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: -6, scale: 0.98 }}
              className="rounded-xl border p-3.5 text-xs"
              style={{
                borderColor: 'var(--amber)',
                backgroundColor: 'var(--amber-soft)',
              }}
            >
              <div className="flex items-center gap-2 font-semibold" style={{ color: 'var(--amber)' }}>
                <ShieldAlert className="h-4 w-4 shrink-0" />
                <span>
                  {dict.pendingApprovals} · {apr.tool_name}
                </span>
              </div>
              <p className="mt-1.5 leading-relaxed" style={{ color: 'var(--text-primary)' }}>
                {apr.reason}
              </p>
              <pre
                className="mt-2 overflow-x-auto rounded-lg p-2 font-mono text-[11px]"
                style={{ backgroundColor: 'var(--code-bg)', color: 'var(--text-secondary)' }}
              >
                {apr.arguments_preview}
              </pre>
              <div className="mt-3 flex gap-2">
                <button
                  type="button"
                  onClick={() => onDecideApproval(apr.approval_id, true)}
                  className="inline-flex items-center gap-1 rounded-lg px-3 py-1.5 text-xs font-semibold transition hover:opacity-90"
                  style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
                >
                  <CheckCircle2 className="h-3.5 w-3.5" /> {dict.approve}
                </button>
                <button
                  type="button"
                  onClick={() => onDecideApproval(apr.approval_id, false)}
                  className="inline-flex items-center gap-1 rounded-lg border hairline px-3 py-1.5 text-xs font-medium transition hover:bg-white/10"
                  style={{ color: 'var(--text-secondary)' }}
                >
                  <XCircle className="h-3.5 w-3.5" /> {dict.reject}
                </button>
              </div>
            </motion.div>
          ))}
        </AnimatePresence>

        {/* Pending L3 Hot memory suggestions */}
        {pendingProposals.length > 0 && (
          <div className="space-y-2.5">
            <div className="text-[11px] font-semibold" style={{ color: 'var(--text-secondary)' }}>
              {dict.pendingProposals} ({pendingProposals.length})
            </div>
            {pendingProposals.map((prop) => (
              <motion.div
                key={prop.id}
                layout
                initial={{ opacity: 0, y: 6 }}
                animate={{ opacity: 1, y: 0 }}
                className="nova-elevated rounded-xl p-3.5 text-xs"
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="font-mono text-[11px] font-medium" style={{ color: 'var(--accent)' }}>
                    {prop.target_file}
                  </span>
                </div>
                <div className="mt-1 font-medium" style={{ color: 'var(--text-primary)' }}>
                  {prop.diff_summary}
                </div>
                <p className="mt-1 leading-relaxed" style={{ color: 'var(--text-secondary)' }}>
                  {prop.rationale}
                </p>
                <pre
                  className="mt-2 whitespace-pre-wrap rounded-lg border hairline p-2 font-mono text-[11px]"
                  style={{ backgroundColor: 'var(--accent-soft)', color: 'var(--text-primary)' }}
                >
                  + {prop.proposed_content}
                </pre>
                <div className="mt-2.5 flex gap-2">
                  <button
                    type="button"
                    onClick={() => onResolveProposal(prop.id, true)}
                    className="rounded-lg px-2.5 py-1 text-[11px] font-semibold transition hover:opacity-90"
                    style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
                  >
                    {dict.mergeInto} {prop.target_file}
                  </button>
                  <button
                    type="button"
                    onClick={() => onResolveProposal(prop.id, false)}
                    className="rounded-lg border hairline px-2.5 py-1 text-[11px] transition hover:bg-white/10"
                    style={{ color: 'var(--text-secondary)' }}
                  >
                    {dict.dismiss}
                  </button>
                </div>
              </motion.div>
            ))}
          </div>
        )}

        {/* Active Side-by-Side Artifact Renderer */}
        {artifact && (
          <motion.div
            key={artifact.id}
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            className="nova-elevated overflow-hidden rounded-xl"
          >
            <div className="border-b hairline px-3.5 py-2.5">
              <div className="text-xs font-semibold" style={{ color: 'var(--text-primary)' }}>
                {artifact.title}
              </div>
              <div className="mt-0.5 font-mono text-[10px]" style={{ color: 'var(--text-muted)' }}>
                {artifact.kind}
              </div>
            </div>
            <div className="p-3.5">
              {viewMode === 'source' ? (
                <pre
                  className="overflow-x-auto whitespace-pre-wrap rounded-lg p-2.5 font-mono text-xs leading-relaxed"
                  style={{ backgroundColor: 'var(--code-bg)', color: 'var(--text-secondary)' }}
                >
                  {artifact.content}
                </pre>
              ) : artifact.kind === 'mermaid' ? (
                <MermaidDiagram code={artifact.content} theme={theme} dict={dict} />
              ) : artifact.kind === 'html' ? (
                <iframe
                  title={artifact.title}
                  sandbox="allow-scripts"
                  srcDoc={artifact.content}
                  className="h-96 w-full rounded-lg border hairline bg-white"
                />
              ) : (
                <MarkdownArticle markdown={artifact.content} theme={theme} dict={dict} />
              )}
            </div>
          </motion.div>
        )}
      </div>
    </aside>
  );
};
