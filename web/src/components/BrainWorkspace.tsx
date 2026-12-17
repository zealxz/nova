import React, { useEffect, useMemo, useState } from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import {
  FileText,
  History,
  Layers,
  Pin,
  Plus,
  RefreshCw,
  Save,
  Search,
  Sparkles,
  Trash2,
  Upload,
  X,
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
  highlightNodeIds?: string[];
  theme: 'dark' | 'light';
  locale: Locale;
  showXRay: boolean;
  dict: Dict;
  onPulse: () => void;
  onRefreshAll: () => Promise<void>;
  onOpenImport?: () => void;
}

type BrainSubView = 'canvas' | 'evolution' | 'persona';

export const BrainWorkspace: React.FC<BrainWorkspaceProps> = ({
  graph,
  atoms,
  memStats,
  supersessions,
  hotFiles,
  lastTurnHits,
  highlightNodeIds = [],
  theme,
  locale,
  showXRay,
  dict,
  onPulse,
  onRefreshAll,
  onOpenImport,
}) => {
  const presets = DEMO_RECALL_PRESETS[locale];
  const [subView, setSubView] = useState<BrainSubView>('canvas');
  const [recallInput, setRecallInput] = useState(presets[0]);
  const [activeQuery, setActiveQuery] = useState<string>('');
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
    setActiveQuery((prev) => {
      if (!prev) return '';
      const enIdx = DEMO_RECALL_PRESETS.en.indexOf(prev);
      if (enIdx >= 0) return DEMO_RECALL_PRESETS[locale][enIdx];
      const zhIdx = DEMO_RECALL_PRESETS.zh.indexOf(prev);
      if (zhIdx >= 0) return DEMO_RECALL_PRESETS[locale][zhIdx];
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

  // Create Memory Drawer
  const [showCreate, setShowCreate] = useState(false);
  const [newKind, setNewKind] = useState<'constraint' | 'preference' | 'fact' | 'foresight'>('constraint');
  const [newSubject, setNewSubject] = useState('');
  const [newContent, setNewContent] = useState('');
  const [newTags, setNewTags] = useState('');
  const [newPin, setNewPin] = useState(true);
  const [newVisibility, setNewVisibility] = useState<'private' | 'shared'>('private');

  // Edit Selected Atom
  const [editing, setEditing] = useState(false);
  const [editSubject, setEditSubject] = useState('');
  const [editContent, setEditContent] = useState('');
  const [editTags, setEditTags] = useState('');
  const [editPin, setEditPin] = useState(false);
  const [editVisibility, setEditVisibility] = useState<'private' | 'shared'>('private');

  // L3 Hot File Editor
  const [activeHotName, setActiveHotName] = useState<'SOUL.md' | 'USER.md' | 'MEMORY.md'>('SOUL.md');
  const [hotDrafts, setHotDrafts] = useState<Record<string, string>>({});
  const [hotSavedNotice, setHotSavedNotice] = useState('');

  const handleRunRecall = async (queryText?: string) => {
    const q = (queryText ?? recallInput).trim();
    if (!q) return;
    setRecallInput(q);
    setActiveQuery(q);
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

  const hasDemoData = useMemo(
    () =>
      atoms.some(
        (a) =>
          a.id === 'atom_launch_rule' ||
          a.id === 'atom_allergy_peanut' ||
          a.id === 'atom_backend_v2'
      ) || graph.nodes.some((n) => n.uri === 'nova://scenes/sample-import-context'),
    [atoms, graph.nodes]
  );

  const handlePurgeDemo = async () => {
    try {
      const rep = await api.purgeDemo();
      setSelectedNodeId(null);
      setEditing(false);
      setReflectNotice(
        locale === 'zh'
          ? `已清除演示数据：${rep.atoms_removed} 条演示记忆、${rep.archived_turns_removed} 条样本归档、${rep.scenes_removed} 个演示场景（个人真实记忆已完整保留）。`
          : `Cleared demo data: ${rep.atoms_removed} demo atoms, ${rep.archived_turns_removed} sample archive turns, ${rep.scenes_removed} demo scenes (your personal memories remain untouched).`
      );
      await onRefreshAll();
    } catch (err) {
      setReflectNotice(err instanceof Error ? err.message : 'Purge demo failed');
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
      visibility: newVisibility,
    });
    setNewSubject('');
    setNewContent('');
    setNewTags('');
    setNewVisibility('private');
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
    setEditVisibility(selectedAtom?.visibility ?? 'private');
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
      visibility: editVisibility,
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

  const subTabs: Array<[BrainSubView, string, React.ReactNode]> = [
    ['canvas', dict.viewCanvas, <Layers className="h-3.5 w-3.5" key="ic" />],
    ['evolution', `${dict.viewEvolution} (${localizedSupersessions.length})`, <History className="h-3.5 w-3.5" key="ih" />],
    ['persona', dict.viewPersona, <FileText className="h-3.5 w-3.5" key="ip" />],
  ];

  return (
    <div className="mx-auto min-w-0 max-w-6xl space-y-4">
      {/* Sleek Floating Top Toolbar: Sub-view Switcher + Compact Tabular Stats + Quick Actions */}
      <div className="nova-glass-island flex flex-wrap items-center justify-between gap-3 rounded-2xl px-3.5 py-2.5">
        <div className="flex flex-wrap items-center gap-1">
          {subTabs.map(([key, label, icon]) => {
            const active = subView === key;
            return (
              <button
                key={key}
                type="button"
                onClick={() => setSubView(key)}
                className="relative inline-flex items-center gap-1.5 rounded-xl px-3 py-1.5 text-xs font-medium transition-colors"
                style={{ color: active ? 'var(--text-primary)' : 'var(--text-secondary)' }}
              >
                {active && (
                  <motion.span
                    layoutId="brain-subview-pill"
                    transition={{ type: 'spring', stiffness: 420, damping: 32 }}
                    className="absolute inset-0 rounded-xl border hairline"
                    style={{ backgroundColor: 'var(--bg-active)' }}
                  />
                )}
                <span className="relative z-10 inline-flex items-center gap-1.5">
                  <span style={{ color: active ? 'var(--accent)' : 'var(--text-muted)' }}>{icon}</span>
                  <span>{label}</span>
                </span>
              </button>
            );
          })}
        </div>

        <div className="flex flex-wrap items-center gap-2 text-[11px]">
          <div className="hidden items-center gap-3 font-mono tabular-nums lg:flex" style={{ color: 'var(--text-muted)' }}>
            <span>
              <strong style={{ color: 'var(--text-primary)' }}>{memStats?.atoms_active ?? 0}</strong> {dict.statMemories}
            </span>
            <span>·</span>
            <span>
              <strong style={{ color: 'var(--accent)' }}>{memStats?.scenes ?? 0}</strong> {dict.statScenes}
            </span>
            <span>·</span>
            <span>
              <strong style={{ color: 'var(--text-primary)' }}>{memStats?.fts_rows ?? 0}</strong> {dict.statIndexed}
            </span>
          </div>

          {onOpenImport && (
            <button
              type="button"
              onClick={onOpenImport}
              className="inline-flex items-center gap-1 rounded-xl border px-2.5 py-1.5 text-xs font-medium transition hover:bg-white/10"
              style={{
                borderColor: 'var(--accent)',
                backgroundColor: 'var(--accent-soft)',
                color: 'var(--accent)',
              }}
            >
              <Upload className="h-3.5 w-3.5" /> {dict.importHistoryCta}
            </button>
          )}
          <button
            type="button"
            onClick={() => {
              setSubView('canvas');
              setShowCreate((v) => !v);
            }}
            className="inline-flex items-center gap-1 rounded-xl px-3 py-1.5 text-xs font-semibold transition hover:opacity-90"
            style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
          >
            <Plus className="h-3.5 w-3.5" /> {dict.addMemory}
          </button>
          <button
            type="button"
            onClick={handleReflect}
            className="inline-flex items-center gap-1 rounded-xl border hairline px-2.5 py-1.5 text-xs transition hover:bg-white/10"
            style={{ color: 'var(--text-secondary)' }}
          >
            <RefreshCw className="h-3 w-3" /> {dict.runConsolidate}
          </button>
          {hasDemoData && (
            <button
              type="button"
              onClick={() => void handlePurgeDemo()}
              className="inline-flex items-center gap-1 rounded-xl border hairline px-2.5 py-1.5 text-xs transition hover:bg-rose-500/10"
              style={{ color: 'var(--amber)' }}
            >
              <Trash2 className="h-3 w-3" /> {locale === 'zh' ? '清除演示数据' : 'Clear Demo'}
            </button>
          )}
        </div>
      </div>

      {reflectNotice && (
        <div
          className="rounded-xl border px-3.5 py-2 text-xs"
          style={{
            borderColor: 'var(--accent)',
            backgroundColor: 'var(--accent-soft)',
            color: 'var(--text-primary)',
          }}
        >
          {reflectNotice}
        </div>
      )}

      {/* VIEW 1: Hero Living Memory Canvas + Floating Glass Inspector Drawer */}
      {subView === 'canvas' && (
        <div className="space-y-3.5">
          {/* Inline Create Memory Drawer */}
          <AnimatePresence>
            {showCreate && (
              <motion.form
                initial={{ opacity: 0, y: -6 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -6 }}
                onSubmit={handleCreateAtom}
                className="nova-glass-island space-y-2.5 rounded-2xl p-4 text-xs"
              >
                <div className="grid gap-2.5 sm:grid-cols-3">
                  <select
                    value={newKind}
                    onChange={(e) => setNewKind(e.target.value as typeof newKind)}
                    className="rounded-xl border hairline px-3 py-2 text-xs outline-none"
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
                    className="rounded-xl border hairline px-3 py-2 text-xs outline-none sm:col-span-2"
                    style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                  />
                </div>
                <textarea
                  rows={2}
                  value={newContent}
                  onChange={(e) => setNewContent(e.target.value)}
                  placeholder={dict.memContentPlaceholder}
                  required
                  className="w-full rounded-xl border hairline px-3 py-2 text-xs outline-none"
                  style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                />
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <input
                    value={newTags}
                    onChange={(e) => setNewTags(e.target.value)}
                    placeholder={dict.memTagsPlaceholder}
                    className="flex-1 rounded-xl border hairline px-3 py-1.5 text-xs outline-none"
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
                  <select
                    value={newVisibility}
                    onChange={(e) => setNewVisibility(e.target.value as 'private' | 'shared')}
                    aria-label={locale === 'zh' ? '可见范围' : 'Visibility'}
                    className="rounded-xl border hairline px-2.5 py-1.5 text-xs outline-none"
                    style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                  >
                    <option value="private">
                      {locale === 'zh' ? '仅私密 (Private)' : 'Private (Vault Only)'}
                    </option>
                    <option value="shared">
                      {locale === 'zh' ? '共享 (MCP 可读)' : 'Shared (nova mcp-memory)'}
                    </option>
                  </select>
                  <button
                    type="submit"
                    className="rounded-xl px-4 py-1.5 text-xs font-semibold"
                    style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
                  >
                    {dict.save}
                  </button>
                </div>
              </motion.form>
            )}
          </AnimatePresence>

          {/* Compact Integrated Recall Bar */}
          <div className="nova-surface rounded-2xl p-3.5">
            <div className="flex gap-2">
              <div className="relative min-w-0 flex-1">
                <Search
                  className="pointer-events-none absolute top-1/2 left-3 h-3.5 w-3.5 -translate-y-1/2"
                  style={{ color: 'var(--text-muted)' }}
                />
                <input
                  type="text"
                  value={recallInput}
                  onChange={(e) => setRecallInput(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') void handleRunRecall();
                  }}
                  placeholder={dict.recallPlaceholder}
                  className="w-full rounded-xl border hairline py-2 pr-3 pl-9 text-sm outline-none focus:border-teal-400"
                  style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                />
              </div>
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

            <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
              {presets.map((preset) => {
                const isCur = activeQuery === preset;
                return (
                  <button
                    key={preset}
                    type="button"
                    onClick={() => void handleRunRecall(preset)}
                    className="rounded-full border px-2.5 py-1 text-[11px] transition"
                    style={{
                      borderColor: isCur ? 'var(--accent)' : 'var(--border-hairline)',
                      backgroundColor: isCur ? 'var(--accent-soft)' : 'var(--bg-input)',
                      color: isCur ? 'var(--accent)' : 'var(--text-secondary)',
                    }}
                  >
                    {preset}
                  </button>
                );
              })}

              {recallOutcome && (
                <span
                  className="ml-auto inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 font-mono text-[11px] tabular-nums"
                  style={{ backgroundColor: 'var(--accent-soft)', color: 'var(--accent)' }}
                >
                  <Sparkles className="h-3 w-3" />
                  {recallOutcome.skipped
                    ? dict.statusInstant
                    : recallOutcome.hits.length > 0
                      ? `${dict.statusMatched} (${recallOutcome.hits.length})`
                      : dict.statusNoMatch}
                  <span>· {recallOutcome.latency_ms} ms</span>
                  {showXRay && <span>· {recallOutcome.token_budget_used} tok</span>}
                </span>
              )}
            </div>

            {showXRay && recallOutcome?.context_block && (
              <pre
                className="mt-2.5 overflow-x-auto whitespace-pre-wrap rounded-xl p-2.5 font-mono text-[11px] leading-relaxed"
                style={{ backgroundColor: 'var(--code-bg)', color: 'var(--text-secondary)' }}
              >
                {recallOutcome.context_block}
              </pre>
            )}
          </div>

          {/* Hero Living Memory Canvas + Sliding Floating Inspector Drawer */}
          <div className="relative min-w-0">
            <MemoryGraph
              graph={localizedGraph}
              activeHits={recallOutcome?.hits ?? lastTurnHits}
              activeQuery={activeQuery || undefined}
              highlightNodeIds={highlightNodeIds}
              selectedNodeId={selectedNode?.id ?? null}
              onSelectNode={(n) => {
                setSelectedNodeId((prev) => (prev === n.id ? null : n.id));
                setEditing(false);
              }}
              theme={theme}
              locale={locale}
              showXRay={showXRay}
              dict={dict}
            />

            <AnimatePresence>
              {selectedNode && (
                <motion.aside
                  initial={{ opacity: 0, x: 24, scale: 0.98 }}
                  animate={{ opacity: 1, x: 0, scale: 1 }}
                  exit={{ opacity: 0, x: 24, scale: 0.98 }}
                  transition={{ type: 'spring', stiffness: 380, damping: 32 }}
                  className="nova-glass-island mt-3 rounded-2xl p-4 lg:absolute lg:top-14 lg:right-4 lg:z-20 lg:mt-0 lg:w-80"
                >
                  <div className="flex items-center justify-between gap-2 border-b hairline pb-2.5">
                    <span className="text-xs font-semibold" style={{ color: 'var(--text-primary)' }}>
                      {dict.nodeInspector}
                    </span>
                    <div className="flex items-center gap-1">
                      {selectedNode.layer === 'L1' && !editing && (
                        <>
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
                        </>
                      )}
                      <button
                        type="button"
                        aria-label={dict.close}
                        onClick={() => {
                          setSelectedNodeId(null);
                          setEditing(false);
                        }}
                        className="rounded-md p-1 hover:bg-white/10"
                        style={{ color: 'var(--text-muted)' }}
                      >
                        <X className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </div>

                  {editing ? (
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
                      <select
                        value={editVisibility}
                        onChange={(e) => setEditVisibility(e.target.value as 'private' | 'shared')}
                        aria-label={locale === 'zh' ? '可见范围' : 'Visibility'}
                        className="w-full rounded-lg border hairline px-2.5 py-1.5 text-xs outline-none"
                        style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                      >
                        <option value="private">
                          {locale === 'zh' ? '仅私密 (Private)' : 'Private (Vault Only)'}
                        </option>
                        <option value="shared">
                          {locale === 'zh' ? '共享 (允许 nova mcp-memory 只读)' : 'Shared (Exposed via nova mcp-memory)'}
                        </option>
                      </select>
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
                    <div className="mt-3 space-y-2.5 text-xs">
                      <div className="font-semibold leading-snug" style={{ color: 'var(--text-primary)' }}>
                        {selectedNode.label}
                      </div>
                      <div className="flex flex-wrap items-center gap-1.5">
                        {selectedNode.decay_exempt && (
                          <span
                            className="inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[10px] font-medium"
                            style={{ backgroundColor: 'var(--amber-soft)', color: 'var(--amber)' }}
                          >
                            <Pin className="h-2.5 w-2.5" /> {dict.pinnedSafeguard}
                          </span>
                        )}
                        {selectedAtom && (
                          <span
                            className="inline-flex items-center rounded-full border hairline px-2 py-0.5 font-mono text-[10px]"
                            style={{
                              color:
                                selectedAtom.visibility === 'shared'
                                  ? 'var(--accent)'
                                  : 'var(--text-muted)',
                            }}
                          >
                            {selectedAtom.visibility === 'shared'
                              ? locale === 'zh'
                                ? 'SHARED · MCP'
                                : 'SHARED · MCP'
                              : 'PRIVATE'}
                          </span>
                        )}
                      </div>
                      <p className="break-words leading-relaxed" style={{ color: 'var(--text-secondary)' }}>
                        {selectedAtom?.content ?? selectedNode.summary}
                      </p>
                      {selectedAtom && selectedAtom.tags.length > 0 && (
                        <div className="flex flex-wrap gap-1 pt-0.5">
                          {selectedAtom.tags.slice(0, 6).map((tg) => (
                            <span
                              key={tg}
                              className="rounded-full border hairline px-2 py-0.5 font-mono text-[10px]"
                              style={{ color: 'var(--text-muted)' }}
                            >
                              #{tg}
                            </span>
                          ))}
                        </div>
                      )}
                      {showXRay && (
                        <div
                          className="space-y-0.5 border-t hairline pt-2 font-mono text-[10.5px] tabular-nums"
                          style={{ color: 'var(--text-muted)' }}
                        >
                          <div className="break-all">{selectedNode.uri}</div>
                          <div>salience={selectedNode.salience.toFixed(2)}</div>
                        </div>
                      )}
                    </div>
                  )}
                </motion.aside>
              )}
            </AnimatePresence>
          </div>
        </div>
      )}

      {/* VIEW 2: Bi-Temporal Decision & Fact Evolution Trail */}
      {subView === 'evolution' && (
        <section className="nova-surface rounded-2xl p-5">
          <div className="flex items-center gap-2 text-sm font-semibold" style={{ color: 'var(--text-primary)' }}>
            <History className="h-4 w-4 shrink-0" style={{ color: 'var(--amber)' }} />
            <span>{dict.historyLogTitle}</span>
          </div>
          <div className="mt-4 space-y-3">
            {localizedSupersessions.length === 0 ? (
              <div className="text-xs" style={{ color: 'var(--text-muted)' }}>
                {dict.historyLogEmpty}
              </div>
            ) : (
              localizedSupersessions.map((s) => (
                <div key={s.id} className="nova-elevated rounded-xl p-4 text-xs">
                  <div className="flex flex-wrap items-center justify-between gap-2 font-mono text-[11px]">
                    <span className="font-semibold" style={{ color: 'var(--amber)' }}>
                      {s.slot_key.replace(/^[^:]+:/, '')}
                    </span>
                    <span style={{ color: 'var(--text-muted)' }}>
                      {s.record_id} → {s.new_record_id}
                    </span>
                  </div>
                  {s.reason && (
                    <div className="mt-1.5 leading-relaxed" style={{ color: 'var(--text-secondary)' }}>
                      {s.reason}
                    </div>
                  )}
                </div>
              ))
            )}
          </div>
        </section>
      )}

      {/* VIEW 3: Live L3 Persona & Core Profile Editor */}
      {subView === 'persona' && (
        <section className="nova-surface rounded-2xl p-5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <div className="flex items-center gap-2 text-sm font-semibold" style={{ color: 'var(--text-primary)' }}>
                <FileText className="h-4 w-4" style={{ color: 'var(--accent)' }} />
                <span>{dict.hotEditorTitle}</span>
              </div>
              <p className="mt-0.5 text-xs" style={{ color: 'var(--text-muted)' }}>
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
            rows={10}
            value={currentHotValue}
            onChange={(e) =>
              setHotDrafts((prev) => ({ ...prev, [activeHotName]: e.target.value }))
            }
            className="mt-4 w-full rounded-xl border hairline p-3.5 font-mono text-xs leading-relaxed outline-none focus:border-teal-400"
            style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
          />

          <div className="mt-3 flex flex-wrap items-center justify-between gap-2 text-xs">
            <div className="flex items-center gap-2.5">
              <div className="h-1.5 w-32 overflow-hidden rounded-full bg-white/10">
                <div
                  className="h-full rounded-full transition-all"
                  style={{
                    width: `${hotPct}%`,
                    backgroundColor: hotPct > 90 ? 'var(--amber)' : 'var(--accent)',
                  }}
                />
              </div>
              <span className="font-mono text-[11px] tabular-nums" style={{ color: 'var(--text-muted)' }}>
                {currentHotChars} / {currentHotMax} {dict.charsUnit}
              </span>
              {hotSavedNotice && (
                <span style={{ color: 'var(--accent)' }}>{hotSavedNotice}</span>
              )}
            </div>
            <button
              type="button"
              onClick={() => void handleSaveHot()}
              className="inline-flex items-center gap-1.5 rounded-xl px-4 py-2 text-xs font-semibold transition hover:opacity-90"
              style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
            >
              <Save className="h-3.5 w-3.5" /> {dict.save} {activeHotName}
            </button>
          </div>
        </section>
      )}
    </div>
  );
};
