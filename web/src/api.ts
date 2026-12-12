import type {
  ArchivedArticle,
  ChatMessage,
  DeliveryStatusSnapshot,
  GraphSnapshot,
  HealthResponse,
  L3Proposal,
  MemoryStats,
  PendingApproval,
  RecallOutcome,
  ScheduledJob,
  SupersessionEntry,
  ThreadSummary,
  TraceSummary,
} from './types';

function apiBase(): string {
  const path = window.location.pathname;
  if (path.endsWith('/')) {
    return `${path}api`;
  }
  const idx = path.lastIndexOf('/');
  const prefix = idx > 0 ? path.slice(0, idx) : '';
  return `${prefix}/api`;
}

async function reqJson<T>(endpoint: string, init?: RequestInit): Promise<T> {
  const resp = await fetch(`${apiBase()}${endpoint}`, {
    credentials: 'include',
    headers: {
      'Content-Type': 'application/json',
      ...(init?.headers ?? {}),
    },
    ...init,
  });
  const data = await resp.json().catch(() => ({}));
  if (!resp.ok) {
    throw new Error((data as { error?: string }).error || `HTTP ${resp.status}`);
  }
  return data as T;
}

export const api = {
  sseUrl: (lastEventId: number) =>
    `${apiBase()}/events${lastEventId > 0 ? `?last_event_id=${lastEventId}` : ''}`,
  health: () => reqJson<HealthResponse>('/health'),
  authStatus: () => reqJson<{ auth_required: boolean; authenticated: boolean }>('/auth/status'),
  login: (password: string) =>
    reqJson<{ ok: boolean }>('/auth/login', {
      method: 'POST',
      body: JSON.stringify({ password }),
    }),
  tmaAuth: (initData: string) =>
    reqJson<{ ok: boolean }>('/auth/tma', {
      method: 'POST',
      body: JSON.stringify({ init_data: initData }),
    }),
  listThreads: () => reqJson<{ threads: ThreadSummary[] }>('/threads'),
  createThread: (title: string) =>
    reqJson<{ id: string; title: string }>('/threads', {
      method: 'POST',
      body: JSON.stringify({ title }),
    }),
  threadMessages: (id: string) =>
    reqJson<{ thread_id: string; messages: ChatMessage[] }>(`/threads/${encodeURIComponent(id)}/messages`),
  submitChat: (threadId: string, message: string, reasoningEffort?: string) =>
    reqJson<{ status: string }>(`/threads/${encodeURIComponent(threadId)}/chat`, {
      method: 'POST',
      body: JSON.stringify({ message, reasoning_effort: reasoningEffort || null }),
    }),
  memoryStats: () => reqJson<MemoryStats>('/memory/stats'),
  memoryGraph: () => reqJson<GraphSnapshot>('/memory/graph'),
  memoryRecall: (query: string) =>
    reqJson<RecallOutcome>('/memory/recall', {
      method: 'POST',
      body: JSON.stringify({ query }),
    }),
  memoryReflect: () =>
    reqJson<{ decayed_atoms: number; immune_constraints: number; scenes_updated: number; proposals_created: number }>('/memory/reflect', {
      method: 'POST',
      body: '{}',
    }),
  supersessions: () => reqJson<{ entries: SupersessionEntry[] }>('/memory/supersessions'),
  proposals: () => reqJson<{ proposals: L3Proposal[] }>('/memory/proposals'),
  resolveProposal: (id: string, approved: boolean) =>
    reqJson<{ resolved: L3Proposal | null }>(`/memory/proposals/${encodeURIComponent(id)}/resolve`, {
      method: 'POST',
      body: JSON.stringify({ approved }),
    }),
  traces: () => reqJson<{ traces: TraceSummary[] }>('/traces'),
  articles: () => reqJson<{ articles: ArchivedArticle[] }>('/articles'),
  approvals: () => reqJson<{ approvals: PendingApproval[] }>('/approvals'),
  decideApproval: (id: string, approved: boolean) =>
    reqJson<{ ok: boolean }>(`/approvals/${encodeURIComponent(id)}/decide`, {
      method: 'POST',
      body: JSON.stringify({ approved }),
    }),
  deliveryStatus: () => reqJson<DeliveryStatusSnapshot>('/delivery/status'),
  schedulerJobs: () => reqJson<{ jobs: ScheduledJob[] }>('/scheduler/jobs'),
};
