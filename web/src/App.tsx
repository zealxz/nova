import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import {
  Activity,
  BookOpen,
  Brain,
  Check,
  Command,
  Copy,
  Cpu,
  Eye,
  GitBranch,
  Globe,
  Image as ImageIcon,
  Lock,
  MessageSquare,
  Moon,
  PanelRightOpen,
  Paperclip,
  Pencil,
  Plus,
  RotateCw,
  Send,
  ShieldAlert,
  Square,
  Sun,
  Trash2,
  Upload,
  X,
} from 'lucide-react';
import { api } from './api';
import { AmbientParticles } from './components/AmbientParticles';
import { ArtifactCanvas } from './components/ArtifactCanvas';
import { BrainWorkspace } from './components/BrainWorkspace';
import { CommandPalette, OnboardingModal } from './components/CommandPalette';
import { ImportMemoryModal } from './components/ImportMemoryModal';
import { MarkdownArticle } from './components/MarkdownArticle';
import { SettingsPanel } from './components/SettingsPanel';
import { TurnXRayPanel } from './components/TurnXRayPanel';
import {
  buildDemoPreviewReply,
  DEMO_RECALL_PRESETS,
  detectInitialLocale,
  getDict,
  localizeArticle,
  localizeArticleCategory,
  localizeMutation,
  type Locale,
} from './i18n';
import type {
  AgUiEvent,
  ArchivedArticle,
  Artifact,
  Attachment,
  ChatMessage,
  DeliveryStatusSnapshot,
  GraphSnapshot,
  HealthResponse,
  HotFileEntry,
  L3Proposal,
  LiveMemoryMutation,
  McpServerConfigView,
  MemoryAtom,
  MemoryStats,
  ModelProfileStatus,
  PendingApproval,
  ProviderTemplate,
  PushbackMatch,
  RecallSignalBreakdown,
  ScheduledJob,
  SkillEntry,
  SupersessionEntry,
  ThreadSummary,
  TraceSummary,
} from './types';

type TabKey = 'workspace' | 'brain' | 'reader' | 'system';

const NovaSheddingRing: React.FC<{ className?: string }> = ({ className = 'h-5 w-5' }) => (
  <svg
    viewBox="0 0 28 28"
    fill="none"
    aria-hidden="true"
    className={className}
  >
    <circle
      cx="14"
      cy="14"
      r="10.5"
      stroke="var(--amber, #f59e0b)"
      strokeWidth="2"
      strokeLinecap="round"
      strokeDasharray="14 5 7 5 11 24"
      transform="rotate(-35 14 14)"
    />
    <circle
      cx="14"
      cy="14"
      r="6.2"
      stroke="var(--accent, #2dd4bf)"
      strokeOpacity="0.35"
      strokeWidth="1.1"
    />
    <path
      d="M14 7.2L15.65 12.35L20.8 14L15.65 15.65L14 20.8L12.35 15.65L7.2 14L12.35 12.35L14 7.2Z"
      fill="var(--accent, #2dd4bf)"
    />
  </svg>
);

export const App: React.FC = () => {
  const [tab, setTab] = useState<TabKey>('workspace');
  const [theme, setTheme] = useState<'dark' | 'light'>(() => {
    const saved = localStorage.getItem('nova_theme');
    return saved === 'light' ? 'light' : 'dark';
  });
  const [locale, setLocale] = useState<Locale>(() => detectInitialLocale());
  const [showXRay, setShowXRay] = useState(false);
  const [pulseCount, setPulseCount] = useState(0);
  const [cmdOpen, setCmdOpen] = useState(false);
  const [onboardingOpen, setOnboardingOpen] = useState(false);
  const [importOpen, setImportOpen] = useState(false);
  const [highlightNodeIds, setHighlightNodeIds] = useState<string[]>([]);
  const [lastMutation, setLastMutation] = useState<LiveMemoryMutation | null>(null);
  const [lastPushback, setLastPushback] = useState<PushbackMatch | null>(null);

  const [authNeeded, setAuthNeeded] = useState(false);
  const [authed, setAuthed] = useState(true);
  const [password, setPassword] = useState('');
  const [authError, setAuthError] = useState('');

  const [health, setHealth] = useState<HealthResponse | null>(null);
  const [models, setModels] = useState<ModelProfileStatus[]>([]);
  const [templates, setTemplates] = useState<ProviderTemplate[]>([]);
  const [activeModelId, setActiveModelId] = useState<string>('primary');
  const [threads, setThreads] = useState<ThreadSummary[]>([]);
  const [activeThreadId, setActiveThreadId] = useState('main');
  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [renameDraft, setRenameDraft] = useState('');
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [composer, setComposer] = useState('');
  const [attachments, setAttachments] = useState<Attachment[]>([]);
  const [reasoningEffort, setReasoningEffort] = useState('default');
  const [sending, setSending] = useState(false);
  const [streamText, setStreamText] = useState('');
  const [streamReasoning, setStreamReasoning] = useState('');
  const [streamError, setStreamError] = useState('');
  const [lastTurnHits, setLastTurnHits] = useState<RecallSignalBreakdown[]>([]);
  const [lastActiveQuery, setLastActiveQuery] = useState('');
  const [lastRecallLatencyMs, setLastRecallLatencyMs] = useState<number | null>(null);
  const [lastTurnElapsed, setLastTurnElapsed] = useState(0);
  const [lastCachePct, setLastCachePct] = useState(0);
  const [copiedMsgId, setCopiedMsgId] = useState<string | null>(null);
  const [activeArtifact, setActiveArtifact] = useState<Artifact | null>(null);
  const [mobileCanvasOpen, setMobileCanvasOpen] = useState(false);
  const [readerProgress, setReaderProgress] = useState(0);

  const [graph, setGraph] = useState<GraphSnapshot>({ nodes: [], edges: [] });
  const [atoms, setAtoms] = useState<MemoryAtom[]>([]);
  const [memStats, setMemStats] = useState<MemoryStats | null>(null);
  const [supersessions, setSupersessions] = useState<SupersessionEntry[]>([]);
  const [proposals, setProposals] = useState<L3Proposal[]>([]);
  const [hotFiles, setHotFiles] = useState<HotFileEntry[]>([]);

  const [articles, setArticles] = useState<ArchivedArticle[]>([]);
  const [activeArticle, setActiveArticle] = useState<ArchivedArticle | null>(null);
  const [approvals, setApprovals] = useState<PendingApproval[]>([]);
  const [traces, setTraces] = useState<TraceSummary[]>([]);
  const [delivery, setDelivery] = useState<DeliveryStatusSnapshot | null>(null);
  const [jobs, setJobs] = useState<ScheduledJob[]>([]);
  const [skills, setSkills] = useState<SkillEntry[]>([]);
  const [mcpConfigs, setMcpConfigs] = useState<Record<string, McpServerConfigView>>({});
  const [sseConnected, setSseConnected] = useState(false);

  const lastEventIdRef = useRef<number>(0);
  const messagesEndRef = useRef<HTMLDivElement | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const demoStreamRef = useRef<{ cancelled: boolean; timer: number | null }>({
    cancelled: false,
    timer: null,
  });

  const dict = getDict(locale);
  const activeModel = models.find((m) => m.id === activeModelId) ?? models[0] ?? null;
  const localizedArticles = useMemo(
    () => articles.map((a) => localizeArticle(a, locale)),
    [articles, locale]
  );
  const localizedActiveArticle = useMemo(
    () => (activeArticle ? localizeArticle(activeArticle, locale) : null),
    [activeArticle, locale]
  );
  const localizedLastMutation = useMemo(
    () => (lastMutation ? localizeMutation(lastMutation, locale) : null),
    [lastMutation, locale]
  );

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    localStorage.setItem('nova_theme', theme);
  }, [theme]);

  useEffect(() => {
    localStorage.setItem('nova_locale', locale);
    document.documentElement.lang = locale === 'zh' ? 'zh-CN' : 'en';
  }, [locale]);

  // Global Cmd/Ctrl+K shortcut
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setCmdOpen((v) => !v);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  const loadAll = useCallback(async () => {
    try {
      const [h, md, th, g, at, ms, sup, prop, hf, art, apr, tr, dlv, jb, sk, mc] =
        await Promise.all([
          api.health(),
          api.listModels(),
          api.listThreads(),
          api.memoryGraph(),
          api.listAtoms(),
          api.memoryStats(),
          api.supersessions(),
          api.proposals(),
          api.hotFiles(),
          api.articles(),
          api.approvals(),
          api.traces(),
          api.deliveryStatus(),
          api.schedulerJobs(),
          api.skills(),
          api.listMcp(),
        ]);
      setHealth(h);
      setModels(md.models);
      setTemplates(md.templates);
      setThreads(th.threads);
      setGraph(g);
      setAtoms(at.atoms);
      setMemStats(ms);
      setSupersessions(sup.entries);
      setProposals(prop.proposals);
      setHotFiles(hf.files);
      setArticles(art.articles);
      if (art.articles.length > 0) {
        setActiveArticle((prev) => prev ?? art.articles[0]);
      }
      setApprovals(apr.approvals);
      setTraces(tr.traces);
      setDelivery(dlv);
      setJobs(jb.jobs);
      setSkills(sk.skills);
      setMcpConfigs(mc.configs);
    } catch {
      // auth gate handles unauthorized states
    }
  }, []);

  const loadMessages = useCallback(async (tid: string) => {
    try {
      const res = await api.threadMessages(tid);
      setMessages(res.messages);
    } catch {
      // ignore
    }
  }, []);

  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: 'smooth', block: 'end' });
  }, [messages.length, streamText]);

  // Bootstrap authentication + Telegram Mini App auto-auth
  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const st = await api.authStatus();
        if (cancelled) return;
        setAuthNeeded(st.auth_required);
        if (st.authenticated || !st.auth_required) {
          setAuthed(true);
          await loadAll();
          await loadMessages('main');
          return;
        }
        const tgWebApp = (window as unknown as { Telegram?: { WebApp?: { initData?: string } } })
          .Telegram?.WebApp;
        if (tgWebApp?.initData) {
          await api.tmaAuth(tgWebApp.initData);
          if (!cancelled) {
            setAuthed(true);
            await loadAll();
            await loadMessages('main');
          }
          return;
        }
        setAuthed(false);
      } catch {
        setAuthed(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [loadAll, loadMessages]);

  // Deep-link `#article/{id}`
  useEffect(() => {
    const syncHash = () => {
      const h = window.location.hash;
      if (h.startsWith('#article/')) {
        const id = decodeURIComponent(h.slice('#article/'.length));
        const found = articles.find((a) => a.id === id);
        if (found) {
          setActiveArticle(found);
          setTab('reader');
        }
      }
    };
    syncHash();
    window.addEventListener('hashchange', syncHash);
    return () => window.removeEventListener('hashchange', syncHash);
  }, [articles]);

  // Resumable AG-UI SSE connection (`Last-Event-ID`)
  useEffect(() => {
    if (!authed) return;
    let es: EventSource | null = null;
    let retryTimer: number | null = null;
    let disposed = false;

    const connect = () => {
      if (disposed) return;
      es = new EventSource(api.sseUrl(lastEventIdRef.current));
      es.onopen = () => setSseConnected(true);
      es.onmessage = (evt) => {
        if (evt.lastEventId) {
          const parsedId = Number(evt.lastEventId);
          if (!Number.isNaN(parsedId)) lastEventIdRef.current = parsedId;
        }
        try {
          const ev = JSON.parse(evt.data) as AgUiEvent;
          switch (ev.type) {
            case 'RUN_STARTED':
              setSending(true);
              setStreamText('');
              setStreamReasoning('');
              setStreamError('');
              setLastMutation(null);
              setLastPushback(null);
              break;
            case 'MEMORY_MUTATED':
              setLastMutation({
                action: ev.action,
                kind: ev.kind,
                new_id: ev.new_id,
                new_subject: ev.new_subject,
                new_content: ev.new_content,
                old_id: ev.old_id ?? null,
                old_subject: ev.old_subject ?? null,
                old_content: ev.old_content ?? null,
                reason: ev.action,
              });
              setHighlightNodeIds([ev.new_id, ...(ev.old_id ? [ev.old_id] : [])]);
              setPulseCount((c) => c + 1);
              void loadAll();
              break;
            case 'PUSHBACK_DETECTED':
              setLastPushback({
                atom_id: ev.atom_id,
                kind: 'constraint',
                subject: ev.subject,
                content: ev.content,
                recorded_date: ev.recorded_date,
                trigger_summary: ev.trigger_summary,
              });
              setHighlightNodeIds([ev.atom_id]);
              break;
            case 'RECALL_COMPLETED':
              setLastTurnHits(ev.hits);
              setLastRecallLatencyMs(ev.latency_ms);
              if (ev.hits.length > 0) setPulseCount((c) => c + 1);
              break;
            case 'REASONING_DELTA':
              setStreamReasoning((prev) => prev + ev.delta);
              break;
            case 'TEXT_DELTA':
              setStreamText((prev) => prev + ev.delta);
              break;
            case 'ARTIFACT_CREATED':
              setActiveArtifact(ev.artifact);
              break;
            case 'APPROVAL_REQUIRED':
              setApprovals((prev) => [
                ...prev.filter((a) => a.approval_id !== ev.approval_id),
                {
                  approval_id: ev.approval_id,
                  run_id: ev.run_id,
                  tool_name: ev.tool_name,
                  reason: ev.reason,
                  tainted: ev.tainted,
                  arguments_preview: ev.arguments_preview,
                  created_at: new Date().toISOString(),
                },
              ]);
              break;
            case 'RUN_FINISHED': {
              setSending(false);
              setLastTurnElapsed(ev.elapsed_ms);
              const pct =
                ev.usage.prompt_tokens > 0
                  ? (ev.usage.cache_read_tokens * 100) / ev.usage.prompt_tokens
                  : 0;
              setLastCachePct(pct);
              setStreamText('');
              setStreamReasoning('');
              void loadMessages(ev.thread_id);
              void loadAll();
              break;
            }
            case 'RUN_CANCELLED':
              setSending(false);
              setStreamText('');
              setStreamReasoning('');
              void loadMessages(ev.thread_id);
              break;
            case 'RUN_ERROR':
              setSending(false);
              setStreamError(ev.message);
              void loadAll();
              break;
          }
        } catch {
          // ignore keepalive comments
        }
      };
      es.onerror = () => {
        setSseConnected(false);
        es?.close();
        if (!disposed) retryTimer = window.setTimeout(connect, 2500);
      };
    };

    connect();
    return () => {
      disposed = true;
      es?.close();
      if (retryTimer !== null) window.clearTimeout(retryTimer);
    };
  }, [authed, loadAll, loadMessages]);

  const handleLoginSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setAuthError('');
    try {
      await api.login(password);
      setAuthed(true);
      await loadAll();
      await loadMessages('main');
    } catch (err) {
      setAuthError(err instanceof Error ? err.message : 'Login failed');
    }
  };

  const handleFileChange = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const files = e.target.files;
    if (!files) return;
    const next: Attachment[] = [];
    for (const f of Array.from(files).slice(0, 4)) {
      if (f.size > 5 * 1024 * 1024) continue;
      if (f.type.startsWith('image/')) {
        const dataUrl = await new Promise<string>((resolve) => {
          const reader = new FileReader();
          reader.onload = () => resolve(String(reader.result || ''));
          reader.readAsDataURL(f);
        });
        next.push({ name: f.name, mime_type: f.type, data_url: dataUrl });
      } else {
        const txt = await f.text();
        next.push({
          name: f.name,
          mime_type: f.type || 'text/plain',
          text_content: txt.slice(0, 24_000),
        });
      }
    }
    setAttachments((prev) => [...prev, ...next]);
    e.target.value = '';
  };

  const anyReadyModel = models.some((m) => m.has_api_key || !m.requires_api_key);

  const runDemoPreviewTurn = async (promptText: string) => {
    if (demoStreamRef.current.timer !== null) {
      window.clearTimeout(demoStreamRef.current.timer);
    }
    const token = { cancelled: false, timer: null as number | null };
    demoStreamRef.current = token;

    const nowIso = new Date().toISOString();
    const userMsg: ChatMessage = {
      id: `demo-u-${Date.now()}`,
      thread_id: activeThreadId,
      role: 'user',
      content: promptText,
      created_at: nowIso,
    };
    setMessages((prev) => [...prev, userMsg]);
    setLastActiveQuery(promptText);
    setStreamError('');
    setStreamText('');
    setStreamReasoning('');
    setLastMutation(null);
    setLastPushback(null);
    setSending(true);

    try {
      const t0 = performance.now();
      const liveCheck = await api.memoryLiveCheck(promptText);
      if (token.cancelled) return;
      const recall = liveCheck.recall;
      setLastTurnHits(recall.hits);
      setLastRecallLatencyMs(recall.latency_ms);
      setLastMutation(liveCheck.mutation);
      setLastPushback(liveCheck.pushback);
      if (liveCheck.mutation) {
        setHighlightNodeIds([
          liveCheck.mutation.new_id,
          ...(liveCheck.mutation.old_id ? [liveCheck.mutation.old_id] : []),
        ]);
        setPulseCount((c) => c + 1);
        await loadAll();
      } else if (liveCheck.pushback) {
        setHighlightNodeIds([liveCheck.pushback.atom_id]);
        setPulseCount((c) => c + 1);
      } else if (recall.hits.length > 0) {
        setPulseCount((c) => c + 1);
      }

      const preview = buildDemoPreviewReply(
        promptText,
        recall.hits,
        recall.skipped,
        recall.latency_ms,
        locale,
        liveCheck.mutation,
        liveCheck.pushback,
        atoms
      );
      setStreamReasoning(preview.reasoning);

      await new Promise<void>((resolve) => {
        token.timer = window.setTimeout(resolve, 260);
      });
      if (token.cancelled) return;

      const chunks = preview.content.match(/.{1,14}(\s|$)|\S+|\s+/g) ?? [preview.content];
      let built = '';
      for (const ch of chunks) {
        if (token.cancelled) return;
        built += ch;
        setStreamText(built);
        await new Promise<void>((resolve) => {
          token.timer = window.setTimeout(resolve, 18);
        });
      }
      if (token.cancelled) return;

      const elapsed = Math.round(performance.now() - t0);
      setLastTurnElapsed(elapsed);
      setLastCachePct(recall.skipped ? 98 : 89);
      const assistantMsg: ChatMessage = {
        id: `demo-a-${Date.now()}`,
        thread_id: activeThreadId,
        role: 'assistant',
        content: preview.content,
        reasoning_content: preview.reasoning,
        model: '__demo_preview__',
        created_at: new Date().toISOString(),
      };
      setMessages((prev) => [...prev, assistantMsg]);
    } catch (err) {
      if (!token.cancelled) {
        setStreamError(err instanceof Error ? err.message : 'Preview recall failed');
      }
    } finally {
      if (!token.cancelled) {
        setSending(false);
        setStreamText('');
        setStreamReasoning('');
      }
    }
  };

  const sendPromptText = async (rawText: string, payloadAttachments: Attachment[] = []) => {
    const clean = rawText.trim();
    if ((!clean && payloadAttachments.length === 0) || sending) return;
    setComposer('');
    setAttachments([]);
    setStreamError('');

    if (!anyReadyModel && payloadAttachments.length === 0) {
      await runDemoPreviewTurn(clean);
      return;
    }

    setLastActiveQuery(clean);
    setSending(true);
    try {
      await api.submitChat(activeThreadId, clean, {
        reasoning_effort: reasoningEffort,
        model_profile_id: activeModelId,
        attachments: payloadAttachments,
      });
      await loadMessages(activeThreadId);
    } catch (err) {
      setSending(false);
      setStreamError(err instanceof Error ? err.message : 'Send failed');
    }
  };

  const handleSendChat = async (e: React.FormEvent) => {
    e.preventDefault();
    await sendPromptText(composer, [...attachments]);
  };

  const handleStopChat = async () => {
    demoStreamRef.current.cancelled = true;
    if (demoStreamRef.current.timer !== null) {
      window.clearTimeout(demoStreamRef.current.timer);
      demoStreamRef.current.timer = null;
    }
    if (anyReadyModel) {
      await api.cancelChat(activeThreadId);
    }
    setSending(false);
    setStreamText('');
    setStreamReasoning('');
  };

  const handleRegenerate = async () => {
    if (sending) return;
    if (!anyReadyModel && lastActiveQuery) {
      setMessages((prev) => (prev.length >= 2 ? prev.slice(0, -2) : []));
      await runDemoPreviewTurn(lastActiveQuery);
      return;
    }
    setStreamError('');
    setSending(true);
    try {
      await api.regenerateChat(activeThreadId, {
        reasoning_effort: reasoningEffort,
        model_profile_id: activeModelId,
      });
    } catch (err) {
      setSending(false);
      setStreamError(err instanceof Error ? err.message : 'Regenerate failed');
    }
  };

  const handleNewThread = async () => {
    const label = locale === 'zh' ? `分支 ${threads.length + 1}` : `Branch ${threads.length + 1}`;
    const created = await api.createThread(label);
    setActiveThreadId(created.id);
    setLastMutation(null);
    setLastPushback(null);
    await loadAll();
    await loadMessages(created.id);
  };

  const handleRenameSubmit = async (id: string) => {
    if (renameDraft.trim()) {
      await api.renameThread(id, renameDraft.trim());
      await loadAll();
    }
    setRenamingId(null);
  };

  const handleDeleteThread = async (id: string) => {
    await api.deleteThread(id);
    if (activeThreadId === id) {
      setActiveThreadId('main');
      setLastMutation(null);
      setLastPushback(null);
      await loadMessages('main');
    }
    await loadAll();
  };

  const handleOpenMermaidInCanvas = (code: string) => {
    setActiveArtifact({
      id: `mmd_${Date.now()}`,
      kind: 'mermaid',
      title: 'Mermaid Diagram',
      content: code,
      created_at: new Date().toISOString(),
    });
    setMobileCanvasOpen(true);
  };

  const handleCopyMessage = async (id: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedMsgId(id);
      setTimeout(() => setCopiedMsgId(null), 1500);
    } catch {
      // ignore
    }
  };

  if (authNeeded && !authed) {
    return (
      <div className="relative flex min-h-screen items-center justify-center p-4">
        <AmbientParticles theme={theme} pulseTrigger={0} />
        <motion.form
          initial={{ opacity: 0, y: 12, scale: 0.97 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          onSubmit={handleLoginSubmit}
          className="nova-surface relative z-10 w-full max-w-sm rounded-2xl p-6"
        >
          <div className="flex items-center gap-2 text-base font-semibold">
            <Lock className="h-4 w-4" style={{ color: 'var(--accent)' }} />
            <span>{dict.unlockTitle}</span>
          </div>
          <p className="mt-1 text-xs" style={{ color: 'var(--text-secondary)' }}>
            {dict.unlockSub}
          </p>
          <input
            type="password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            placeholder={dict.passwordPlaceholder}
            className="mt-4 w-full rounded-xl border hairline px-3 py-2 text-sm outline-none focus:border-teal-400"
            style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
            autoFocus
          />
          {authError && <div className="mt-2 text-xs text-rose-400">{authError}</div>}
          <button
            type="submit"
            className="mt-4 w-full rounded-xl py-2.5 text-sm font-semibold transition hover:opacity-90"
            style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
          >
            {dict.unlockButton}
          </button>
        </motion.form>
      </div>
    );
  }

  const navItems: Array<[TabKey, string, React.FC<{ className?: string }>]> = [
    ['workspace', dict.navWorkspace, MessageSquare],
    ['brain', dict.navBrain, Brain],
    ['reader', dict.navReader, BookOpen],
    ['system', dict.navSettings, Activity],
  ];

  const pendingCount = proposals.filter((p) => p.status === 'pending').length + approvals.length;

  return (
    <div className="nova-atmosphere relative flex h-screen w-screen flex-col overflow-hidden md:flex-row">
      <AmbientParticles theme={theme} pulseTrigger={pulseCount} />

      {/* Left / Mobile Top Navigation Rail */}
      <nav
        aria-label="Primary Navigation"
        className="nova-rail relative z-20 flex shrink-0 items-center justify-between border-b px-3 py-2 md:w-60 md:flex-col md:items-stretch md:justify-between md:border-r md:border-b-0 md:p-4"
      >
        <div className="flex items-center gap-2.5 md:flex-col md:items-stretch md:gap-5">
          {/* Brand Header */}
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2.5">
              <div
                className="flex h-8 w-8 items-center justify-center rounded-xl border"
                style={{
                  borderColor: 'var(--accent)',
                  backgroundColor: 'var(--accent-soft)',
                }}
              >
                <NovaSheddingRing className="h-5 w-5" />
              </div>
              <div>
                <div className="text-sm font-semibold tracking-tight">Nova</div>
                <div
                  className="hidden text-[10px] md:block"
                  style={{ color: 'var(--text-muted)' }}
                >
                  {dict.brandSub} · v{health?.version ?? '0.5.0'}
                </div>
              </div>
            </div>
            <span
              title={sseConnected ? dict.liveConnected : dict.reconnecting}
              className="hidden h-2 w-2 rounded-full md:inline-block"
              style={{ backgroundColor: sseConnected ? 'var(--accent)' : 'var(--amber)' }}
            />
          </div>

          {/* Fluid Shared-Element Spring Nav Tabs */}
          <div className="flex items-center gap-1 md:flex-col md:items-stretch">
            {navItems.map(([key, label, Icon]) => {
              const active = tab === key;
              return (
                <button
                  key={key}
                  type="button"
                  aria-label={label}
                  title={label}
                  onClick={() => setTab(key)}
                  className="relative flex items-center gap-2.5 rounded-xl px-2.5 py-2 text-xs font-medium transition-colors md:px-3"
                  style={{
                    color: active ? 'var(--text-primary)' : 'var(--text-secondary)',
                  }}
                >
                  {active && (
                    <motion.span
                      layoutId="nova-nav-pill"
                      transition={{ type: 'spring', stiffness: 420, damping: 32 }}
                      className="absolute inset-0 rounded-xl border hairline"
                      style={{ backgroundColor: 'var(--bg-active)' }}
                    />
                  )}
                  <span className="relative z-10 flex w-full items-center gap-2.5">
                    <Icon className="h-4 w-4 shrink-0" />
                    <span className="hidden sm:inline">{label}</span>
                    {key === 'brain' && memStats && (
                      <span
                        className="ml-auto hidden rounded-md px-1.5 py-0.5 font-mono text-[10px] md:inline"
                        style={{
                          backgroundColor: 'var(--bg-hover)',
                          color: 'var(--text-muted)',
                        }}
                      >
                        {memStats.atoms_active}
                      </span>
                    )}
                  </span>
                </button>
              );
            })}
          </div>
        </div>

        {/* Utility Controls (Theme / Locale / X-Ray / Command Palette) */}
        <div className="flex items-center gap-1 md:flex-col md:items-stretch md:gap-2.5">
          <button
            type="button"
            onClick={() => setCmdOpen(true)}
            aria-label={dict.searchShortcut}
            title={`${dict.searchShortcut} (Ctrl+K)`}
            className="hidden items-center justify-between rounded-xl border hairline px-3 py-2 text-xs transition hover:bg-white/5 md:flex"
            style={{ color: 'var(--text-muted)' }}
          >
            <span className="flex items-center gap-2">
              <Command className="h-3.5 w-3.5" /> {dict.searchShortcut}
            </span>
            <kbd className="rounded border hairline px-1.5 py-0.5 font-mono text-[10px]">
              ⌘K
            </kbd>
          </button>

          <div className="flex items-center gap-1 md:grid md:grid-cols-3">
            <button
              type="button"
              aria-label={theme === 'dark' ? dict.switchToLight : dict.switchToDark}
              title={theme === 'dark' ? dict.switchToLight : dict.switchToDark}
              onClick={() => setTheme((t) => (t === 'dark' ? 'light' : 'dark'))}
              className="flex items-center justify-center rounded-xl border hairline p-2 transition hover:bg-white/10"
              style={{ color: 'var(--text-secondary)' }}
            >
              {theme === 'dark' ? <Sun className="h-3.5 w-3.5" /> : <Moon className="h-3.5 w-3.5" />}
            </button>
            <button
              type="button"
              aria-label={dict.toggleLanguage}
              title="EN / 中文"
              onClick={() => setLocale((l) => (l === 'zh' ? 'en' : 'zh'))}
              className="flex items-center justify-center gap-1 rounded-xl border hairline px-2 py-2 text-[11px] font-semibold transition hover:bg-white/10"
              style={{ color: 'var(--text-secondary)' }}
            >
              <Globe className="h-3.5 w-3.5" />
              <span className="hidden md:inline">{locale === 'zh' ? 'EN' : '中'}</span>
            </button>
            <button
              type="button"
              aria-label={dict.devXrayMode}
              title={dict.devXrayMode}
              onClick={() => setShowXRay((v) => !v)}
              className="flex items-center justify-center rounded-xl border p-2 transition"
              style={{
                borderColor: showXRay ? 'var(--accent)' : 'var(--border-hairline)',
                backgroundColor: showXRay ? 'var(--accent-soft)' : 'transparent',
                color: showXRay ? 'var(--accent)' : 'var(--text-secondary)',
              }}
            >
              <Eye className="h-3.5 w-3.5" />
            </button>
          </div>

          {/* Active Model Quick Status Card (Desktop) */}
          <button
            type="button"
            onClick={() => setTab('system')}
            className="nova-elevated hidden rounded-xl p-3 text-left text-[11px] transition hover:border-teal-400 md:block"
          >
            <div className="flex items-center justify-between">
              <span style={{ color: 'var(--text-muted)' }}>{dict.modelLabel}</span>
              <span
                className="inline-block h-1.5 w-1.5 rounded-full"
                style={{
                  backgroundColor: activeModel?.has_api_key ? 'var(--accent)' : 'var(--amber)',
                }}
              />
            </div>
            <div className="mt-1 truncate font-mono font-semibold" style={{ color: 'var(--text-primary)' }}>
              {activeModel?.model ?? health?.primary_model ?? 'glm-5.4'}
            </div>
          </button>
        </div>
      </nav>

      {/* Main Content Stage */}
      <main className="relative z-10 flex min-h-0 min-w-0 flex-1 overflow-hidden">
        <AnimatePresence mode="wait">
          {tab === 'workspace' && (
            <motion.div
              key="workspace"
              initial={{ opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -4 }}
              transition={{ duration: 0.18 }}
              className="grid h-full w-full grid-cols-1 lg:grid-cols-[1fr_360px]"
            >
              {/* Chat Column */}
              <section className="flex min-h-0 min-w-0 flex-col">
                {/* Thread Bar */}
                <header className="nova-rail flex flex-wrap items-center justify-between gap-2 border-b px-4 py-2.5">
                  <div className="flex min-w-0 items-center gap-1.5 overflow-x-auto scrollbar-thin">
                    {threads.map((th) => {
                      const isActive = activeThreadId === th.id;
                      const label = th.is_canonical ? dict.mainTimeline : th.title;
                      return (
                        <div
                          key={th.id}
                          className="inline-flex shrink-0 items-center gap-1 rounded-xl border px-2.5 py-1 text-xs transition"
                          style={{
                            borderColor: isActive ? 'var(--accent)' : 'var(--border-hairline)',
                            backgroundColor: isActive ? 'var(--accent-soft)' : 'transparent',
                            color: isActive ? 'var(--accent)' : 'var(--text-secondary)',
                          }}
                        >
                          {renamingId === th.id ? (
                            <input
                              autoFocus
                              value={renameDraft}
                              onChange={(e) => setRenameDraft(e.target.value)}
                              onBlur={() => void handleRenameSubmit(th.id)}
                              onKeyDown={(e) => {
                                if (e.key === 'Enter') void handleRenameSubmit(th.id);
                                if (e.key === 'Escape') setRenamingId(null);
                              }}
                              className="w-28 bg-transparent text-xs outline-none"
                              style={{ color: 'var(--text-primary)' }}
                            />
                          ) : (
                            <button
                              type="button"
                              onClick={() => {
                                setActiveThreadId(th.id);
                                setLastMutation(null);
                                setLastPushback(null);
                                void loadMessages(th.id);
                              }}
                              className="inline-flex items-center gap-1.5"
                            >
                              <GitBranch className="h-3 w-3" />
                              <span>{label}</span>
                            </button>
                          )}
                          {isActive && !th.is_canonical && renamingId !== th.id && (
                            <>
                              <button
                                type="button"
                                aria-label={dict.renameThread}
                                onClick={() => {
                                  setRenamingId(th.id);
                                  setRenameDraft(th.title);
                                }}
                                className="ml-0.5 rounded p-0.5 opacity-70 hover:opacity-100"
                              >
                                <Pencil className="h-2.5 w-2.5" />
                              </button>
                              <button
                                type="button"
                                aria-label={dict.deleteThread}
                                onClick={() => void handleDeleteThread(th.id)}
                                className="rounded p-0.5 text-rose-400 opacity-70 hover:opacity-100"
                              >
                                <Trash2 className="h-2.5 w-2.5" />
                              </button>
                            </>
                          )}
                        </div>
                      );
                    })}
                    <button
                      type="button"
                      onClick={handleNewThread}
                      className="inline-flex shrink-0 items-center gap-1 rounded-xl border border-dashed hairline px-2.5 py-1 text-xs transition hover:border-teal-400"
                      style={{ color: 'var(--text-secondary)' }}
                    >
                      <Plus className="h-3 w-3" /> {dict.newBranch}
                    </button>
                  </div>

                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => setImportOpen(true)}
                      className="inline-flex items-center gap-1.5 rounded-xl border px-2.5 py-1 text-xs font-medium transition hover:bg-white/10"
                      style={{
                        borderColor: 'var(--accent)',
                        backgroundColor: 'var(--accent-soft)',
                        color: 'var(--accent)',
                      }}
                    >
                      <Upload className="h-3 w-3" />
                      <span className="hidden sm:inline">{dict.importHistoryCta}</span>
                    </button>
                    <button
                      type="button"
                      aria-label={dict.openCanvas}
                      onClick={() => setMobileCanvasOpen(true)}
                      className="inline-flex items-center gap-1.5 rounded-xl border hairline px-2.5 py-1 text-xs lg:hidden"
                      style={{ backgroundColor: 'var(--bg-elevated)', color: 'var(--text-primary)' }}
                    >
                      <PanelRightOpen className="h-3.5 w-3.5" style={{ color: 'var(--accent)' }} />
                      <span>{dict.openCanvas}</span>
                      {pendingCount > 0 && (
                        <span
                          className="rounded-full px-1.5 font-mono text-[10px]"
                          style={{ backgroundColor: 'var(--amber-soft)', color: 'var(--amber)' }}
                        >
                          {pendingCount}
                        </span>
                      )}
                    </button>
                  </div>
                </header>

                {/* Messages Stream */}
                <div className="scrollbar-thin flex-1 space-y-4 overflow-y-auto px-4 py-5 md:px-8">
                  {messages.length === 0 && !sending && (
                    <motion.div
                      initial={{ opacity: 0, y: 12 }}
                      animate={{ opacity: 1, y: 0 }}
                      className="nova-glass-island mx-auto max-w-2xl rounded-3xl p-6 sm:p-8"
                    >
                      <div className="font-editorial text-2xl font-semibold tracking-tight sm:text-3xl">
                        {dict.welcomeTitle}
                      </div>
                      <p
                        className="mt-2.5 text-sm leading-relaxed"
                        style={{ color: 'var(--text-secondary)' }}
                      >
                        {dict.welcomeBody}
                      </p>

                      <div className="mt-5 flex flex-wrap gap-2.5">
                        <button
                          type="button"
                          onClick={() => setImportOpen(true)}
                          className="inline-flex items-center gap-1.5 rounded-xl px-4 py-2 text-xs font-semibold transition hover:opacity-90"
                          style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
                        >
                          <Upload className="h-3.5 w-3.5" /> {dict.importHistoryCta}
                        </button>
                        {!anyReadyModel && (
                          <button
                            type="button"
                            onClick={() => setOnboardingOpen(true)}
                            className="inline-flex items-center gap-1.5 rounded-xl border hairline px-4 py-2 text-xs font-medium hover:bg-white/10"
                            style={{ color: 'var(--text-primary)' }}
                          >
                            <Cpu className="h-3.5 w-3.5" style={{ color: 'var(--accent)' }} />{' '}
                            {dict.setupModelCta}
                          </button>
                        )}
                        <button
                          type="button"
                          onClick={() => setTab('brain')}
                          className="inline-flex items-center gap-1.5 rounded-xl border hairline px-4 py-2 text-xs font-medium hover:bg-white/10"
                          style={{ color: 'var(--text-primary)' }}
                        >
                          <Brain className="h-3.5 w-3.5" style={{ color: 'var(--accent)' }} />{' '}
                          {dict.tryBrainCta}
                        </button>
                      </div>

                      <div className="mt-6 border-t hairline pt-4">
                        <div
                          className="mb-2.5 flex items-center gap-1.5 text-[11px] font-medium"
                          style={{ color: 'var(--text-muted)' }}
                        >
                          <NovaSheddingRing className="h-3.5 w-3.5 shrink-0" />
                          <span>{dict.tryDemoPrompt}</span>
                        </div>
                        <div className="grid gap-2 sm:grid-cols-2">
                          {DEMO_RECALL_PRESETS[locale].slice(0, 4).map((p) => (
                            <button
                              key={p}
                              type="button"
                              onClick={() => void sendPromptText(p)}
                              className="nova-elevated rounded-xl px-3.5 py-2.5 text-left text-xs leading-snug transition hover:border-teal-400"
                              style={{ color: 'var(--text-primary)' }}
                            >
                              {p}
                            </button>
                          ))}
                        </div>
                      </div>
                    </motion.div>
                  )}

                  {messages.map((m, idx) => (
                    <motion.div
                      key={m.id}
                      initial={{ opacity: 0, y: 8 }}
                      animate={{ opacity: 1, y: 0 }}
                      transition={{ type: 'spring', stiffness: 360, damping: 32 }}
                      className={`mx-auto max-w-3xl ${
                        m.role === 'user' ? 'flex justify-end' : ''
                      }`}
                    >
                      {m.role === 'user' ? (
                        <div
                          className="max-w-[85%] rounded-2xl border px-4 py-2.5 text-sm leading-relaxed"
                          style={{
                            borderColor: 'var(--accent)',
                            backgroundColor: 'var(--accent-soft)',
                            color: 'var(--text-primary)',
                          }}
                        >
                          {m.attachments && m.attachments.length > 0 && (
                            <div className="mb-2 flex flex-wrap gap-2">
                              {m.attachments.map((att, ai) =>
                                att.data_url ? (
                                  <img
                                    key={ai}
                                    src={att.data_url}
                                    alt={att.name}
                                    className="h-24 w-24 rounded-lg border hairline object-cover"
                                  />
                                ) : (
                                  <span
                                    key={ai}
                                    className="inline-flex items-center gap-1 rounded-lg border hairline px-2 py-1 font-mono text-[11px]"
                                  >
                                    <Paperclip className="h-3 w-3" /> {att.name}
                                  </span>
                                )
                              )}
                            </div>
                          )}
                          <div className="whitespace-pre-wrap">{m.content}</div>
                        </div>
                      ) : (
                        <div className="nova-surface w-full rounded-2xl px-4 py-3.5 text-sm">
                          {idx === messages.length - 1 && localizedLastMutation && (
                            <button
                              type="button"
                              onClick={() => setTab('brain')}
                              className="mb-3 flex w-full flex-col gap-1 rounded-xl border px-3 py-2 text-left text-xs transition hover:opacity-90"
                              style={{
                                borderColor:
                                  localizedLastMutation.action === 'superseded'
                                    ? 'var(--amber)'
                                    : 'var(--accent)',
                                backgroundColor:
                                  localizedLastMutation.action === 'superseded'
                                    ? 'var(--amber-soft)'
                                    : 'var(--accent-soft)',
                              }}
                            >
                              <div className="flex items-center justify-between gap-2 font-semibold">
                                <span
                                  style={{
                                    color:
                                      localizedLastMutation.action === 'superseded'
                                        ? 'var(--amber)'
                                        : 'var(--accent)',
                                  }}
                                >
                                  ↻{' '}
                                  {localizedLastMutation.action === 'superseded'
                                    ? dict.liveMutationUpdated
                                    : dict.liveMutationCreated}
                                  : {localizedLastMutation.new_subject}
                                </span>
                                <span className="font-mono text-[10px] opacity-80">
                                  {dict.tryBrainCta} →
                                </span>
                              </div>
                              {localizedLastMutation.old_content && (
                                <div className="truncate text-[11px] line-through opacity-75">
                                  {localizedLastMutation.old_content}
                                </div>
                              )}
                            </button>
                          )}
                          {idx === messages.length - 1 && lastPushback && !lastMutation && (
                            <button
                              type="button"
                              onClick={() => setTab('brain')}
                              className="mb-3 flex w-full items-center justify-between gap-2 rounded-xl border px-3 py-2 text-left text-xs transition hover:opacity-90"
                              style={{
                                borderColor: 'var(--amber)',
                                backgroundColor: 'var(--amber-soft)',
                              }}
                            >
                              <span className="inline-flex items-center gap-1.5 font-semibold" style={{ color: 'var(--amber)' }}>
                                <ShieldAlert className="h-3.5 w-3.5 shrink-0" />
                                <span>
                                  {dict.pushbackBannerTitle} · {lastPushback.recorded_date}
                                </span>
                              </span>
                              <span className="font-mono text-[10px] opacity-80">
                                {dict.tryBrainCta} →
                              </span>
                            </button>
                          )}
                          {idx === messages.length - 1 &&
                            (lastTurnHits.length > 0 || lastTurnElapsed > 0) && (
                              <TurnXRayPanel
                                elapsedMs={lastTurnElapsed}
                                hits={lastTurnHits}
                                cacheHitPct={lastCachePct}
                                reasoning={m.reasoning_content}
                                showXRay={showXRay}
                                locale={locale}
                                dict={dict}
                              />
                            )}
                          <MarkdownArticle
                            markdown={m.content}
                            theme={theme}
                            dict={dict}
                            onOpenMermaid={handleOpenMermaidInCanvas}
                          />
                          <div
                            className="mt-3 flex flex-wrap items-center justify-between gap-2 border-t hairline pt-2 text-[11px]"
                            style={{ color: 'var(--text-muted)' }}
                          >
                            <div className="flex flex-wrap items-center gap-2">
                              {m.model === '__demo_preview__' ? (
                                <>
                                  <span
                                    className="rounded-full px-2 py-0.5 font-mono text-[10px] font-medium"
                                    style={{
                                      backgroundColor: 'var(--amber-soft)',
                                      color: 'var(--amber)',
                                    }}
                                  >
                                    {dict.demoPreviewBadge} · {dict.demoRealRecallTag}
                                  </span>
                                  <button
                                    type="button"
                                    onClick={() => setOnboardingOpen(true)}
                                    className="underline decoration-dotted underline-offset-4 transition hover:opacity-80"
                                    style={{ color: 'var(--accent)' }}
                                  >
                                    {dict.setupModelCta}
                                  </button>
                                </>
                              ) : (
                                <span className="font-mono">
                                  {m.model || activeModel?.model || 'Nova'}
                                </span>
                              )}
                            </div>
                            <div className="flex items-center gap-2">
                              <button
                                type="button"
                                onClick={() => void handleCopyMessage(m.id, m.content)}
                                className="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 hover:bg-white/10"
                              >
                                {copiedMsgId === m.id ? (
                                  <Check className="h-3 w-3" style={{ color: 'var(--accent)' }} />
                                ) : (
                                  <Copy className="h-3 w-3" />
                                )}
                                {copiedMsgId === m.id ? dict.copied : dict.copy}
                              </button>
                              {idx === messages.length - 1 && (
                                <button
                                  type="button"
                                  onClick={() => void handleRegenerate()}
                                  className="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 hover:bg-white/10"
                                >
                                  <RotateCw className="h-3 w-3" /> {dict.regenerate}
                                </button>
                              )}
                            </div>
                          </div>
                        </div>
                      )}
                    </motion.div>
                  ))}

                  {/* Live Streaming Card with Calm Thinking Shimmer & Breathing Caret */}
                  {sending && (
                    <motion.div
                      initial={{ opacity: 0, y: 8 }}
                      animate={{ opacity: 1, y: 0 }}
                      className="nova-surface mx-auto max-w-3xl rounded-2xl px-4 py-3.5 text-sm"
                      style={{ borderColor: 'var(--accent)' }}
                    >
                      <div className="mb-2 flex items-center justify-between gap-2 text-xs">
                        <span className="thinking-shimmer font-medium">
                          {streamText ? dict.streamingReply : dict.thinkingProgress}
                        </span>
                        <span className="font-mono text-[11px]" style={{ color: 'var(--text-muted)' }}>
                          {activeModel?.model}
                        </span>
                      </div>
                      {streamReasoning && showXRay && (
                        <div
                          className="mb-2.5 max-h-28 overflow-y-auto rounded-xl p-2.5 text-xs"
                          style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-muted)' }}
                        >
                          {streamReasoning}
                        </div>
                      )}
                      {streamText && (
                        <div>
                          <MarkdownArticle markdown={streamText} theme={theme} dict={dict} />
                          <span className="streaming-caret" />
                        </div>
                      )}
                    </motion.div>
                  )}

                  {streamError && (
                    <motion.div
                      initial={{ opacity: 0, y: 6 }}
                      animate={{ opacity: 1, y: 0 }}
                      className="mx-auto max-w-3xl rounded-2xl border px-4 py-3 text-xs"
                      style={{
                        borderColor: 'var(--amber)',
                        backgroundColor: 'var(--amber-soft)',
                        color: 'var(--text-primary)',
                      }}
                    >
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <span>{streamError}</span>
                        <button
                          type="button"
                          onClick={() => setOnboardingOpen(true)}
                          className="rounded-lg px-3 py-1 font-semibold"
                          style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
                        >
                          {dict.setupModelCta}
                        </button>
                      </div>
                      {lastTurnHits.length > 0 && (
                        <div className="mt-2.5">
                          <TurnXRayPanel
                            elapsedMs={0}
                            hits={lastTurnHits}
                            cacheHitPct={0}
                            showXRay={showXRay}
                            locale={locale}
                            dict={dict}
                          />
                        </div>
                      )}
                    </motion.div>
                  )}
                  <div ref={messagesEndRef} />
                </div>

                {/* Multimodal Composer with Live Model & Reasoning Switcher */}
                <form onSubmit={handleSendChat} className="nova-rail border-t p-3 md:px-8 md:py-4">
                  <div className="nova-surface mx-auto max-w-3xl rounded-2xl p-2.5">
                    {/* Attachment Preview Chips */}
                    {attachments.length > 0 && (
                      <div className="mb-2 flex flex-wrap gap-2 px-1">
                        {attachments.map((att, idx) => (
                          <div
                            key={idx}
                            className="nova-elevated inline-flex items-center gap-1.5 rounded-lg px-2 py-1 text-xs"
                          >
                            {att.data_url ? (
                              <ImageIcon className="h-3.5 w-3.5" style={{ color: 'var(--accent)' }} />
                            ) : (
                              <Paperclip className="h-3.5 w-3.5" style={{ color: 'var(--accent)' }} />
                            )}
                            <span className="max-w-36 truncate">{att.name}</span>
                            <button
                              type="button"
                              onClick={() =>
                                setAttachments((prev) => prev.filter((_, i) => i !== idx))
                              }
                              className="opacity-70 hover:opacity-100"
                            >
                              <X className="h-3 w-3" />
                            </button>
                          </div>
                        ))}
                      </div>
                    )}

                    <textarea
                      rows={2}
                      value={composer}
                      onChange={(e) => setComposer(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter' && !e.shiftKey) {
                          e.preventDefault();
                          void handleSendChat(e);
                        }
                      }}
                      placeholder={dict.composerPlaceholder}
                      className="min-h-[44px] max-h-40 w-full resize-none bg-transparent px-2 py-1 text-sm leading-snug outline-none"
                      style={{ color: 'var(--text-primary)' }}
                    />

                    {/* Composer Control Strip: Model Switcher + Reasoning Depth + Attach + Send/Stop */}
                    <div className="mt-2 flex flex-wrap items-center justify-between gap-2 border-t hairline pt-2">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <input
                          ref={fileInputRef}
                          type="file"
                          multiple
                          accept="image/*,.txt,.md,.json,.toml,.yaml,.yml,.rs,.ts,.tsx,.py,.sql,.csv"
                          onChange={handleFileChange}
                          className="hidden"
                        />
                        <button
                          type="button"
                          aria-label={dict.attachFile}
                          title={dict.attachFile}
                          onClick={() => fileInputRef.current?.click()}
                          className="rounded-lg border hairline p-1.5 transition hover:bg-white/10"
                          style={{ color: 'var(--text-secondary)' }}
                        >
                          <Paperclip className="h-3.5 w-3.5" />
                        </button>

                        <select
                          aria-label={dict.modelLabel}
                          value={activeModelId}
                          onChange={(e) => setActiveModelId(e.target.value)}
                          className="max-w-[180px] truncate rounded-lg border hairline px-2 py-1 font-mono text-[11px] outline-none"
                          style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-primary)' }}
                        >
                          {models.map((m) => (
                            <option key={m.id} value={m.id}>
                              {m.label}
                            </option>
                          ))}
                        </select>

                        <select
                          aria-label={dict.thinkingLabel}
                          title={
                            activeModel && !activeModel.allow_disable_thinking
                              ? dict.thinkingLockedHint
                              : dict.thinkingLabel
                          }
                          value={reasoningEffort}
                          onChange={(e) => setReasoningEffort(e.target.value)}
                          className="rounded-lg border hairline px-2 py-1 text-[11px] outline-none"
                          style={{ backgroundColor: 'var(--bg-input)', color: 'var(--text-secondary)' }}
                        >
                          <option value="default">{dict.thinkingLabel}: {dict.thinkingAuto}</option>
                          <option value="low">{dict.thinkingLow}</option>
                          <option value="medium">{dict.thinkingMedium}</option>
                          <option value="high">{dict.thinkingHigh}</option>
                          {activeModel?.allow_disable_thinking && (
                            <option value="off">{dict.thinkingOff}</option>
                          )}
                        </select>
                      </div>

                      {sending ? (
                        <button
                          type="button"
                          onClick={() => void handleStopChat()}
                          className="inline-flex h-8 items-center gap-1.5 rounded-xl bg-rose-500 px-3.5 text-xs font-semibold text-white transition hover:bg-rose-400"
                        >
                          <Square className="h-3 w-3 fill-current" /> {dict.stop}
                        </button>
                      ) : (
                        <button
                          type="submit"
                          disabled={!composer.trim() && attachments.length === 0}
                          className="inline-flex h-8 items-center gap-1.5 rounded-xl px-3.5 text-xs font-semibold transition hover:opacity-90 disabled:opacity-40"
                          style={{ backgroundColor: 'var(--accent)', color: 'var(--accent-fg)' }}
                        >
                          <Send className="h-3.5 w-3.5" /> {dict.send}
                        </button>
                      )}
                    </div>
                  </div>
                </form>
              </section>

              {/* Desktop Side-by-Side Live Memory Pulse & Artifact Canvas */}
              <div className="hidden min-h-0 lg:block">
                <ArtifactCanvas
                  artifact={activeArtifact}
                  approvals={approvals}
                  proposals={proposals}
                  graph={graph}
                  activeHits={lastTurnHits}
                  activeQuery={lastActiveQuery || undefined}
                  highlightNodeIds={highlightNodeIds}
                  recallLatencyMs={lastRecallLatencyMs}
                  showXRay={showXRay}
                  theme={theme}
                  locale={locale}
                  dict={dict}
                  onOpenFullBrain={() => setTab('brain')}
                  onDecideApproval={async (id, ok) => {
                    await api.decideApproval(id, ok);
                    setApprovals((prev) => prev.filter((a) => a.approval_id !== id));
                  }}
                  onResolveProposal={async (id, ok) => {
                    await api.resolveProposal(id, ok);
                    await loadAll();
                  }}
                />
              </div>

              {/* Mobile Canvas Drawer */}
              <AnimatePresence>
                {mobileCanvasOpen && (
                  <motion.div
                    initial={{ opacity: 0 }}
                    animate={{ opacity: 1 }}
                    exit={{ opacity: 0 }}
                    className="fixed inset-0 z-50 flex justify-end bg-black/65 backdrop-blur-xs lg:hidden"
                    onClick={() => setMobileCanvasOpen(false)}
                  >
                    <motion.div
                      initial={{ x: '100%' }}
                      animate={{ x: 0 }}
                      exit={{ x: '100%' }}
                      transition={{ type: 'spring', stiffness: 360, damping: 34 }}
                      onClick={(e) => e.stopPropagation()}
                      className="nova-rail flex h-full w-full max-w-sm flex-col shadow-2xl"
                    >
                      <div className="flex items-center justify-between border-b hairline px-4 py-2.5">
                        <span className="text-xs font-semibold">{dict.canvasTitle}</span>
                        <button
                          type="button"
                          aria-label={dict.close}
                          onClick={() => setMobileCanvasOpen(false)}
                          className="rounded-lg p-1 hover:bg-white/10"
                        >
                          <X className="h-4 w-4" />
                        </button>
                      </div>
                      <div className="min-h-0 flex-1 overflow-y-auto">
                        <ArtifactCanvas
                          artifact={activeArtifact}
                          approvals={approvals}
                          proposals={proposals}
                          graph={graph}
                          activeHits={lastTurnHits}
                          activeQuery={lastActiveQuery || undefined}
                          highlightNodeIds={highlightNodeIds}
                          recallLatencyMs={lastRecallLatencyMs}
                          showXRay={showXRay}
                          theme={theme}
                          locale={locale}
                          dict={dict}
                          onOpenFullBrain={() => {
                            setMobileCanvasOpen(false);
                            setTab('brain');
                          }}
                          onDecideApproval={async (id, ok) => {
                            await api.decideApproval(id, ok);
                            setApprovals((prev) => prev.filter((a) => a.approval_id !== id));
                          }}
                          onResolveProposal={async (id, ok) => {
                            await api.resolveProposal(id, ok);
                            await loadAll();
                          }}
                        />
                      </div>
                    </motion.div>
                  </motion.div>
                )}
              </AnimatePresence>
            </motion.div>
          )}

          {tab === 'brain' && (
            <motion.div
              key="brain"
              initial={{ opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -4 }}
              transition={{ duration: 0.18 }}
              className="scrollbar-thin h-full w-full min-w-0 overflow-x-hidden overflow-y-auto p-3.5 md:p-6"
            >
              <BrainWorkspace
                graph={graph}
                atoms={atoms}
                memStats={memStats}
                supersessions={supersessions}
                hotFiles={hotFiles}
                lastTurnHits={lastTurnHits}
                highlightNodeIds={highlightNodeIds}
                theme={theme}
                locale={locale}
                showXRay={showXRay}
                dict={dict}
                onPulse={() => setPulseCount((c) => c + 1)}
                onRefreshAll={loadAll}
                onOpenImport={() => setImportOpen(true)}
              />
            </motion.div>
          )}

          {tab === 'reader' && (
            <motion.div
              key="reader"
              initial={{ opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -4 }}
              transition={{ duration: 0.18 }}
              className="grid h-full w-full grid-cols-1 md:grid-cols-[300px_1fr]"
            >
              <aside className="nova-rail scrollbar-thin border-b p-3 md:overflow-y-auto md:border-r md:border-b-0">
                <div className="mb-2 px-2 text-xs font-semibold">
                  {dict.readerTitle} ({localizedArticles.length})
                </div>
                <div className="space-y-1.5">
                  {localizedArticles.map((art) => (
                    <button
                      key={art.id}
                      type="button"
                      onClick={() => setActiveArticle(art)}
                      className="w-full rounded-xl border p-3 text-left transition"
                      style={{
                        borderColor:
                          localizedActiveArticle?.id === art.id ? 'var(--accent)' : 'var(--border-hairline)',
                        backgroundColor:
                          localizedActiveArticle?.id === art.id ? 'var(--accent-soft)' : 'var(--bg-elevated)',
                      }}
                    >
                      <div
                        className="font-mono text-[10px] uppercase"
                        style={{ color: 'var(--accent)' }}
                      >
                        {localizeArticleCategory(art.category, locale)}
                      </div>
                      <div className="mt-0.5 text-xs font-semibold">{art.title}</div>
                      <div
                        className="mt-1 line-clamp-2 text-[11px]"
                        style={{ color: 'var(--text-secondary)' }}
                      >
                        {art.summary}
                      </div>
                    </button>
                  ))}
                </div>
              </aside>

              <article
                className="scrollbar-thin relative overflow-y-auto p-6 md:p-12"
                onScroll={(e) => {
                  const el = e.currentTarget;
                  const max = Math.max(1, el.scrollHeight - el.clientHeight);
                  setReaderProgress(Math.min(100, Math.round((el.scrollTop / max) * 100)));
                }}
              >
                <div className="sticky top-0 z-10 -mx-6 -mt-6 mb-6 h-0.5 bg-transparent md:-mx-12 md:-mt-12 md:mb-10">
                  <div
                    className="h-full transition-all duration-150"
                    style={{
                      width: `${readerProgress}%`,
                      backgroundColor: 'var(--accent)',
                    }}
                  />
                </div>
                {localizedActiveArticle ? (
                  <div className="mx-auto max-w-2xl">
                    <div
                      className="font-mono text-xs tracking-wider uppercase"
                      style={{ color: 'var(--accent)' }}
                    >
                      {localizeArticleCategory(localizedActiveArticle.category, locale)} · {localizedActiveArticle.created_at.slice(0, 10)}
                    </div>
                    <h1 className="font-editorial mt-3 text-3xl font-semibold leading-tight tracking-tight sm:text-4xl">
                      {localizedActiveArticle.title}
                    </h1>
                    <div className="mt-7">
                      <MarkdownArticle
                        markdown={localizedActiveArticle.markdown_body}
                        theme={theme}
                        dict={dict}
                        editorial
                        onOpenMermaid={handleOpenMermaidInCanvas}
                      />
                    </div>
                  </div>
                ) : (
                  <div className="text-sm" style={{ color: 'var(--text-muted)' }}>
                    {dict.readerEmpty}
                  </div>
                )}
              </article>
            </motion.div>
          )}

          {tab === 'system' && (
            <motion.div
              key="system"
              initial={{ opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -4 }}
              transition={{ duration: 0.18 }}
              className="scrollbar-thin h-full w-full min-w-0 overflow-x-hidden overflow-y-auto p-3.5 md:p-6"
            >
              <SettingsPanel
                health={health}
                models={models}
                templates={templates}
                activeModelId={activeModelId}
                onSelectModel={(id) => {
                  setActiveModelId(id);
                  setTab('workspace');
                }}
                jobs={jobs}
                skills={skills}
                mcpConfigs={mcpConfigs}
                delivery={delivery}
                traces={traces}
                onRefreshAll={loadAll}
                locale={locale}
                dict={dict}
              />
            </motion.div>
          )}
        </AnimatePresence>
      </main>

      <CommandPalette
        open={cmdOpen}
        onClose={() => setCmdOpen(false)}
        models={models}
        theme={theme}
        locale={locale}
        showXRay={showXRay}
        dict={dict}
        onJumpTab={setTab}
        onSelectModel={(id) => {
          setActiveModelId(id);
          setTab('workspace');
        }}
        onToggleTheme={() => setTheme((t) => (t === 'dark' ? 'light' : 'dark'))}
        onToggleLocale={() => setLocale((l) => (l === 'zh' ? 'en' : 'zh'))}
        onToggleXRay={() => setShowXRay((v) => !v)}
        onNewThread={() => void handleNewThread()}
      />

      <ImportMemoryModal
        open={importOpen}
        locale={locale}
        dict={dict}
        onClose={() => setImportOpen(false)}
        onImported={async (rep) => {
          const ids = rep.highlights.flatMap((h) => [
            h.id,
            ...(h.superseded_id ? [h.superseded_id] : []),
          ]);
          setHighlightNodeIds(ids);
          setPulseCount((c) => c + 1);
          await loadAll();
        }}
      />

      <OnboardingModal
        open={onboardingOpen}
        templates={templates}
        dict={dict}
        onClose={() => setOnboardingOpen(false)}
        onComplete={async (pid) => {
          setActiveModelId(pid);
          setOnboardingOpen(false);
          setStreamError('');
          await loadAll();
        }}
      />
    </div>
  );
};
