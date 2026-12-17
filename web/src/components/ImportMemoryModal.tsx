import React, { useRef, useState } from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import {
  ArrowRight,
  CheckCircle2,
  FileJson,
  History,
  Sparkles,
  Upload,
  X,
} from 'lucide-react';
import { api } from '../api';
import { localizeKindBadge, type Dict, type Locale } from '../i18n';
import type { ImportEstimate, ImportReport } from '../types';

interface ImportMemoryModalProps {
  open: boolean;
  locale: Locale;
  dict: Dict;
  onClose: () => void;
  onImported: (report: ImportReport) => Promise<void>;
}

export const ImportMemoryModal: React.FC<ImportMemoryModalProps> = ({
  open,
  locale,
  dict,
  onClose,
  onImported,
}) => {
  const fileRef = useRef<HTMLInputElement | null>(null);
  const [dragging, setDragging] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [useLlm, setUseLlm] = useState(false);
  const [estimate, setEstimate] = useState<ImportEstimate | null>(null);
  const [report, setReport] = useState<ImportReport | null>(null);

  if (!open) return null;

  const runImport = async (payload: {
    content?: string;
    filename?: string;
    use_sample?: boolean;
  }) => {
    setBusy(true);
    setError('');
    try {
      const rep = await api.memoryImport({
        ...payload,
        format: 'auto',
        locale,
        use_llm: payload.use_sample ? false : useLlm,
        recent_days: 90,
      });
      setReport(rep);
      await onImported(rep);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Import failed');
    } finally {
      setBusy(false);
    }
  };

  const handleFile = async (file: File) => {
    if (file.size > 48 * 1024 * 1024) {
      setError(
        locale === 'zh'
          ? '单次网页导入上限 48 MiB，超大导出请改用命令行 nova import conversations.json。'
          : 'File exceeds 48 MiB web upload limit; for larger exports run "nova import conversations.json" via CLI.'
      );
      return;
    }
    const text = await file.text();
    try {
      const est = await api.memoryImportEstimate({
        content: text,
        filename: file.name,
        format: 'auto',
        recent_days: 90,
      });
      setEstimate(est);
    } catch {
      setEstimate(null);
    }
    await runImport({ content: text, filename: file.name, use_sample: false });
  };

  const onDrop = async (e: React.DragEvent) => {
    e.preventDefault();
    setDragging(false);
    const f = e.dataTransfer.files?.[0];
    if (f) await handleFile(f);
  };

  return (
    <AnimatePresence>
      <motion.div
        initial={{ opacity: 0 }}
        animate={{ opacity: 1 }}
        exit={{ opacity: 0 }}
        onClick={onClose}
        className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-md"
      >
        <motion.div
          initial={{ opacity: 0, y: 12, scale: 0.98 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={{ opacity: 0, y: 8, scale: 0.98 }}
          transition={{ type: 'spring', stiffness: 420, damping: 32 }}
          onClick={(e) => e.stopPropagation()}
          className="nova-surface max-h-[88vh] w-full max-w-2xl overflow-y-auto rounded-2xl p-6 scrollbar-thin"
        >
          <div className="flex items-start justify-between gap-3">
            <div>
              <div className="flex items-center gap-2">
                <Sparkles className="h-4 w-4" style={{ color: 'var(--accent)' }} />
                <h2 className="font-editorial text-xl font-semibold tracking-tight">
                  {dict.importModalTitle}
                </h2>
              </div>
              <p className="mt-1 text-xs leading-relaxed" style={{ color: 'var(--text-secondary)' }}>
                {dict.importModalSub}
              </p>
            </div>
            <button
              type="button"
              onClick={onClose}
              aria-label={dict.close}
              className="rounded-lg p-1.5 transition hover:bg-white/10"
              style={{ color: 'var(--text-muted)' }}
            >
              <X className="h-4 w-4" />
            </button>
          </div>

          {/* Drag-and-Drop Import Zone */}
          <div
            onDragOver={(e) => {
              e.preventDefault();
              setDragging(true);
            }}
            onDragLeave={() => setDragging(false)}
            onDrop={(e) => void onDrop(e)}
            onClick={() => fileRef.current?.click()}
            className="mt-5 flex cursor-pointer flex-col items-center justify-center rounded-2xl border-2 border-dashed px-5 py-8 text-center transition"
            style={{
              borderColor: dragging ? 'var(--accent)' : 'var(--border-strong)',
              backgroundColor: dragging ? 'var(--accent-soft)' : 'var(--bg-input)',
            }}
          >
            <input
              ref={fileRef}
              type="file"
              accept=".json,.md,.txt"
              className="hidden"
              onChange={(e) => {
                const f = e.target.files?.[0];
                if (f) void handleFile(f);
                e.target.value = '';
              }}
            />
            <div
              className="flex h-11 w-11 items-center justify-center rounded-2xl border"
              style={{ borderColor: 'var(--accent)', backgroundColor: 'var(--accent-soft)' }}
            >
              <Upload className="h-5 w-5" style={{ color: 'var(--accent)' }} />
            </div>
            <div className="mt-3 text-sm font-medium" style={{ color: 'var(--text-primary)' }}>
              {busy ? dict.importRunning : dict.importDropHint}
            </div>
            <div className="mt-1 flex flex-wrap items-center justify-center gap-2 text-[11px]" style={{ color: 'var(--text-muted)' }}>
              <span className="inline-flex items-center gap-1 rounded-full border hairline px-2.5 py-0.5">
                <FileJson className="h-3 w-3" /> ChatGPT conversations.json
              </span>
              <span className="inline-flex items-center gap-1 rounded-full border hairline px-2.5 py-0.5">
                <FileJson className="h-3 w-3" /> {locale === 'zh' ? 'Claude 导出 JSON' : 'Claude export JSON'}
              </span>
              <span className="rounded-full border hairline px-2.5 py-0.5">
                {locale === 'zh' ? 'Markdown / 笔记' : 'Markdown / Notes'}
              </span>
            </div>
          </div>

          {/* Stage 2 Opt-in LLM Extraction Toggle */}
          <div className="mt-4 rounded-xl border hairline px-4 py-3 text-xs">
            <label className="flex cursor-pointer items-start gap-2.5">
              <input
                type="checkbox"
                checked={useLlm}
                onChange={(e) => setUseLlm(e.target.checked)}
                className="mt-0.5"
              />
              <div>
                <div className="font-medium" style={{ color: 'var(--text-primary)' }}>
                  {locale === 'zh'
                    ? '阶段 2 可选：使用已配置的模型 / 本地 Ollama 提炼近 90 天隐式偏好与规则'
                    : 'Stage 2 (optional): Run configured LLM / local Ollama extraction on the last 90 days'}
                </div>
                <div className="mt-0.5 text-[11px]" style={{ color: 'var(--text-muted)' }}>
                  {locale === 'zh'
                    ? '默认关闭（100% 本地离线）：阶段 1 始终无损归档全部有效对话至本地 L0 FTS5 全文检索；勾选后会把近 90 天用户消息发往你配置的模型提炼结构化记忆。'
                    : 'Off by default (100% offline): Stage 1 always archives all active-branch turns losslessly into local L0 FTS5 search; enable to send recent user turns to your chosen model (or local Ollama).'}
                </div>
              </div>
            </label>
            {estimate && (
              <div className="mt-2 border-t hairline pt-2 font-mono text-[11px]" style={{ color: 'var(--text-secondary)' }}>
                {locale === 'zh'
                  ? `预估扫描：${estimate.conversations_parsed} 段对话 · ${estimate.total_user_turns} 条用户消息 · 近 ${estimate.recent_days} 天 ${estimate.recent_user_turns} 条（约 ${estimate.estimated_input_tokens} tokens）`
                  : `Estimate: ${estimate.conversations_parsed} conversations · ${estimate.total_user_turns} user turns · ${estimate.recent_user_turns} in last ${estimate.recent_days}d (~${estimate.estimated_input_tokens} input tokens)`}
              </div>
            )}
          </div>

          {/* Instant 1-Click Sample Export */}
          <div className="mt-3 flex flex-wrap items-center justify-between gap-2 rounded-xl border hairline px-4 py-3">
            <div className="text-xs" style={{ color: 'var(--text-secondary)' }}>
              {locale === 'zh'
                ? '手边暂时没有导出文件？运行内置 6 段样本体验解析与覆写（可随时一键清除）：'
                : 'No export file handy? Run the real parser on a 6-chat sample (removable anytime via Clear Demo):'}
            </div>
            <button
              type="button"
              disabled={busy}
              onClick={() => void runImport({ use_sample: true })}
              className="inline-flex shrink-0 items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-semibold transition hover:opacity-90 disabled:opacity-50"
              style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
            >
              <Sparkles className="h-3.5 w-3.5" />
              {dict.importTrySample}
            </button>
          </div>

          {error && (
            <div
              className="mt-3 rounded-xl border px-3.5 py-2 text-xs"
              style={{
                borderColor: 'var(--danger)',
                backgroundColor: 'rgba(248,113,113,0.1)',
                color: 'var(--danger)',
              }}
            >
              {error}
            </div>
          )}

          {/* Real Import Results & Supersession Diffs */}
          {report && (
            <motion.div
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0 }}
              className="mt-5 space-y-3 border-t hairline pt-4"
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2 text-xs font-semibold" style={{ color: 'var(--accent)' }}>
                  <CheckCircle2 className="h-4 w-4" />
                  <span>{dict.importSuccess}</span>
                </div>
                <span className="rounded-full border hairline px-2.5 py-0.5 font-mono text-[10px]" style={{ color: 'var(--text-muted)' }}>
                  {report.detected_format}
                </span>
              </div>

              <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                <div className="nova-elevated rounded-xl px-3 py-2 text-center">
                  <div className="font-mono text-base font-bold tabular-nums">
                    {report.turns_archived ?? report.messages_scanned}
                  </div>
                  <div className="text-[10px]" style={{ color: 'var(--text-muted)' }}>
                    {locale === 'zh' ? '条 L0 归档' : 'L0 Archived'}
                  </div>
                </div>
                <div className="nova-elevated rounded-xl px-3 py-2 text-center">
                  <div className="font-mono text-base font-bold tabular-nums" style={{ color: 'var(--accent)' }}>
                    +{report.atoms_active ?? report.atoms_created}
                  </div>
                  <div className="text-[10px]" style={{ color: 'var(--text-muted)' }}>
                    {locale === 'zh' ? '活跃记忆' : 'Active Atoms'}
                  </div>
                </div>
                <div className="nova-elevated rounded-xl px-3 py-2 text-center">
                  <div className="font-mono text-base font-bold tabular-nums" style={{ color: 'var(--amber)' }}>
                    {report.supersessions_applied}
                  </div>
                  <div className="text-[10px]" style={{ color: 'var(--text-muted)' }}>
                    {locale === 'zh' ? '时间线覆写' : 'Superseded'}
                  </div>
                </div>
                <div className="nova-elevated rounded-xl px-3 py-2 text-center">
                  <div className="font-mono text-base font-bold tabular-nums">{report.duplicates_skipped}</div>
                  <div className="text-[10px]" style={{ color: 'var(--text-muted)' }}>
                    {locale === 'zh' ? '去重跳过' : 'Deduped'}
                  </div>
                </div>
              </div>

              {report.highlights.length > 0 && (
                <div className="max-h-56 space-y-2 overflow-y-auto pr-1 scrollbar-thin">
                  {report.highlights.map((h) => (
                    <div key={h.id} className="nova-elevated rounded-xl p-3 text-xs">
                      <div className="flex items-center justify-between gap-2">
                        <span className="font-semibold" style={{ color: 'var(--text-primary)' }}>
                          {h.subject}
                        </span>
                        <span
                          className="rounded-full px-2 py-0.5 font-mono text-[10px] font-semibold uppercase"
                          style={{
                            backgroundColor:
                              h.action === 'superseded' ? 'var(--amber-soft)' : 'var(--accent-soft)',
                            color: h.action === 'superseded' ? 'var(--amber)' : 'var(--accent)',
                          }}
                        >
                          {h.action === 'superseded'
                            ? locale === 'zh'
                              ? '自动覆写'
                              : 'SUPERSEDED OLD'
                            : localizeKindBadge(h.kind, dict)}
                        </span>
                      </div>
                      {h.superseded_content && (
                        <div
                          className="mt-1.5 flex items-center gap-1.5 text-[11px] line-through opacity-75"
                          style={{ color: 'var(--amber)' }}
                        >
                          <History className="h-3 w-3 shrink-0" />
                          <span className="truncate">{h.superseded_content}</span>
                        </div>
                      )}
                      <div className="mt-1 leading-relaxed" style={{ color: 'var(--text-secondary)' }}>
                        {h.content}
                      </div>
                    </div>
                  ))}
                </div>
              )}

              <div className="flex justify-end pt-1">
                <button
                  type="button"
                  onClick={onClose}
                  className="inline-flex items-center gap-1.5 rounded-xl px-4 py-2 text-xs font-semibold transition hover:opacity-90"
                  style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
                >
                  {dict.importDoneCta} <ArrowRight className="h-3.5 w-3.5" />
                </button>
              </div>
            </motion.div>
          )}
        </motion.div>
      </motion.div>
    </AnimatePresence>
  );
};
