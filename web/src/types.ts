export interface HealthResponse {
  status: string;
  version: string;
  uptime_secs: number;
  sandbox: {
    os: string;
    active_driver: string;
    kernel_enforced: boolean;
    detail: string;
  };
  mcp: {
    configured_servers: number;
    active_processes: number;
    servers: Array<{
      namespace: string;
      transport: string;
      running: boolean;
      idle_ttl_secs: number;
      cached_tools: number;
    }>;
  };
  auth_required: boolean;
  primary_model: string;
}

export interface ThreadSummary {
  id: string;
  title: string;
  is_canonical: boolean;
  updated_at: string;
  message_count: number;
}

export interface ChatMessage {
  id: string;
  thread_id: string;
  role: 'system' | 'user' | 'assistant' | 'tool';
  content: string;
  reasoning_content?: string | null;
  channel?: string | null;
  created_at: string;
}

export interface RecallSignalBreakdown {
  target_uri: string;
  title: string;
  layer: string;
  fts_score: number;
  vec_score: number;
  graph_score: number;
  temporal_score: number;
  salience: number;
  final_score: number;
}

export interface RecallOutcome {
  skipped: boolean;
  skip_reason: string;
  latency_ms: number;
  token_budget_used: number;
  context_block: string;
  hits: RecallSignalBreakdown[];
}

export interface GraphNodeView {
  id: string;
  label: string;
  layer: string;
  kind: string;
  uri: string;
  decay_exempt: boolean;
  salience: number;
  summary: string;
}

export interface GraphEdge {
  source_key: string;
  target_type: string;
  target_id: string;
  relation: string;
  weight: number;
}

export interface GraphSnapshot {
  nodes: GraphNodeView[];
  edges: GraphEdge[];
}

export interface MemoryStats {
  atoms_active: number;
  atoms_superseded: number;
  scenes: number;
  edges: number;
  supersessions: number;
  l3_pending_proposals: number;
  domain_counts: Record<string, number>;
  fts_rows: number;
  messages_l0: number;
}

export interface SupersessionEntry {
  id: number;
  table_name: string;
  record_id: string;
  new_record_id?: string | null;
  slot_key?: string | null;
  snapshot_json: Record<string, unknown>;
  superseded_at: string;
  reason?: string | null;
}

export interface L3Proposal {
  id: string;
  target_file: string;
  diff_summary: string;
  proposed_content: string;
  rationale: string;
  status: string;
  created_at: string;
  resolved_at?: string | null;
}

export interface Artifact {
  id: string;
  kind: 'markdown' | 'mermaid' | 'drawio_xml' | 'html' | 'code' | 'diff';
  title: string;
  content: string;
  created_at: string;
}

export interface ArchivedArticle {
  id: string;
  category: string;
  title: string;
  summary: string;
  markdown_body: string;
  created_at: string;
}

export interface PendingApproval {
  approval_id: string;
  run_id: string;
  tool_name: string;
  reason: string;
  tainted: boolean;
  arguments_preview: string;
  created_at: string;
}

export interface TraceSummary {
  trace_id: string;
  thread_id: string;
  channel: string;
  model_name: string;
  started_at: string;
  finished_at?: string | null;
  status: string;
  tainted: boolean;
  prompt_tokens: number;
  completion_tokens: number;
  cache_read_tokens: number;
  cache_hit_pct: number;
  total_cost_usd: number;
}

export interface ScheduledJob {
  id: string;
  name: string;
  cron_expr: string;
  lane: string;
  mode: string;
  urgency: string;
  enabled: boolean;
  last_run_at?: string | null;
  last_status?: string | null;
  next_run_at?: string | null;
}

export interface DeliveryStatusSnapshot {
  pending_weixin_digests: Array<{
    id: number;
    title: string;
    summary: string;
    article_id?: string | null;
    created_at: string;
  }>;
  recent_outbox: Array<{
    id: string;
    category: string;
    title: string;
    primary_channel: string;
    final_channel: string;
    status: string;
    detail?: string | null;
    created_at: string;
  }>;
  articles_count: number;
}

export type AgUiEvent =
  | { type: 'RUN_STARTED'; run_id: string; thread_id: string; model: string }
  | {
      type: 'RECALL_COMPLETED';
      run_id: string;
      skipped: boolean;
      reason: string;
      latency_ms: number;
      token_budget_used: number;
      hits: RecallSignalBreakdown[];
    }
  | { type: 'REASONING_DELTA'; run_id: string; delta: string }
  | { type: 'TOOL_CALL_START'; run_id: string; tool_call_id: string; tool_name: string; tier: string; tainted: boolean }
  | { type: 'TOOL_CALL_END'; run_id: string; tool_call_id: string; tool_name: string; ok: boolean; preview: string; duration_ms: number }
  | { type: 'APPROVAL_REQUIRED'; run_id: string; approval_id: string; tool_name: string; reason: string; tainted: boolean; arguments_preview: string }
  | { type: 'TEXT_DELTA'; run_id: string; delta: string }
  | { type: 'ARTIFACT_CREATED'; run_id: string; artifact: Artifact }
  | { type: 'RUN_FINISHED'; run_id: string; thread_id: string; elapsed_ms: number; usage: { prompt_tokens: number; completion_tokens: number; cache_read_tokens: number } }
  | { type: 'RUN_ERROR'; run_id: string; message: string };
