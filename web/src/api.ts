import type {
  ArchivedArticle,
  Attachment,
  ChatMessage,
  DeliveryStatusSnapshot,
  GraphSnapshot,
  HealthResponse,
  HotFileEntry,
  ImportEstimate,
  ImportReport,
  L3Proposal,
  LiveCheckResponse,
  McpServerConfigView,
  MemoryAtom,
  MemoryStats,
  ModelProfileStatus,
  PendingApproval,
  ProviderKind,
  ProviderTemplate,
  ProviderTestResult,
  PurgeDemoReport,
  RecallOutcome,
  ScheduledJob,
  SkillEntry,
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
  if (!resp.ok) {
    const body = await resp.json().catch(() => ({ error: resp.statusText }));
    throw new Error(body.error || `HTTP ${resp.status}`);
  }
  return (await resp.json()) as T;
}

export const api = {
  sseUrl(lastEventId: number): string {
    return `${apiBase()}/events${lastEventId > 0 ? `?last_event_id=${lastEventId}` : ''}`;
  },
  health: () => reqJson<HealthResponse>('/health'),
  authStatus: () => reqJson<{ auth_required: boolean; authenticated: boolean }>('/auth/status'),
  login: (password: string) =>
    reqJson<{ ok: boolean }>('/auth/login', {
      method: 'POST',
      body: JSON.stringify({ password }),
    }),
  tmaAuth: (init_data: string) =>
    reqJson<{ ok: boolean }>('/auth/tma', {
      method: 'POST',
      body: JSON.stringify({ init_data }),
    }),
  listThreads: () => reqJson<{ threads: ThreadSummary[] }>('/threads'),
  createThread: (title: string) =>
    reqJson<{ id: string; title: string }>('/threads', {
      method: 'POST',
      body: JSON.stringify({ title }),
    }),
  renameThread: (id: string, title: string) =>
    reqJson<{ ok: boolean; id: string; title: string }>(`/threads/${encodeURIComponent(id)}`, {
      method: 'PATCH',
      body: JSON.stringify({ title }),
    }),
  deleteThread: (id: string) =>
    reqJson<{ ok: boolean }>(`/threads/${encodeURIComponent(id)}`, {
      method: 'DELETE',
    }),
  threadMessages: (id: string) =>
    reqJson<{ thread_id: string; messages: ChatMessage[] }>(
      `/threads/${encodeURIComponent(id)}/messages`
    ),
  submitChat: (
    threadId: string,
    message: string,
    options?: {
      reasoning_effort?: string;
      model_profile_id?: string;
      attachments?: Attachment[];
    }
  ) =>
    reqJson<{ status: string; thread_id: string }>(
      `/threads/${encodeURIComponent(threadId)}/chat`,
      {
        method: 'POST',
        body: JSON.stringify({
          message,
          reasoning_effort: options?.reasoning_effort,
          model_profile_id: options?.model_profile_id,
          attachments: options?.attachments ?? [],
        }),
      }
    ),
  cancelChat: (threadId: string) =>
    reqJson<{ ok: boolean; cancelled: boolean }>(
      `/threads/${encodeURIComponent(threadId)}/cancel`,
      { method: 'POST', body: '{}' }
    ),
  regenerateChat: (
    threadId: string,
    options?: { reasoning_effort?: string; model_profile_id?: string }
  ) =>
    reqJson<{ status: string }>(`/threads/${encodeURIComponent(threadId)}/regenerate`, {
      method: 'POST',
      body: JSON.stringify(options ?? {}),
    }),
  listModels: () =>
    reqJson<{ models: ModelProfileStatus[]; templates: ProviderTemplate[] }>('/models'),
  upsertModel: (payload: {
    id: string;
    label: string;
    provider_preset: string;
    kind: ProviderKind;
    base_url: string;
    api_key_env: string;
    api_key?: string;
    model: string;
    context_length?: number;
    reasoning_effort?: string | null;
    preserve_reasoning_content?: boolean;
    allow_disable_thinking?: boolean;
    disable_thinking?: boolean;
    supports_vision?: boolean;
  }) =>
    reqJson<{ ok: boolean; models: ModelProfileStatus[] }>('/models', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  deleteModel: (id: string) =>
    reqJson<{ ok: boolean; models: ModelProfileStatus[] }>(`/models/${encodeURIComponent(id)}`, {
      method: 'DELETE',
    }),
  testModel: (payload: {
    profile_id?: string;
    kind?: ProviderKind;
    base_url?: string;
    model?: string;
    api_key?: string;
    api_key_env?: string;
  }) =>
    reqJson<ProviderTestResult>('/models/test', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  memoryStats: () => reqJson<MemoryStats>('/memory/stats'),
  memoryGraph: () => reqJson<GraphSnapshot>('/memory/graph'),
  memoryRecall: (query: string) =>
    reqJson<RecallOutcome>('/memory/recall', {
      method: 'POST',
      body: JSON.stringify({ query }),
    }),
  memoryReflect: () =>
    reqJson<{
      decayed_atoms: number;
      immune_constraints: number;
      scenes_updated: number;
      proposals_created: number;
    }>('/memory/reflect', { method: 'POST', body: '{}' }),
  memoryImport: (payload: {
    content?: string;
    filename?: string;
    format?: 'auto' | 'chatgpt_json' | 'claude_json' | 'markdown' | 'plain_text';
    use_sample?: boolean;
    locale?: string;
    use_llm?: boolean;
    recent_days?: number;
  }) =>
    reqJson<ImportReport>('/memory/import', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  memoryImportEstimate: (payload: {
    content?: string;
    filename?: string;
    format?: 'auto' | 'chatgpt_json' | 'claude_json' | 'markdown' | 'plain_text';
    use_sample?: boolean;
    recent_days?: number;
  }) =>
    reqJson<ImportEstimate>('/memory/import/estimate', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  purgeDemo: () =>
    reqJson<PurgeDemoReport>('/memory/purge-demo', {
      method: 'POST',
      body: '{}',
    }),
  memoryLiveCheck: (message: string) =>
    reqJson<LiveCheckResponse>('/memory/live-check', {
      method: 'POST',
      body: JSON.stringify({ message }),
    }),
  listAtoms: () => reqJson<{ atoms: MemoryAtom[] }>('/memory/atoms'),
  createAtom: (payload: {
    kind: string;
    subject: string;
    content: string;
    tags: string[];
    decay_exempt: boolean;
    visibility?: string;
  }) =>
    reqJson<{ action: string; id?: string }>('/memory/atoms', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  updateAtom: (
    id: string,
    payload: {
      subject: string;
      content: string;
      tags: string[];
      decay_exempt: boolean;
      visibility?: 'private' | 'shared';
    }
  ) =>
    reqJson<{ ok: boolean }>(`/memory/atoms/${encodeURIComponent(id)}`, {
      method: 'PATCH',
      body: JSON.stringify(payload),
    }),
  deleteAtom: (id: string) =>
    reqJson<{ ok: boolean }>(`/memory/atoms/${encodeURIComponent(id)}`, {
      method: 'DELETE',
    }),
  hotFiles: () => reqJson<{ files: HotFileEntry[] }>('/memory/hot'),
  saveHotFile: (file: string, content: string) =>
    reqJson<{ ok: boolean; chars: number }>(`/memory/hot/${encodeURIComponent(file)}`, {
      method: 'PUT',
      body: JSON.stringify({ content }),
    }),
  supersessions: () => reqJson<{ entries: SupersessionEntry[] }>('/memory/supersessions'),
  proposals: () => reqJson<{ proposals: L3Proposal[] }>('/memory/proposals'),
  resolveProposal: (id: string, approved: boolean) =>
    reqJson<{ ok: boolean }>(`/memory/proposals/${encodeURIComponent(id)}/resolve`, {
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
  toggleJob: (id: string, enabled: boolean) =>
    reqJson<{ ok: boolean }>(`/scheduler/jobs/${encodeURIComponent(id)}/toggle`, {
      method: 'POST',
      body: JSON.stringify({ enabled }),
    }),
  runJobNow: (id: string) =>
    reqJson<{ job_id: string; status: string; summary: unknown }>(
      `/scheduler/jobs/${encodeURIComponent(id)}/run`,
      { method: 'POST', body: '{}' }
    ),
  skills: () => reqJson<{ skills: SkillEntry[] }>('/skills'),
  listMcp: () =>
    reqJson<{
      status: HealthResponse['mcp'];
      configs: Record<string, McpServerConfigView>;
    }>('/mcp'),
  upsertMcp: (payload: {
    name: string;
    transport: string;
    command: string;
    args: string[];
    url: string;
    tier: string;
    idle_ttl_secs: number;
    description: string;
  }) =>
    reqJson<{ ok: boolean }>('/mcp', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  deleteMcp: (name: string) =>
    reqJson<{ ok: boolean }>(`/mcp/${encodeURIComponent(name)}`, {
      method: 'DELETE',
    }),
  inspectMcp: (name: string) =>
    reqJson<{
      namespace: string;
      ok: boolean;
      latency_ms?: number;
      tools_count?: number;
      tools: Array<{ name?: string; description?: string }>;
      error?: string;
    }>(`/mcp/${encodeURIComponent(name)}/inspect`, {
      method: 'POST',
      body: '{}',
    }),
};
