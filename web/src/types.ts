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

export interface Attachment {
  name: string;
  mime_type: string;
  data_url?: string;
  text_content?: string;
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
  attachments?: Attachment[];
  model?: string | null;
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
  archived_turns?: number;
}

export interface MemoryAtom {
  id: string;
  kind: 'fact' | 'constraint' | 'preference' | 'experience' | 'foresight';
  subject: string;
  content: string;
  tags: string[];
  confidence: number;
  salience: number;
  decay_exempt: boolean;
  visibility: 'private' | 'shared';
  valid_from: string;
  valid_to?: string | null;
  updated_at: string;
}

export interface GraphNodeView {
  id: string;
  uri: string;
  layer: 'L1' | 'L2';
  kind: string;
  label: string;
  summary: string;
  salience: number;
  decay_exempt: boolean;
  superseded?: boolean;
  superseded_by?: string | null;
}

export interface ImportedHighlight {
  id: string;
  kind: string;
  subject: string;
  content: string;
  action: 'inserted' | 'superseded' | 'duplicate' | string;
  superseded_id?: string | null;
  superseded_subject?: string | null;
  superseded_content?: string | null;
}

export interface ImportEstimate {
  detected_format: string;
  conversations_parsed: number;
  total_user_turns: number;
  recent_user_turns: number;
  estimated_input_tokens: number;
  recent_days: number;
}

export interface PurgeDemoReport {
  atoms_removed: number;
  scenes_removed: number;
  archived_turns_removed: number;
  proposals_removed: number;
  supersessions_removed: number;
}

export interface ImportReport {
  detected_format: string;
  conversations_parsed: number;
  messages_scanned: number;
  turns_archived?: number;
  atoms_created: number;
  atoms_active?: number;
  supersessions_applied: number;
  duplicates_skipped: number;
  scenes_created: number;
  extraction_mode?: string;
  highlights: ImportedHighlight[];
}

export interface LiveMemoryMutation {
  action: 'superseded' | 'created' | string;
  kind: string;
  new_id: string;
  new_subject: string;
  new_content: string;
  old_id?: string | null;
  old_subject?: string | null;
  old_content?: string | null;
  reason: string;
}

export interface PushbackMatch {
  atom_id: string;
  kind: string;
  subject: string;
  content: string;
  recorded_date: string;
  trigger_summary: string;
}

export interface LiveCheckResponse {
  mutation: LiveMemoryMutation | null;
  recall: RecallOutcome;
  pushback: PushbackMatch | null;
}

export interface GraphEdgeView {
  source_key: string;
  target_type: string;
  target_id: string;
  relation: string;
  weight: number;
}

export interface GraphSnapshot {
  nodes: GraphNodeView[];
  edges: GraphEdgeView[];
}

export interface SupersessionEntry {
  id: number;
  table_name: string;
  record_id: string;
  new_record_id: string;
  slot_key: string;
  snapshot_json: string;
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
}

export interface HotFileEntry {
  name: 'SOUL.md' | 'USER.md' | 'MEMORY.md';
  content: string;
  max_chars: number;
}

export interface Artifact {
  id: string;
  kind: 'markdown' | 'mermaid' | 'drawio_xml' | 'html' | 'code' | 'diff';
  title: string;
  content: string;
  source_thread_id?: string | null;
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
  status: string;
  tainted: boolean;
  prompt_tokens: number;
  completion_tokens: number;
  cache_read_tokens: number;
  cache_hit_pct: number;
  total_cost_usd: number;
  started_at: string;
  finished_at?: string | null;
}

export interface ScheduledJob {
  id: string;
  name: string;
  cron_expr: string;
  lane: string;
  mode: string;
  payload: string;
  urgency: string;
  enabled: boolean;
  last_run_at?: string | null;
  last_status?: string | null;
  next_run_at?: string | null;
}

export interface DeliveryStatusSnapshot {
  pending_weixin_digests: Array<{
    id: number;
    category: string;
    title: string;
    summary: string;
    created_at: string;
  }>;
  recent_outbox: Array<{
    id: string;
    channel: string;
    status: string;
    detail: string;
    created_at: string;
  }>;
  articles_count: number;
}

export type ProviderKind = 'openai_chat' | 'openai_responses' | 'anthropic_messages';

export interface ModelProfileStatus {
  id: string;
  label: string;
  provider_preset: string;
  kind: ProviderKind;
  base_url: string;
  api_key_env: string;
  model: string;
  context_length: number;
  reasoning_effort?: string | null;
  preserve_reasoning_content: boolean;
  allow_disable_thinking: boolean;
  disable_thinking: boolean;
  supports_vision: boolean;
  has_api_key: boolean;
  requires_api_key: boolean;
}

export interface ProviderTemplate {
  id: string;
  name: string;
  kind: ProviderKind;
  default_base_url: string;
  default_api_key_env: string;
  suggested_models: string[];
  requires_api_key: boolean;
  supports_vision: boolean;
  allow_disable_thinking: boolean;
}

export interface ProviderTestResult {
  ok: boolean;
  latency_ms: number;
  status_code: number;
  detail: string;
}

export interface SkillEntry {
  name: string;
  description: string;
  path: string;
}

export interface McpServerConfigView {
  transport: string;
  command: string;
  args: string[];
  url: string;
  idle_ttl_secs: number;
  timeout_secs: number;
  tier: string;
  description: string;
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
  | {
      type: 'MEMORY_MUTATED';
      run_id: string;
      action: string;
      kind: string;
      new_id: string;
      new_subject: string;
      new_content: string;
      old_id?: string | null;
      old_subject?: string | null;
      old_content?: string | null;
    }
  | {
      type: 'PUSHBACK_DETECTED';
      run_id: string;
      atom_id: string;
      subject: string;
      content: string;
      recorded_date: string;
      trigger_summary: string;
    }
  | { type: 'REASONING_DELTA'; run_id: string; delta: string }
  | {
      type: 'TOOL_CALL_START';
      run_id: string;
      tool_call_id: string;
      tool_name: string;
      tier: string;
      tainted: boolean;
    }
  | {
      type: 'TOOL_CALL_END';
      run_id: string;
      tool_call_id: string;
      tool_name: string;
      ok: boolean;
      preview: string;
      duration_ms: number;
    }
  | {
      type: 'APPROVAL_REQUIRED';
      run_id: string;
      approval_id: string;
      tool_name: string;
      reason: string;
      tainted: boolean;
      arguments_preview: string;
    }
  | { type: 'TEXT_DELTA'; run_id: string; delta: string }
  | { type: 'ARTIFACT_CREATED'; run_id: string; artifact: Artifact }
  | {
      type: 'RUN_FINISHED';
      run_id: string;
      thread_id: string;
      usage: {
        prompt_tokens: number;
        completion_tokens: number;
        cache_read_tokens: number;
        estimated_cost_usd: number;
      };
      elapsed_ms: number;
    }
  | { type: 'RUN_CANCELLED'; run_id: string; thread_id: string }
  | { type: 'RUN_ERROR'; run_id: string; message: string };
