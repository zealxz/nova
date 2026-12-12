import React, { useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { Code2, Copy, Check, Eye, FileText, ShieldAlert, CheckCircle2, XCircle } from 'lucide-react';
import type { Artifact, L3Proposal, PendingApproval } from '../types';

interface ArtifactCanvasProps {
  artifact: Artifact | null;
  approvals: PendingApproval[];
  proposals: L3Proposal[];
  onDecideApproval: (id: string, approved: boolean) => void;
  onResolveProposal: (id: string, approved: boolean) => void;
}

export const ArtifactCanvas: React.FC<ArtifactCanvasProps> = ({
  artifact,
  approvals,
  proposals,
  onDecideApproval,
  onResolveProposal,
}) => {
  const [viewMode, setViewMode] = useState<'preview' | 'source'>('preview');
  const [copied, setCopied] = useState(false);

  const pendingProposals = proposals.filter((p) => p.status === 'pending');

  const handleCopy = async () => {
    if (!artifact) return;
    try {
      await navigator.clipboard.writeText(artifact.content);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // ignore clipboard errors in restricted contexts
    }
  };

  return (
    <aside className="flex h-full flex-col border-l hairline bg-[#0d1017]">
      <div className="flex items-center justify-between border-b hairline px-4 py-3">
        <div className="flex items-center gap-2 text-xs font-semibold tracking-wide text-zinc-200 uppercase">
          <FileText className="h-3.5 w-3.5 text-teal-400" />
          Artifact & Governance Canvas
        </div>
        {artifact && (
          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={() => setViewMode(viewMode === 'preview' ? 'source' : 'preview')}
              className="inline-flex items-center gap-1 rounded-md border hairline px-2 py-1 text-[11px] text-zinc-300 hover:bg-white/5"
            >
              {viewMode === 'preview' ? <Code2 className="h-3 w-3" /> : <Eye className="h-3 w-3" />}
              {viewMode === 'preview' ? '源码' : '预览'}
            </button>
            <button
              type="button"
              onClick={handleCopy}
              className="inline-flex items-center gap-1 rounded-md border hairline px-2 py-1 text-[11px] text-zinc-300 hover:bg-white/5"
            >
              {copied ? <Check className="h-3 w-3 text-teal-400" /> : <Copy className="h-3 w-3" />}
              {copied ? '已复制' : '复制'}
            </button>
          </div>
        )}
      </div>

      <div className="scrollbar-thin flex-1 space-y-4 overflow-y-auto p-4">
        {/* Live taintgate & external side-effect HITL approval cards */}
        <AnimatePresence>
          {approvals.map((apr) => (
            <motion.div
              key={apr.approval_id}
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -6 }}
              className="rounded-xl border border-amber-500/35 bg-amber-500/10 p-3.5 text-xs"
            >
              <div className="flex items-center gap-2 font-semibold text-amber-300">
                <ShieldAlert className="h-4 w-4" />
                {apr.tainted ? 'TaintGate 污点升级审批' : '外部副作用确认'} · {apr.tool_name}
              </div>
              <p className="mt-1.5 leading-relaxed text-zinc-300">{apr.reason}</p>
              <pre className="mt-2 overflow-x-auto rounded-lg bg-black/40 p-2 font-mono text-[11px] text-zinc-400">
                {apr.arguments_preview}
              </pre>
              <div className="mt-3 flex gap-2">
                <button
                  type="button"
                  onClick={() => onDecideApproval(apr.approval_id, true)}
                  className="inline-flex items-center gap-1 rounded-lg bg-teal-500 px-3 py-1.5 text-xs font-medium text-zinc-950 hover:bg-teal-400"
                >
                  <CheckCircle2 className="h-3.5 w-3.5" /> 批准执行
                </button>
                <button
                  type="button"
                  onClick={() => onDecideApproval(apr.approval_id, false)}
                  className="inline-flex items-center gap-1 rounded-lg border border-zinc-700 px-3 py-1.5 text-xs font-medium text-zinc-300 hover:bg-white/5"
                >
                  <XCircle className="h-3.5 w-3.5" /> 拒绝
                </button>
              </div>
            </motion.div>
          ))}
        </AnimatePresence>

        {/* Pending L3 Hot memory diff proposals */}
        {pendingProposals.length > 0 && (
          <div className="space-y-2.5">
            <div className="text-[11px] font-medium text-zinc-400">
              待审 L3 Hot 变更提案 ({pendingProposals.length})
            </div>
            {pendingProposals.map((prop) => (
              <div
                key={prop.id}
                className="rounded-xl border hairline bg-[#121620] p-3.5 text-xs"
              >
                <div className="flex items-center justify-between">
                  <span className="font-mono text-[11px] text-teal-300">{prop.target_file}</span>
                  <span className="rounded bg-amber-500/15 px-1.5 py-0.5 text-[10px] text-amber-300">
                    需人工确认
                  </span>
                </div>
                <div className="mt-1 font-medium text-zinc-100">{prop.diff_summary}</div>
                <p className="mt-1 text-zinc-400">{prop.rationale}</p>
                <pre className="mt-2 whitespace-pre-wrap rounded-lg border border-teal-500/20 bg-teal-500/5 p-2 font-mono text-[11px] text-teal-200">
                  + {prop.proposed_content}
                </pre>
                <div className="mt-2.5 flex gap-2">
                  <button
                    type="button"
                    onClick={() => onResolveProposal(prop.id, true)}
                    className="rounded-md bg-teal-500 px-2.5 py-1 text-[11px] font-medium text-zinc-950 hover:bg-teal-400"
                  >
                    合入 {prop.target_file}
                  </button>
                  <button
                    type="button"
                    onClick={() => onResolveProposal(prop.id, false)}
                    className="rounded-md border hairline px-2.5 py-1 text-[11px] text-zinc-300 hover:bg-white/5"
                  >
                    驳回
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}

        {/* Active side-by-side Artifact view */}
        {artifact ? (
          <div className="rounded-xl border hairline bg-[#10131a]">
            <div className="border-b hairline px-3.5 py-2.5">
              <div className="text-xs font-semibold text-zinc-100">{artifact.title}</div>
              <div className="mt-0.5 font-mono text-[10px] text-zinc-500">
                {artifact.kind} · {artifact.id}
              </div>
            </div>
            <div className="p-3.5">
              {viewMode === 'source' ? (
                <pre className="overflow-x-auto whitespace-pre-wrap font-mono text-xs leading-relaxed text-zinc-300">
                  {artifact.content}
                </pre>
              ) : (
                <div className="space-y-2 whitespace-pre-wrap text-xs leading-relaxed text-zinc-200">
                  {artifact.content}
                </div>
              )}
            </div>
          </div>
        ) : (
          <div className="rounded-xl border border-dashed hairline p-5 text-center text-xs leading-relaxed text-zinc-500">
            对话生成的 Mermaid 架构图、HTML 交互稿、长篇寓言与宏观周报将自动呈现在此双栏画布中，支持源码与预览即时切换。
          </div>
        )}
      </div>
    </aside>
  );
};
