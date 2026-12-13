import React, { useEffect, useMemo, useState } from 'react';
import { motion } from 'framer-motion';
import {
  FileText,
  History,
  Pin,
  Plus,
  RefreshCw,
  Save,
  Search,
  Trash2,
} from 'lucide-react';
import { api } from '../api';
import {
  DEMO_RECALL_PRESETS,
  localizeAtom,
  localizeGraphSnapshot,
  localizeSupersession,
  type Dict,
  type Locale,
} from '../i18n';
import type {
  GraphSnapshot,
  HotFileEntry,
  MemoryAtom,
  MemoryStats,
  RecallOutcome,
  RecallSignalBreakdown,
  SupersessionEntry,
} from '../types';
import { MemoryGraph } from './MemoryGraph';

interface BrainWorkspaceProps {
  graph: GraphSnapshot;
  atoms: MemoryAtom[];
  memStats: MemoryStats | null;
  supersessions: SupersessionEntry[];
  hotFiles: HotFileEntry[];
  lastTurnHits: RecallSignalBreakdown[];
  theme: 'dark' | 'light';
  locale: Locale;
  showXRay: boolean;
  dict: Dict;
  onPulse: () => void;
  onRefreshAll: () => Promise<void>;
}

export const BrainWorkspace: React.FC<BrainWorkspaceProps> = ({
  graph,
  atoms,
  memStats,
  supersessions,
  hotFiles,
  lastTurnHits,
  theme,
  locale,
  showXRay,
  dict,
  onPulse,
  onRefreshAll,
}) => {
  const presets = DEMO_RECALL_PRESETS[locale];
  const [recallInput, setRecallInput] = useState(presets[0]);
  const [recallOutcome, setRecallOutcome] = useState<RecallOutcome | null>(null);
  const [recallLoading, setRecallLoading] = useState(false);
  const [selectedNodeId, setSelectedNodeId] = useState<string | null>(null);
  const [reflectNotice, setReflectNotice] = useState('');

  useEffect(() => {
    const allPresets = [...DEMO_RECALL_PRESETS.en, ...DEMO_RECALL_PRESETS.zh];
    setRecallInput((prev) => {
      if (!prev.trim() || allPresets.includes(prev)) {
        return DEMO_RECALL_PRESETS[locale][0];
      }
      return prev;
    });
  }, [locale]);

  const localizedGraph = useMemo(() => localizeGraphSnapshot(graph, locale), [graph, locale]);
  const localizedAtoms = useMemo(() => atoms.map((a) => localizeAtom(a, locale)), [atoms, locale]);
  const localizedSupersessions = useMemo(
    () => supersessions.map((s) => localizeSupersession(s, locale)),
    [supersessions, locale]
  );
  const selectedNode = useMemo(
    () => (selectedNodeId ? localizedGraph.nodes.find((n) => n.id === selectedNodeId) ?? null : null),
    [localizedGraph.nodes, selectedNodeId]
  );

  // Create Memory Modal
  const [showCreate, setShowCreate] = useState(false);
  const [newKind, setNewKind] = useState<'constraint' | 'preference' | 'fact' | 'foresight'>('constraint');
  const [newSubject, setNewSubject] = useState('');
  const [newContent, setNewContent] = useState('');
  const [newTags, setNewTags] = useState('');
  const [newPin, setNewPin] = useState(true);

  // Edit Selected Atom
  const [editing, setEditing] = useState(false);
  const [editSubject, setEditSubject] = useState('');
  const [editContent, setEditContent] = useState('');
  const [editTags, setEditTags] = useState('');
  const [editPin, setEditPin] = useState(false);

  // L3 Hot File Editor
  const [activeHotName, setActiveHotName] = useState<'SOUL.md' | 'USER.md' | 'MEMORY.md'>('SOUL.md');
  const [hotDrafts, setHotDrafts] = useState<Record<string, string>>({});
  const [hotSavedNotice, setHotSavedNotice] = useState('');

  const handleRunRecall = async (queryText?: string) => {
    const q = (queryText ?? recallInput).trim();
    if (!q) return;
    setRecallInput(q);
    setRecallLoading(true);
    try {
      const res = await api.memoryRecall(q);
      setRecallOutcome(res);
      if (res.hits.length > 0) onPulse();
    } finally {
      setRecallLoading(false);
    }
  };

  const handleReflect = async () => {
    setReflectNotice(dict.consolidating);
    try {
      const rep = await api.memoryReflect();
      setReflectNotice(
        locale === 'zh'
          ? `整理完成：权重衰减 ${rep.decayed_atoms} 条，保护硬约束 ${rep.immune_constraints} 条，更新场景 ${rep.scenes_updated} 个，生成建议 ${rep.proposals_created} 条。`
          : `Consolidated: ${rep.decayed_atoms} decayed, ${rep.immune_constraints} safeguards protected, ${rep.scenes_updated} scenes refreshed, ${rep.proposals_created} suggestions.`
      );
      await onRefreshAll();
    } catch (err) {
      setReflectNotice(err instanceof Error ? err.message : 'Reflect failed');
    }
  };

  const handleCreateAtom = async (e: React.FormEvent) => {
    e.preventDefault();
    await api.createAtom({
      kind: newKind,
      subject: newSubject.trim(),
      content: newContent.trim(),
      tags: newTags
        .split(/[,，\s]+/)
        .map((s) => s.trim())
        .filter(Boolean),
      decay_exempt: newPin || newKind === 'constraint',
    });
    setNewSubject('');
    setNewContent('');
    setNewTags('');
    setShowCreate(false);
    await onRefreshAll();
  };

  const selectedAtom = selectedNode
    ? localizedAtoms.find((a) => a.id === selectedNode.id) ?? null
    : null;

  const startEditingNode = () => {
    if (!selectedNode) return;
    setEditSubject(selectedAtom?.subject ?? selectedNode.label);
    setEditContent(selectedAtom?.content ?? selectedNode.summary);
    setEditTags(selectedAtom?.tags.join(', ') ?? '');
    setEditPin(selectedAtom?.decay_exempt ?? selectedNode.decay_exempt);
    setEditing(true);
  };

  const handleSaveEdit = async () => {
    if (!selectedNode) return;
    await api.updateAtom(selectedNode.id, {
      subject: editSubject,
      content: editContent,
      tags: editTags
        .split(/[,，\s]+/)
        .map((s) => s.trim())
        .filter(Boolean),
      decay_exempt: editPin,
    });
    setEditing(false);
    await onRefreshAll();
  };

  const handleDeleteNode = async () => {
    if (!selectedNode) return;
    await api.deleteAtom(selectedNode.id);
    setSelectedNodeId(null);
    setEditing(false);
    await onRefreshAll();
  };

  const currentHot = hotFiles.find((f) => f.name === activeHotName);
  const currentHotValue = hotDrafts[activeHotName] ?? currentHot?.content ?? '';
  const currentHotChars = currentHotValue.length;
  const currentHotMax = currentHot?.max_chars ?? 2500;
  const hotPct = Math.min(100, Math.round((currentHotChars / Math.max(1, currentHotMax)) * 100));

  const handleSaveHot = async () => {
    await api.saveHotFile(activeHotName, currentHotValue);
    setHotSavedNotice(`${activeHotName} · ${dict.savedToast}`);
    setTimeout(() => setHotSavedNotice(''), 2500);
    await onRefreshAll();
  };

  return (
    <div className="mx-auto min-w-0 max-w-6xl space-y-5">
      {/* Stat Cards */}
      <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
        {[
          [dict.statMemories, memStats?.atoms_active ?? 0, 'var(--text-primary)'],
          [dict.statScenes, memStats?.scenes ?? 0, 'var(--accent)'],
          [dict.statHistory, memStats?.supersessions ?? 0, 'var(--amber)'],
          [dict.statIndexed, memStats?.fts_rows ?? 0, 'var(--text-primary)'],
        ].map(([label, val, color]) => (
          <div key={String(label)} className="nova-surface rounded-2xl p-3.5">
            <div className="text-[11px]" style={{ color: 'var(--text-muted)' }}>
              {label}
            </div>
            <div className="mt-1 font-mono text-2xl font-semibold" style={{ color: String(color) }}>
              {val}
            </div>
          </div>
        ))}
      </div>

      {/* Live Pre-Turn Recall Simulator */}
      <section className="nova-surface rounded-2xl p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2 text-xs font-semibold" style={{ color: 'var(--text-primary)' }}>
            <Search className="h-3.5 w-3.5" style={{ color: 'var(--accent)' }} />
            <span>{dict.brainSub}</span>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => setShowCreate((v) => !v)}
              className="inline-flex items-center gap-1 rounded-lg px-2.5 py-1 text-xs font-semibold transition hover:opacity-90"
              style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
            >
              <Plus className="h-3 w-3" /> {dict.addMemory}
            </button>
            <button
              type="button"
              onClick={handleReflect}
              className="inline-flex items-center gap-1 rounded-lg border hairline px-2.5 py-1 text-xs hover:bg-white/10"
              style={{ color: 'var(--text-secondary)' }}
            >
              <RefreshCw className="h-3 w-3" /> {dict.runConsolidate}
            </button>
          </div>
        </div>

        {/* Create Memory Inline Drawer */}
        {showCreate && (
          <motion.form
            initial={{ opacity: 0, y: -6 }}
            animate={{ opacity: 1, y: 0 }}
            onSubmit={handleCreateAtom}
            className="nova-elevated mt-3 space-y-2.5 rounded-xl p-3.5 text-xs"
          >
            <div className="grid gap-2.5 sm:grid-cols-3">
              <select
                value={newKind}
                onChange={(e) => setNewKind(e.target.value as typeof newKind)}
                className="rounded-lg border hairline px-2.5 py-1.5 text-xs outline-none"
                style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
              >
                <option value="constraint">{dict.memKindConstraint}</option>
                <option value="preference">{dict.memKindPreference}</option>
                <option value="fact">{dict.memKindFact}</option>
                <option value="foresight">{dict.memKindForesight}</option>
              </select>
              <input
                value={newSubject}
                onChange={(e) => setNewSubject(e.target.value)}
                placeholder={dict.memTitlePlaceholder}
                required
                className="rounded-lg border hairline px-2.5 py-1.5 text-xs outline-none sm:col-span-2"
                style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
              />
            </div>
            <textarea
              rows={2}
              value={newContent}
              onChange={(e) => setNewContent(e.target.value)}
              placeholder={dict.memContentPlaceholder}
              required
              className="w-full rounded-lg border hairline px-2.5 py-1.5 text-xs outline-none"
              style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
            />
            <div className="flex flex-wrap items-center justify-between gap-2">
              <input
                value={newTags}
                onChange={(e) => setNewTags(e.target.value)}
                placeholder={dict.memTagsPlaceholder}
                className="flex-1 rounded-lg border hairline px-2.5 py-1.5 text-xs outline-none"
                style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
              />
              <label className="inline-flex items-center gap-1.5" style={{ color: 'var(--amber)' }}>
                <input
                  type="checkbox"
                  checked={newPin}
                  onChange={(e) => setNewPin(e.target.checked)}
                />
                <Pin className="h-3 w-3" /> {dict.pinnedSafeguard}
              </label>
              <button
                type="submit"
                className="rounded-lg px-3.5 py-1.5 text-xs font-semibold"
                style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
              >
                {dict.save}
              </button>
            </div>
          </motion.form>
        )}

        <div className="mt-3 flex gap-2">
          <input
            type="text"
            value={recallInput}
            onChange={(e) => setRecallInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') void handleRunRecall();
            }}
            placeholder={dict.recallPlaceholder}
            className="min-w-0 flex-1 rounded-xl border hairline px-3 py-2 text-sm outline-none focus:border-teal-400"
            style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
          />
          <button
            type="button"
            onClick={() => void handleRunRecall()}
            disabled={recallLoading}
            className="shrink-0 rounded-xl px-4 py-2 text-xs font-semibold transition hover:opacity-90 disabled:opacity-50"
            style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
          >
            {recallLoading ? dict.searching : dict.runRecall}
          </button>
        </div>

        <div className="mt-2.5 flex flex-wrap gap-1.5">
          {presets.map((preset) => (
            <button
              key={preset}
              type="button"
              onClick={() => void handleRunRecall(preset)}
              className="rounded-lg border hairline px-2.5 py-1 text-[11px] transition hover:border-teal-400"
              style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-secondary)' }}
            >
              {preset}
            </button>
          ))}
        </div>

        {reflectNotice && (
          <div
            className="mt-2.5 rounded-xl border px-3 py-2 text-xs"
            style={{
              borderColor: 'var(--accent)',
              backgroundColor: 'var(--accent-soft)',
              color: 'var(--text-primary)',
            }}
          >
            {reflectNotice}
          </div>
        )}

        {recallOutcome && (
          <motion.div
            initial={{ opacity: 0, y: 4 }}
            animate={{ opacity: 1, y: 0 }}
            className="nova-elevated mt-3 rounded-xl p-3 text-xs"
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="font-semibold" style={{ color: 'var(--accent)' }}>
                {recallOutcome.skipped
                  ? dict.statusInstant
                  : recallOutcome.hits.length > 0
                    ? `${dict.statusMatched} (${recallOutcome.hits.length})`
                    : dict.statusNoMatch}
              </span>
              <span className="font-mono text-[11px]" style={{ color: 'var(--text-muted)' }}>
                {recallOutcome.latency_ms} ms
                {showXRay ? ` · ${recallOutcome.token_budget_used} tokens` : ''}
              </span>
            </div>
            {showXRay && recallOutcome.context_block && (
              <pre
                className="mt-2 overflow-x-auto whitespace-pre-wrap rounded-lg p-2.5 font-mono text-[11px] leading-relaxed"
                style={{ backgroundColor: 'var(--code-bg)', color: 'var(--text-secondary)' }}
              >
                {recallOutcome.context_block}
              </pre>
            )}
          </motion.div>
        )}
      </section>

      {/* Interactive Force-Directed Physics Living Memory Graph */}
      <MemoryGraph
        graph={localizedGraph}
        activeHits={recallOutcome?.hits ?? lastTurnHits}
        selectedNodeId={selectedNode?.id ?? null}
        onSelectNode={(n) => {
          setSelectedNodeId(n.id);
          setEditing(false);
        }}
        theme={theme}
        locale={locale}
        showXRay={showXRay}
        dict={dict}
      />

      {/* Selected Memory Inspector + Supersession Audit Trail */}
      <div className="grid min-w-0 gap-4 lg:grid-cols-2">
        <section className="nova-surface min-w-0 rounded-2xl p-4">
          <div className="flex items-center justify-between gap-2">
            <span className="text-xs font-semibold" style={{ color: 'var(--text-primary)' }}>
              {dict.nodeInspector}
            </span>
            {selectedNode && selectedNode.layer === 'L1' && !editing && (
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={startEditingNode}
                  className="rounded-md border hairline px-2 py-0.5 text-[11px] hover:bg-white/10"
                  style={{ color: 'var(--text-secondary)' }}
                >
                  {dict.edit}
                </button>
                <button
                  type="button"
                  onClick={() => void handleDeleteNode()}
                  className="rounded-md p-1 text-rose-400 hover:bg-rose-500/10"
                  aria-label={dict.delete}
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
            )}
          </div>

          {selectedNode ? (
            editing ? (
              <div className="mt-3 space-y-2.5 text-xs">
                <input
                  value={editSubject}
                  onChange={(e) => setEditSubject(e.target.value)}
                  className="w-full rounded-lg border hairline px-2.5 py-1.5 text-xs outline-none"
                  style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                />
                <textarea
                  rows={3}
                  value={editContent}
                  onChange={(e) => setEditContent(e.target.value)}
                  className="w-full rounded-lg border hairline px-2.5 py-1.5 text-xs outline-none"
                  style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                />
                <input
                  value={editTags}
                  onChange={(e) => setEditTags(e.target.value)}
                  placeholder={dict.memTagsPlaceholder}
                  className="w-full rounded-lg border hairline px-2.5 py-1.5 text-xs outline-none"
                  style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                />
                <label className="inline-flex items-center gap-1.5" style={{ color: 'var(--amber)' }}>
                  <input
                    type="checkbox"
                    checked={editPin}
                    onChange={(e) => setEditPin(e.target.checked)}
                  />
                  {dict.pinnedSafeguard}
                </label>
                <div className="flex gap-2">
                  <button
                    type="button"
                    onClick={() => void handleSaveEdit()}
                    className="rounded-lg px-3 py-1.5 text-xs font-semibold"
                    style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
                  >
                    {dict.save}
                  </button>
                  <button
                    type="button"
                    onClick={() => setEditing(false)}
                    className="rounded-lg border hairline px-3 py-1.5 text-xs"
                    style={{ color: 'var(--text-secondary)' }}
                  >
                    {dict.cancel}
                  </button>
                </div>
              </div>
            ) : (
              <div className="mt-3 space-y-2 text-xs">
                <div className="flex flex-wrap items-center justify-between gap-1.5">
                  <span className="font-semibold" style={{ color: 'var(--text-primary)' }}>
                    {selectedNode.label}
                  </span>
                  {selectedNode.decay_exempt && (
                    <span
                      className="inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-medium"
                      style={{ backgroundColor: 'var(--amber-soft)', color: 'var(--amber)' }}
                    >
                      <Pin className="h-2.5 w-2.5" /> {dict.pinnedSafeguard}
                    </span>
                  )}
                </div>
                <p className="break-words leading-relaxed" style={{ color: 'var(--text-secondary)' }}>
                  {selectedAtom?.content ?? selectedNode.summary}
                </p>
                {showXRay && (
                  <div
                    className="flex flex-wrap gap-x-3 gap-y-1 font-mono text-[11px]"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    <span className="break-all">{selectedNode.uri}</span>
                    <span>salience={selectedNode.salience.toFixed(2)}</span>
                  </div>
                )}
              </div>
            )
          ) : (
            <p className="mt-3 text-xs" style={{ color: 'var(--text-muted)' }}>
              {dict.nodeInspectorEmpty}
            </p>
          )}
        </section>

        <section className="nova-surface min-w-0 rounded-2xl p-4">
          <div className="flex items-center gap-1.5 text-xs font-semibold" style={{ color: 'var(--text-primary)' }}>
            <History className="h-3.5 w-3.5 shrink-0" style={{ color: 'var(--amber)' }} />
            <span>{dict.historyLogTitle}</span>
          </div>
          <div className="mt-3 space-y-2">
            {localizedSupersessions.length === 0 ? (
              <div className="text-xs" style={{ color: 'var(--text-muted)' }}>
                {dict.historyLogEmpty}
              </div>
            ) : (
              localizedSupersessions.map((s) => (
                <div key={s.id} className="nova-elevated rounded-xl p-2.5 text-xs">
                  <div className="flex flex-wrap items-center justify-between gap-1 font-mono text-[11px]">
                    <span className="break-all font-medium" style={{ color: 'var(--amber)' }}>
                      {s.slot_key.replace(/^[^:]+:/, '')}
                    </span>
                    {showXRay && (
                      <span className="break-all" style={{ color: 'var(--text-muted)' }}>
                        {s.record_id} → {s.new_record_id}
                      </span>
                    )}
                  </div>
                  {s.reason && (
                    <div className="mt-1 break-words" style={{ color: 'var(--text-secondary)' }}>
                      {s.reason}
                    </div>
                  )}
                </div>
              ))
            )}
          </div>
        </section>
      </div>

      {/* Live L3 Persona & Core Profile Editor (SOUL.md / USER.md / MEMORY.md) */}
      <section className="nova-surface rounded-2xl p-4 sm:p-5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <div className="flex items-center gap-2 text-xs font-semibold" style={{ color: 'var(--text-primary)' }}>
              <FileText className="h-3.5 w-3.5" style={{ color: 'var(--accent)' }} />
              <span>{dict.hotEditorTitle}</span>
            </div>
            <p className="mt-0.5 text-[11px]" style={{ color: 'var(--text-muted)' }}>
              {dict.hotEditorSub}
            </p>
          </div>
          <div className="flex items-center gap-1.5">
            {(['SOUL.md', 'USER.md', 'MEMORY.md'] as const).map((fn) => (
              <button
                key={fn}
                type="button"
                onClick={() => setActiveHotName(fn)}
                className="rounded-lg border px-2.5 py-1 font-mono text-[11px] transition"
                style={{
                  borderColor: activeHotName === fn ? 'var(--accent)' : 'var(--border-hairline)',
                  backgroundColor: activeHotName === fn ? 'var(--accent-soft)' : 'transparent',
                  color: activeHotName === fn ? 'var(--accent)' : 'var(--text-secondary)',
                }}
              >
                {fn}
              </button>
            ))}
          </div>
        </div>

        <textarea
          rows={6}
          value={currentHotValue}
          onChange={(e) =>
            setHotDrafts((prev) => ({ ...prev, [activeHotName]: e.target.value }))
          }
          className="mt-3 w-full rounded-xl border hairline p-3 font-mono text-xs leading-relaxed outline-none focus:border-teal-400"
          style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
        />

        <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2 text-xs">
          <div className="flex items-center gap-2.5">
            <div className="h-1.5 w-28 overflow-hidden rounded-full bg-white/10">
              <div
                className="h-full rounded-full transition-all"
                style={{
                  width: `${hotPct}%`,
                  backgroundColor: hotPct > 90 ? 'var(--amber)' : 'var(--accent)',
                }}
              />
            </div>
            <span className="font-mono text-[11px]" style={{ color: 'var(--text-muted)' }}>
              {currentHotChars} / {currentHotMax} {dict.charsUnit}
            </span>
            {hotSavedNotice && (
              <span style={{ color: 'var(--accent)' }}>{hotSavedNotice}</span>
            )}
          </div>
          <button
            type="button"
            onClick={() => void handleSaveHot()}
            className="inline-flex items-center gap-1.5 rounded-lg px-3.5 py-1.5 text-xs font-semibold transition hover:opacity-90"
            style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
          >
            <Save className="h-3.5 w-3.5" /> {dict.save} {activeHotName}
          </button>
        </div>
      </section>
    </div>
  );
};
