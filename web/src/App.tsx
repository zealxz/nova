import React, { useCallback, useEffect, useRef, useState } from 'react';
import { motion } from 'framer-motion';
import {
  Activity,
  BookOpen,
  Brain,
  Clock,
  GitBranch,
  History,
  Lock,
  MessageSquare,
  PanelRightOpen,
  Plus,
  RefreshCw,
  Search,
  Send,
  Shield,
  Sparkles,
  X,
} from 'lucide-react';
import { api } from './api';
import { ArtifactCanvas } from './components/ArtifactCanvas';
import { MarkdownArticle } from './components/MarkdownArticle';
import { MemoryGraph } from './components/MemoryGraph';
import { TurnXRayPanel } from './components/TurnXRayPanel';
import type {
  AgUiEvent,
  ArchivedArticle,
  Artifact,
  ChatMessage,
  DeliveryStatusSnapshot,
  GraphNodeView,
  GraphSnapshot,
  HealthResponse,
  L3Proposal,
  MemoryStats,
  PendingApproval,
  RecallOutcome,
  RecallSignalBreakdown,
  ScheduledJob,
  SupersessionEntry,
  ThreadSummary,
  TraceSummary,
} from './types';

type TabKey = 'workspace' | 'brain' | 'reader' | 'system';

const RECALL_PRESETS = [
  '今晚下班想去操场跑个5公里，有什么要注意的？',
  '我现在执行的季度运动计划是什么？',
  'Nova 单二进制架构原则是什么？',
  '好的收到',
];

export const App: React.FC = () => {
  const [tab, setTab] = useState<TabKey>('workspace');
  const [authNeeded, setAuthNeeded] = useState(false);
  const [authed, setAuthed] = useState(true);
  const [password, setPassword] = useState('');
  const [authError, setAuthError] = useState('');

  const [health, setHealth] = useState<HealthResponse | null>(null);
  const [threads, setThreads] = useState<ThreadSummary[]>([]);
  const [activeThreadId, setActiveThreadId] = useState('main');
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [composer, setComposer] = useState('');
  const [reasoningEffort, setReasoningEffort] = useState('default');
  const [sending, setSending] = useState(false);
  const [streamText, setStreamText] = useState('');
  const [streamReasoning, setStreamReasoning] = useState('');
  const [streamError, setStreamError] = useState('');
  const [lastTurnHits, setLastTurnHits] = useState<RecallSignalBreakdown[]>([]);
  const [lastTurnElapsed, setLastTurnElapsed] = useState(0);
  const [lastCachePct, setLastCachePct] = useState(0);
  const [activeArtifact, setActiveArtifact] = useState<Artifact | null>(null);

  const [graph, setGraph] = useState<GraphSnapshot>({ nodes: [], edges: [] });
  const [memStats, setMemStats] = useState<MemoryStats | null>(null);
  const [recallInput, setRecallInput] = useState(RECALL_PRESETS[0]);
  const [recallOutcome, setRecallOutcome] = useState<RecallOutcome | null>(null);
  const [recallLoading, setRecallLoading] = useState(false);
  const [selectedNode, setSelectedNode] = useState<GraphNodeView | null>(null);
  const [supersessions, setSupersessions] = useState<SupersessionEntry[]>([]);
  const [proposals, setProposals] = useState<L3Proposal[]>([]);
  const [reflectNotice, setReflectNotice] = useState('');

  const [articles, setArticles] = useState<ArchivedArticle[]>([]);
  const [activeArticle, setActiveArticle] = useState<ArchivedArticle | null>(null);
  const [approvals, setApprovals] = useState<PendingApproval[]>([]);
  const [traces, setTraces] = useState<TraceSummary[]>([]);
  const [delivery, setDelivery] = useState<DeliveryStatusSnapshot | null>(null);
  const [jobs, setJobs] = useState<ScheduledJob[]>([]);
  const [sseConnected, setSseConnected] = useState(false);
  const [mobileCanvasOpen, setMobileCanvasOpen] = useState(false);

  const lastEventIdRef = useRef<number>(0);

  const loadAll = useCallback(async () => {
    try {
      const [h, th, g, ms, sup, prop, art, apr, tr, dlv, jb] = await Promise.all([
        api.health(),
        api.listThreads(),
        api.memoryGraph(),
        api.memoryStats(),
        api.supersessions(),
        api.proposals(),
        api.articles(),
        api.approvals(),
        api.traces(),
        api.deliveryStatus(),
        api.schedulerJobs(),
      ]);
      setHealth(h);
      setThreads(th.threads);
      setGraph(g);
      setMemStats(ms);
      setSupersessions(sup.entries);
      setProposals(prop.proposals);
      setArticles(art.articles);
      if (art.articles.length > 0 && !activeArticle) {
        setActiveArticle(art.articles[0]);
      }
      setApprovals(apr.approvals);
      setTraces(tr.traces);
      setDelivery(dlv);
      setJobs(jb.jobs);
    } catch {
      // auth gate will catch unauthorized calls
    }
  }, [activeArticle]);

  const loadMessages = useCallback(async (tid: string) => {
    try {
      const res = await api.threadMessages(tid);
      setMessages(res.messages);
    } catch {
      // handled cleanly
    }
  }, []);

  // Bootstrap authentication (including automatic Telegram Mini App WebApp initData auth)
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

  // Handle deep-link hash `#article/{id}` from WeChat/Telegram DeliveryRouter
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

  // Resumable AG-UI SSE connection (`Last-Event-ID` cursor replay on reconnect)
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
              break;
            case 'RECALL_COMPLETED':
              setLastTurnHits(ev.hits);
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
            case 'RUN_ERROR':
              setSending(false);
              setStreamError(ev.message);
              void loadAll();
              break;
          }
        } catch {
          // ignore malformed SSE heartbeat
        }
      };
      es.onerror = () => {
        setSseConnected(false);
        es?.close();
        if (!disposed) {
          retryTimer = window.setTimeout(connect, 2500);
        }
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
      setAuthError(err instanceof Error ? err.message : '登录失败');
    }
  };

  const handleSendChat = async (e: React.FormEvent) => {
    e.preventDefault();
    const clean = composer.trim();
    if (!clean || sending) return;
    setComposer('');
    setStreamError('');
    setSending(true);
    try {
      await api.submitChat(activeThreadId, clean, reasoningEffort);
      await loadMessages(activeThreadId);
    } catch (err) {
      setSending(false);
      setStreamError(err instanceof Error ? err.message : '发送失败');
    }
  };

  const handleNewThread = async () => {
    const label = `分支线程 ${threads.length + 1}`;
    const created = await api.createThread(label);
    setActiveThreadId(created.id);
    await loadAll();
    await loadMessages(created.id);
  };

  const handleRunRecall = async (queryText?: string) => {
    const q = (queryText ?? recallInput).trim();
    if (!q) return;
    setRecallInput(q);
    setRecallLoading(true);
    try {
      const res = await api.memoryRecall(q);
      setRecallOutcome(res);
    } finally {
      setRecallLoading(false);
    }
  };

  const handleReflect = async () => {
    setReflectNotice('正在执行睡眠期巩固与遗忘衰减…');
    try {
      const rep = await api.memoryReflect();
      setReflectNotice(
        `完成：衰减 ${rep.decayed_atoms} 条，免疫硬约束 ${rep.immune_constraints} 条，更新场景 ${rep.scenes_updated} 个，新增 L3 提案 ${rep.proposals_created} 条。`
      );
      await loadAll();
    } catch (err) {
      setReflectNotice(err instanceof Error ? err.message : '执行失败');
    }
  };

  const handleDecideApproval = async (id: string, approved: boolean) => {
    await api.decideApproval(id, approved);
    setApprovals((prev) => prev.filter((a) => a.approval_id !== id));
  };

  const handleResolveProposal = async (id: string, approved: boolean) => {
    await api.resolveProposal(id, approved);
    await loadAll();
  };

  if (authNeeded && !authed) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-[#090b10] p-4">
        <form
          onSubmit={handleLoginSubmit}
          className="w-full max-w-sm rounded-2xl border hairline bg-[#10131a] p-6 shadow-2xl"
        >
          <div className="flex items-center gap-2 text-base font-semibold text-zinc-100">
            <Lock className="h-4 w-4 text-teal-400" />
            Nova Studio 私密控制台
          </div>
          <p className="mt-1 text-xs text-zinc-400">输入私有访问口令以解锁记忆图谱与对话工作台。</p>
          <input
            type="password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            placeholder="访问口令"
            className="mt-4 w-full rounded-lg border hairline bg-[#090b10] px-3 py-2 text-sm text-zinc-100 outline-none focus:border-teal-400"
            autoFocus
          />
          {authError && <div className="mt-2 text-xs text-rose-400">{authError}</div>}
          <button
            type="submit"
            className="mt-4 w-full rounded-lg bg-teal-400 py-2 text-sm font-semibold text-zinc-950 hover:bg-teal-300"
          >
            解锁进入
          </button>
        </form>
      </div>
    );
  }

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-[#090b10] text-zinc-100 md:flex-row">
      {/* Left Navigation Rail */}
      <nav
        aria-label="主导航"
        className="flex shrink-0 items-center justify-between border-b hairline bg-[#0d1017] px-3 py-2 md:w-60 md:flex-col md:items-stretch md:justify-between md:border-r md:border-b-0 md:p-4"
      >
        <div className="flex items-center gap-3 md:flex-col md:items-stretch md:gap-5">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2.5">
              <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-teal-400/30 bg-teal-400/10 text-teal-300">
                <Sparkles className="h-4 w-4" />
              </div>
              <div>
                <div className="text-sm font-semibold tracking-tight text-zinc-100">Nova Studio</div>
                <div className="hidden font-mono text-[10px] text-zinc-500 md:block">
                  v{health?.version ?? '0.1.0'} · Rust Single Binary
                </div>
              </div>
            </div>
            <span
              title={sseConnected ? 'AG-UI SSE 已连接' : '重连中'}
              className={`hidden h-2 w-2 rounded-full md:inline-block ${
                sseConnected ? 'bg-teal-400' : 'bg-amber-400'
              }`}
            />
          </div>

          <div className="flex items-center gap-1 md:flex-col md:items-stretch">
            {(
              [
                ['workspace', '工作台', MessageSquare],
                ['brain', '记忆大脑', Brain],
                ['reader', '阅读中心', BookOpen],
                ['system', '系统与审计', Activity],
              ] as const
            ).map(([key, label, Icon]) => {
              const active = tab === key;
              return (
                <button
                  key={key}
                  type="button"
                  aria-label={label}
                  title={label}
                  onClick={() => setTab(key)}
                  className={`flex items-center gap-2.5 rounded-lg px-3 py-2 text-xs font-medium transition-colors ${
                    active
                      ? 'bg-white/10 text-zinc-100'
                      : 'text-zinc-400 hover:bg-white/5 hover:text-zinc-200'
                  }`}
                >
                  <Icon className={`h-4 w-4 ${active ? 'text-teal-400' : ''}`} />
                  <span className="hidden sm:inline">{label}</span>
                  {key === 'brain' && memStats && (
                    <span className="ml-auto hidden rounded bg-white/5 px-1.5 py-0.5 font-mono text-[10px] text-zinc-400 md:inline">
                      {memStats.atoms_active}
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        </div>

        {/* Bottom runtime health pill (desktop) */}
        <div className="hidden space-y-2 rounded-xl border hairline bg-[#10131a] p-3 text-[11px] text-zinc-400 md:block">
          <div className="flex items-center justify-between">
            <span>主力模型</span>
            <span className="font-mono text-zinc-200">{health?.primary_model ?? 'glm-5.4'}</span>
          </div>
          <div className="flex items-center justify-between">
            <span>沙箱驱动</span>
            <span className="font-mono text-teal-300">
              {health?.sandbox.active_driver ?? 'auto'}
            </span>
          </div>
          <div className="flex items-center justify-between">
            <span>懒加载 MCP</span>
            <span className="font-mono text-zinc-200">
              {health?.mcp.active_processes ?? 0}/{health?.mcp.configured_servers ?? 0} 活跃
            </span>
          </div>
        </div>
      </nav>

      {/* Main Content Area */}
      <main className="flex min-h-0 flex-1 overflow-hidden">
        {tab === 'workspace' && (
          <div className="grid h-full w-full grid-cols-1 lg:grid-cols-[1fr_360px]">
            {/* Chat & Canonical Main Timeline */}
            <section className="flex min-h-0 flex-col">
              <header className="flex flex-wrap items-center justify-between gap-2 border-b hairline bg-[#0d1017]/80 px-4 py-2.5">
                <div className="flex items-center gap-2 overflow-x-auto">
                  {threads.map((th) => (
                    <button
                      key={th.id}
                      type="button"
                      onClick={() => {
                        setActiveThreadId(th.id);
                        void loadMessages(th.id);
                      }}
                      className={`inline-flex shrink-0 items-center gap-1.5 rounded-lg border px-2.5 py-1 text-xs transition ${
                        activeThreadId === th.id
                          ? 'border-teal-400/40 bg-teal-400/10 text-teal-200'
                          : 'hairline bg-transparent text-zinc-400 hover:bg-white/5'
                      }`}
                    >
                      <GitBranch className="h-3 w-3" />
                      {th.is_canonical ? '主时间线（微信/TG/Web共享）' : th.title}
                    </button>
                  ))}
                  <button
                    type="button"
                    onClick={handleNewThread}
                    className="inline-flex shrink-0 items-center gap-1 rounded-lg border border-dashed hairline px-2 py-1 text-xs text-zinc-400 hover:text-zinc-200"
                  >
                    <Plus className="h-3 w-3" /> 新分支
                  </button>
                </div>

                <div className="flex items-center gap-2">
                  <select
                    aria-label="思考深度"
                    value={reasoningEffort}
                    onChange={(e) => setReasoningEffort(e.target.value)}
                    className="rounded-lg border hairline bg-[#10131a] px-2.5 py-1 text-xs text-zinc-300 outline-none"
                  >
                    <option value="default">思考深度：默认</option>
                    <option value="low">低（快速）</option>
                    <option value="medium">中（均衡）</option>
                    <option value="high">高（深度）</option>
                  </select>
                  <button
                    type="button"
                    aria-label="打开治理与产物画布"
                    onClick={() => setMobileCanvasOpen(true)}
                    className="inline-flex items-center gap-1.5 rounded-lg border hairline bg-[#10131a] px-2.5 py-1 text-xs text-zinc-200 hover:bg-white/5 lg:hidden"
                  >
                    <PanelRightOpen className="h-3.5 w-3.5 text-teal-400" />
                    <span>提案</span>
                    {proposals.length + approvals.length > 0 && (
                      <span className="rounded-full bg-amber-400/20 px-1.5 font-mono text-[10px] text-amber-300">
                        {proposals.length + approvals.length}
                      </span>
                    )}
                  </button>
                </div>
              </header>

              <div className="scrollbar-thin flex-1 space-y-4 overflow-y-auto px-4 py-5 md:px-8">
                {messages.length === 0 && !sending && (
                  <div className="mx-auto max-w-xl rounded-2xl border hairline bg-[#10131a] p-6">
                    <div className="text-sm font-semibold text-zinc-100">
                      你好，我是 Nova。
                    </div>
                    <p className="mt-1.5 text-xs leading-relaxed text-zinc-400">
                      当前主时间线与微信 iLink、Telegram 共享会话状态。每轮对话前，我会先通过四路混合检索（FTS5 trigram + sqlite-vec + 概念图谱 + 时间窗）按 Token 预算自动召回相关 L2 场景与硬约束，同时保持 Hot 静态前缀不变以维持 Prompt Cache 高命中。
                    </p>
                    <div className="mt-4 flex flex-wrap gap-2">
                      {RECALL_PRESETS.slice(0, 2).map((p) => (
                        <button
                          key={p}
                          type="button"
                          onClick={() => setComposer(p)}
                          className="rounded-lg border hairline bg-[#090b10] px-3 py-1.5 text-left text-xs text-zinc-300 hover:border-teal-400/40"
                        >
                          {p}
                        </button>
                      ))}
                    </div>
                  </div>
                )}

                {messages.map((m, idx) => (
                  <div
                    key={m.id}
                    className={`mx-auto max-w-3xl ${
                      m.role === 'user' ? 'flex justify-end' : ''
                    }`}
                  >
                    {m.role === 'user' ? (
                      <div className="max-w-[85%] rounded-2xl border border-teal-400/20 bg-teal-400/10 px-4 py-2.5 text-sm leading-relaxed text-zinc-100">
                        {m.content}
                      </div>
                    ) : (
                      <div className="w-full rounded-2xl border hairline bg-[#10131a] px-4 py-3.5 text-sm leading-relaxed text-zinc-200">
                        {idx === messages.length - 1 && (lastTurnHits.length > 0 || lastTurnElapsed > 0) && (
                          <TurnXRayPanel
                            elapsedMs={lastTurnElapsed}
                            hits={lastTurnHits}
                            cacheHitPct={lastCachePct}
                            reasoning={m.reasoning_content}
                          />
                        )}
                        <div className="whitespace-pre-wrap">{m.content}</div>
                      </div>
                    )}
                  </div>
                ))}

                {sending && (
                  <motion.div
                    initial={{ opacity: 0, y: 6 }}
                    animate={{ opacity: 1, y: 0 }}
                    className="mx-auto max-w-3xl rounded-2xl border border-teal-400/30 bg-[#10131a] px-4 py-3.5 text-sm"
                  >
                    <div className="mb-2 flex items-center gap-2 text-xs text-teal-300">
                      <RefreshCw className="h-3.5 w-3.5 animate-spin" />
                      Nova 正在思考并流式输出（AG-UI 可续传 SSE）…
                    </div>
                    {streamReasoning && (
                      <div className="mb-2 rounded-lg bg-black/30 p-2 text-xs text-zinc-400">
                        {streamReasoning}
                      </div>
                    )}
                    <div className="whitespace-pre-wrap text-zinc-100">
                      {streamText || '等待模型首字输出…'}
                    </div>
                  </motion.div>
                )}

                {streamError && (
                  <div className="mx-auto max-w-3xl rounded-xl border border-amber-500/35 bg-amber-500/10 px-4 py-3 text-xs text-amber-200">
                    {streamError}
                    {lastTurnHits.length > 0 && (
                      <div className="mt-2">
                        <TurnXRayPanel
                          elapsedMs={0}
                          hits={lastTurnHits}
                          cacheHitPct={0}
                        />
                      </div>
                    )}
                  </div>
                )}
              </div>

              <form
                onSubmit={handleSendChat}
                className="border-t hairline bg-[#0d1017] p-3 md:px-8 md:py-4"
              >
                <div className="mx-auto flex max-w-3xl items-end gap-2 rounded-xl border hairline bg-[#10131a] p-2 focus-within:border-teal-400/50">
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
                    placeholder="直接和 Nova 聊（Enter 发送，Shift+Enter 换行）…"
                    className="min-h-[44px] max-h-36 flex-1 resize-none bg-transparent px-2 py-1.5 text-sm leading-snug text-zinc-100 outline-none placeholder:text-zinc-500"
                  />
                  <button
                    type="submit"
                    disabled={sending || !composer.trim()}
                    className="inline-flex h-9 items-center gap-1.5 rounded-lg bg-teal-400 px-3.5 text-xs font-semibold text-zinc-950 transition hover:bg-teal-300 disabled:opacity-40"
                  >
                    <Send className="h-3.5 w-3.5" />
                    发送
                  </button>
                </div>
              </form>
            </section>

            {/* Side-by-Side Artifact & Governance Canvas */}
            <div className="hidden min-h-0 lg:block">
              <ArtifactCanvas
                artifact={activeArtifact}
                approvals={approvals}
                proposals={proposals}
                onDecideApproval={handleDecideApproval}
                onResolveProposal={handleResolveProposal}
              />
            </div>

            {mobileCanvasOpen && (
              <div className="fixed inset-0 z-50 flex justify-end bg-black/70 backdrop-blur-xs lg:hidden">
                <div className="relative flex h-full w-full max-w-sm flex-col bg-[#0d1017] shadow-2xl">
                  <div className="flex items-center justify-between border-b hairline px-4 py-2.5">
                    <span className="text-xs font-semibold text-zinc-200">
                      Artifact &amp; Governance Canvas
                    </span>
                    <button
                      type="button"
                      aria-label="关闭治理画布"
                      onClick={() => setMobileCanvasOpen(false)}
                      className="rounded-lg p-1 text-zinc-400 hover:bg-white/10 hover:text-zinc-100"
                    >
                      <X className="h-4 w-4" />
                    </button>
                  </div>
                  <div className="min-h-0 flex-1 overflow-y-auto">
                    <ArtifactCanvas
                      artifact={activeArtifact}
                      approvals={approvals}
                      proposals={proposals}
                      onDecideApproval={handleDecideApproval}
                      onResolveProposal={handleResolveProposal}
                    />
                  </div>
                </div>
              </div>
            )}
          </div>
        )}

        {tab === 'brain' && (
          <div className="scrollbar-thin h-full w-full min-w-0 overflow-x-hidden overflow-y-auto p-3.5 md:p-6">
            <div className="mx-auto min-w-0 max-w-6xl space-y-5">
              {/* Top Stats Strip */}
              <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
                {[
                  ['活跃 L1 原子', memStats?.atoms_active ?? 0, 'text-zinc-100'],
                  ['L2 场景卡', memStats?.scenes ?? 0, 'text-teal-300'],
                  ['双时态取代审计', memStats?.supersessions ?? 0, 'text-amber-300'],
                  ['FTS5 索引行', memStats?.fts_rows ?? 0, 'text-zinc-100'],
                ].map(([label, val, cls]) => (
                  <div key={String(label)} className="rounded-xl border hairline bg-[#10131a] p-3.5">
                    <div className="text-[11px] text-zinc-400">{label}</div>
                    <div className={`mt-1 font-mono text-2xl font-semibold ${cls}`}>{val}</div>
                  </div>
                ))}
              </div>

              {/* Interactive Live Pre-Turn Recall Tester */}
              <div className="rounded-xl border hairline bg-[#10131a] p-4">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2 text-xs font-semibold text-zinc-100">
                    <Search className="h-3.5 w-3.5 text-teal-400" />
                    对话前四路混合召回实时探针（输入任意语句，观察图谱脉冲点亮）
                  </div>
                  <button
                    type="button"
                    onClick={handleReflect}
                    className="inline-flex items-center gap-1.5 rounded-lg border hairline px-3 py-1 text-xs text-zinc-300 hover:bg-white/5"
                  >
                    <RefreshCw className="h-3 w-3" /> 执行睡眠期 Reflect 巩固
                  </button>
                </div>

                <div className="mt-3 flex gap-2">
                  <input
                    type="text"
                    value={recallInput}
                    onChange={(e) => setRecallInput(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') void handleRunRecall();
                    }}
                    placeholder="输入测试语句，如：今晚下班想去操场跑个5公里，有什么要注意的？"
                    className="flex-1 rounded-lg border hairline bg-[#090b10] px-3 py-2 text-sm text-zinc-100 outline-none focus:border-teal-400"
                  />
                  <button
                    type="button"
                    onClick={() => void handleRunRecall()}
                    disabled={recallLoading}
                    className="rounded-lg bg-teal-400 px-4 py-2 text-xs font-semibold text-zinc-950 hover:bg-teal-300 disabled:opacity-50"
                  >
                    {recallLoading ? '检索中…' : '执行召回'}
                  </button>
                </div>

                <div className="mt-2.5 flex flex-wrap gap-1.5">
                  {RECALL_PRESETS.map((preset) => (
                    <button
                      key={preset}
                      type="button"
                      onClick={() => void handleRunRecall(preset)}
                      className="rounded-md border hairline bg-[#090b10] px-2.5 py-1 text-[11px] text-zinc-400 hover:border-teal-400/40 hover:text-zinc-200"
                    >
                      {preset}
                    </button>
                  ))}
                </div>

                {reflectNotice && (
                  <div className="mt-2.5 rounded-lg border border-teal-400/25 bg-teal-400/10 px-3 py-2 text-xs text-teal-200">
                    {reflectNotice}
                  </div>
                )}

                {recallOutcome && (
                  <div className="mt-3 rounded-lg border hairline bg-[#090b10] p-3 text-xs">
                    <div className="flex flex-wrap items-center gap-3 text-zinc-400">
                      <span>
                        状态：
                        <strong className="text-teal-300">
                          {recallOutcome.skipped ? `快速跳过 (${recallOutcome.skip_reason})` : recallOutcome.skip_reason}
                        </strong>
                      </span>
                      <span className="font-mono">耗时 {recallOutcome.latency_ms} ms</span>
                      <span className="font-mono">Token 占用 {recallOutcome.token_budget_used}</span>
                    </div>
                    {recallOutcome.context_block && (
                      <pre className="mt-2 whitespace-pre-wrap font-mono text-[11px] leading-relaxed text-zinc-300">
                        {recallOutcome.context_block}
                      </pre>
                    )}
                  </div>
                )}
              </div>

              {/* Living Memory Graph */}
              <MemoryGraph
                graph={graph}
                activeHits={recallOutcome?.hits ?? lastTurnHits}
                selectedNodeId={selectedNode?.id ?? null}
                onSelectNode={(n) => setSelectedNode(n)}
              />

              {/* Selected Node Detail + Supersession Audit Trail */}
              <div className="grid min-w-0 gap-4 lg:grid-cols-2">
                <div className="min-w-0 rounded-xl border hairline bg-[#10131a] p-4">
                  <div className="text-xs font-semibold text-zinc-200">选中节点详情</div>
                  {selectedNode ? (
                    <div className="mt-3 space-y-2 text-xs">
                      <div className="flex flex-wrap items-center justify-between gap-1.5">
                        <span className="font-semibold text-zinc-100">{selectedNode.label}</span>
                        <span className="break-all font-mono text-[11px] text-teal-300">
                          {selectedNode.uri}
                        </span>
                      </div>
                      <p className="break-words leading-relaxed text-zinc-300">
                        {selectedNode.summary}
                      </p>
                      <div className="flex flex-wrap gap-x-3 gap-y-1 font-mono text-[11px] text-zinc-400">
                        <span>layer={selectedNode.layer}</span>
                        <span>kind={selectedNode.kind}</span>
                        <span>salience={selectedNode.salience.toFixed(2)}</span>
                        <span>decay_exempt={String(selectedNode.decay_exempt)}</span>
                      </div>
                    </div>
                  ) : (
                    <p className="mt-3 text-xs text-zinc-500">
                      点击上方图谱中的任意 L2 场景或 L1 原子节点，查看其 URI、显著度与约束状态。
                    </p>
                  )}
                </div>

                <div className="min-w-0 rounded-xl border hairline bg-[#10131a] p-4">
                  <div className="flex items-center gap-1.5 text-xs font-semibold text-zinc-200">
                    <History className="h-3.5 w-3.5 shrink-0 text-amber-400" />
                    双时态冲突取代审计日志（supersession_log）
                  </div>
                  <div className="mt-3 space-y-2">
                    {supersessions.length === 0 ? (
                      <div className="text-xs text-zinc-500">暂无历史取代记录。</div>
                    ) : (
                      supersessions.map((s) => (
                        <div
                          key={s.id}
                          className="rounded-lg border hairline bg-[#090b10] p-2.5 text-xs"
                        >
                          <div className="flex flex-wrap items-center justify-between gap-1 font-mono text-[11px]">
                            <span className="break-all text-amber-300">{s.slot_key}</span>
                            <span className="break-all text-zinc-500">
                              {s.record_id} → {s.new_record_id}
                            </span>
                          </div>
                          {s.reason && (
                            <div className="mt-1 break-words text-zinc-300">原因：{s.reason}</div>
                          )}
                        </div>
                      ))
                    )}
                  </div>
                </div>
              </div>
            </div>
          </div>
        )}

        {tab === 'reader' && (
          <div className="grid h-full w-full grid-cols-1 md:grid-cols-[300px_1fr]">
            <aside className="scrollbar-thin border-b hairline bg-[#0d1017] p-3 md:overflow-y-auto md:border-r md:border-b-0">
              <div className="mb-2 px-2 text-xs font-semibold text-zinc-300">
                归档长文 · 寓言与周报 ({articles.length})
              </div>
              <div className="space-y-1.5">
                {articles.map((art) => (
                  <button
                    key={art.id}
                    type="button"
                    onClick={() => setActiveArticle(art)}
                    className={`w-full rounded-lg border p-3 text-left transition ${
                      activeArticle?.id === art.id
                        ? 'border-teal-400/40 bg-teal-400/10'
                        : 'hairline bg-[#10131a] hover:bg-white/5'
                    }`}
                  >
                    <div className="font-mono text-[10px] text-teal-300 uppercase">
                      {art.category}
                    </div>
                    <div className="mt-0.5 text-xs font-medium text-zinc-100">{art.title}</div>
                    <div className="mt-1 line-clamp-2 text-[11px] text-zinc-400">{art.summary}</div>
                  </button>
                ))}
              </div>
            </aside>

            <article className="scrollbar-thin overflow-y-auto p-6 md:p-10">
              {activeArticle ? (
                <div className="mx-auto max-w-2xl">
                  <div className="font-mono text-xs text-teal-400 uppercase">
                    {activeArticle.category} · {activeArticle.created_at.slice(0, 10)}
                  </div>
                  <h1 className="mt-2 text-2xl font-semibold tracking-tight text-zinc-100">
                    {activeArticle.title}
                  </h1>
                  <div className="mt-6">
                    <MarkdownArticle markdown={activeArticle.markdown_body} />
                  </div>
                </div>
              ) : (
                <div className="text-sm text-zinc-500">暂无归档长文。</div>
              )}
            </article>
          </div>
        )}

        {tab === 'system' && (
          <div className="scrollbar-thin h-full w-full overflow-y-auto p-4 md:p-6">
            <div className="mx-auto max-w-6xl space-y-5">
              {/* Sandbox & Delivery Overview */}
              <div className="grid gap-4 md:grid-cols-2">
                <div className="rounded-xl border hairline bg-[#10131a] p-4">
                  <div className="flex items-center gap-2 text-xs font-semibold text-zinc-100">
                    <Shield className="h-4 w-4 text-teal-400" />
                    OS 安全沙箱与懒加载 MCP 进程池
                  </div>
                  <div className="mt-3 space-y-1.5 text-xs text-zinc-300">
                    <div>
                      驱动：
                      <span className="font-mono text-teal-300">
                        {health?.sandbox.active_driver}
                      </span>{' '}
                      （内核强制：{health?.sandbox.kernel_enforced ? '已激活' : '跨平台策略模式'}）
                    </div>
                    <div className="text-zinc-400">{health?.sandbox.detail}</div>
                    <div>
                      MCP 进程：{health?.mcp.active_processes ?? 0} 活跃 /{' '}
                      {health?.mcp.configured_servers ?? 0} 已配置（闲置常驻 0 MiB）
                    </div>
                  </div>
                </div>

                <div className="rounded-xl border hairline bg-[#10131a] p-4">
                  <div className="flex items-center gap-2 text-xs font-semibold text-zinc-100">
                    <Clock className="h-4 w-4 text-amber-400" />
                    多端投递状态机（DeliveryRouter）
                  </div>
                  <div className="mt-3 space-y-1.5 text-xs text-zinc-300">
                    <div>
                      微信待补发摘要队列：
                      <span className="font-mono text-amber-300">
                        {delivery?.pending_weixin_digests.length ?? 0}
                      </span>{' '}
                      条
                    </div>
                    <div>
                      PWA 归档长文总数：
                      <span className="font-mono text-teal-300">
                        {delivery?.articles_count ?? 0}
                      </span>{' '}
                      篇
                    </div>
                    <div>最近投递回执：{delivery?.recent_outbox.length ?? 0} 条</div>
                  </div>
                </div>
              </div>

              {/* Three-lane Scheduler Jobs */}
              <div className="rounded-xl border hairline bg-[#10131a] p-4">
                <div className="text-xs font-semibold text-zinc-100">
                  三泳道持久化调度任务（interactive / cron / sleep · 默认关闭盲心跳）
                </div>
                <div className="mt-3 overflow-x-auto">
                  <table className="w-full text-left text-xs">
                    <thead className="border-b hairline text-[11px] text-zinc-400">
                      <tr>
                        <th className="py-2 pr-4">任务</th>
                        <th className="py-2 pr-4">Cron</th>
                        <th className="py-2 pr-4">泳道 / 模式</th>
                        <th className="py-2 pr-4">优先级</th>
                        <th className="py-2">状态</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-white/5 text-zinc-300">
                      {jobs.map((j) => (
                        <tr key={j.id}>
                          <td className="py-2.5 pr-4 font-medium text-zinc-100">{j.name}</td>
                          <td className="py-2.5 pr-4 font-mono text-[11px] text-zinc-400">
                            {j.cron_expr}
                          </td>
                          <td className="py-2.5 pr-4 font-mono text-[11px]">
                            {j.lane} / {j.mode}
                          </td>
                          <td className="py-2.5 pr-4">{j.urgency}</td>
                          <td className="py-2.5 font-mono text-[11px] text-teal-300">
                            {j.last_status ?? 'scheduled'}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>

              {/* Local OTel Token & Cache-Hit Audit Table */}
              <div className="rounded-xl border hairline bg-[#10131a] p-4">
                <div className="text-xs font-semibold text-zinc-100">
                  本地 OTel GenAI 追踪与 Prompt Cache 命中审计
                </div>
                <div className="mt-3 overflow-x-auto">
                  {traces.length === 0 ? (
                    <div className="text-xs text-zinc-500">
                      尚未产生对话追踪记录；在工作台发送消息后将在此记录耗时与缓存命中率。
                    </div>
                  ) : (
                    <table className="w-full text-left text-xs">
                      <thead className="border-b hairline text-[11px] text-zinc-400">
                        <tr>
                          <th className="py-2 pr-4">Trace ID</th>
                          <th className="py-2 pr-4">模型</th>
                          <th className="py-2 pr-4">状态</th>
                          <th className="py-2 pr-4">Prompt / Cache</th>
                          <th className="py-2">命中率</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-white/5 font-mono text-[11px]">
                        {traces.map((t) => (
                          <tr key={t.trace_id}>
                            <td className="py-2 pr-4 text-zinc-300">{t.trace_id}</td>
                            <td className="py-2 pr-4 text-zinc-400">{t.model_name}</td>
                            <td className="py-2 pr-4 text-teal-300">{t.status}</td>
                            <td className="py-2 pr-4 text-zinc-400">
                              {t.prompt_tokens} / {t.cache_read_tokens}
                            </td>
                            <td className="py-2 text-emerald-300">{t.cache_hit_pct}%</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  )}
                </div>
              </div>
            </div>
          </div>
        )}
      </main>
    </div>
  );
};
