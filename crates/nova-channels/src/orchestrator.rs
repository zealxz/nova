use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::Instant;

use chrono::Utc;
use nova_core::compaction::{fold_deterministic_dag_node, should_compact};
use nova_core::{
    ActionTier, AgUiEvent, Artifact, ArtifactKind, Attachment, ChannelKind, ChatMessage,
    HotContext, LlmRequest, ModelTier, NovaConfig, NovaError, NovaHome, Result, SpanRecord,
    StreamChunk, TieredModelRouter, TokenAuditRecord, TraceRecorder, assemble_turn_messages,
    build_static_system_prompt,
};
use nova_memory::{
    MemoryStore, RecallEngine, RecallQuery, RetainOutcome, detect_pushback_conflict,
};
use nova_sandbox::TaintContext;
use nova_tools::ToolRegistry;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::{Mutex, RwLock, broadcast, mpsc, oneshot};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SequencedEvent {
    pub id: u64,
    pub event: AgUiEvent,
}

/// Bounded ring-buffer event hub supporting AG-UI Resumable SSE (`Last-Event-ID` cursor replay).
#[derive(Clone)]
pub struct EventStreamHub {
    inner: Arc<Mutex<EventBufferInner>>,
    tx: broadcast::Sender<SequencedEvent>,
}

struct EventBufferInner {
    next_id: u64,
    capacity: usize,
    ring: VecDeque<SequencedEvent>,
}

impl EventStreamHub {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(64);
        let (tx, _) = broadcast::channel(cap);
        Self {
            inner: Arc::new(Mutex::new(EventBufferInner {
                next_id: 1,
                capacity: cap,
                ring: VecDeque::with_capacity(cap),
            })),
            tx,
        }
    }

    pub async fn emit(&self, event: AgUiEvent) -> u64 {
        let mut guard = self.inner.lock().await;
        let id = guard.next_id;
        guard.next_id += 1;
        let seq = SequencedEvent { id, event };
        if guard.ring.len() >= guard.capacity {
            guard.ring.pop_front();
        }
        guard.ring.push_back(seq.clone());
        let _ = self.tx.send(seq);
        id
    }

    pub async fn replay_since(&self, last_event_id: u64) -> Vec<SequencedEvent> {
        let guard = self.inner.lock().await;
        guard
            .ring
            .iter()
            .filter(|e| e.id > last_event_id)
            .cloned()
            .collect()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<SequencedEvent> {
        self.tx.subscribe()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingApproval {
    pub approval_id: String,
    pub run_id: String,
    pub tool_name: String,
    pub reason: String,
    pub tainted: bool,
    pub arguments_preview: String,
    pub created_at: String,
}

type PendingApprovalEntry = (PendingApproval, oneshot::Sender<bool>);
type PendingApprovalMap = Arc<Mutex<HashMap<String, PendingApprovalEntry>>>;

/// Interactive Human-in-the-Loop approval gate for `taintgate` & external side effects.
#[derive(Clone, Default)]
pub struct ApprovalHub {
    pending: PendingApprovalMap,
}

impl ApprovalHub {
    pub async fn request(
        &self,
        run_id: &str,
        tool_name: &str,
        reason: &str,
        tainted: bool,
        arguments_preview: &str,
    ) -> (PendingApproval, oneshot::Receiver<bool>) {
        let id = format!("apr_{}", &uuid::Uuid::new_v4().simple().to_string()[..10]);
        let item = PendingApproval {
            approval_id: id.clone(),
            run_id: run_id.to_string(),
            tool_name: tool_name.to_string(),
            reason: reason.to_string(),
            tainted,
            arguments_preview: arguments_preview.to_string(),
            created_at: Utc::now().to_rfc3339(),
        };
        let (tx, rx) = oneshot::channel();
        self.pending.lock().await.insert(id, (item.clone(), tx));
        (item, rx)
    }

    pub async fn list_pending(&self) -> Vec<PendingApproval> {
        self.pending
            .lock()
            .await
            .values()
            .map(|(p, _)| p.clone())
            .collect()
    }

    pub async fn decide(&self, approval_id: &str, approved: bool) -> bool {
        if let Some((_, tx)) = self.pending.lock().await.remove(approval_id) {
            let _ = tx.send(approved);
            true
        } else {
            false
        }
    }
}

pub struct AgentOrchestrator {
    cfg: Arc<RwLock<NovaConfig>>,
    store: MemoryStore,
    recall: Arc<RecallEngine>,
    router: Arc<TieredModelRouter>,
    tools: Arc<ToolRegistry>,
    hot_context: Arc<Mutex<HotContext>>,
    events: EventStreamHub,
    approvals: ApprovalHub,
    active_cancels: Arc<Mutex<HashMap<String, oneshot::Sender<()>>>>,
    _initial_has_primary_key: bool,
}

impl AgentOrchestrator {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        cfg: NovaConfig,
        store: MemoryStore,
        recall: Arc<RecallEngine>,
        router: Arc<TieredModelRouter>,
        tools: Arc<ToolRegistry>,
        hot_context: HotContext,
        events: EventStreamHub,
        approvals: ApprovalHub,
        has_primary_key: bool,
    ) -> Self {
        Self {
            cfg: Arc::new(RwLock::new(cfg)),
            store,
            recall,
            router,
            tools,
            hot_context: Arc::new(Mutex::new(hot_context)),
            events,
            approvals,
            active_cancels: Arc::new(Mutex::new(HashMap::new())),
            _initial_has_primary_key: has_primary_key,
        }
    }

    pub fn events(&self) -> &EventStreamHub {
        &self.events
    }

    pub fn approvals(&self) -> &ApprovalHub {
        &self.approvals
    }

    pub fn router(&self) -> &Arc<TieredModelRouter> {
        &self.router
    }

    pub fn tools(&self) -> &Arc<ToolRegistry> {
        &self.tools
    }

    pub async fn config_snapshot(&self) -> NovaConfig {
        self.cfg.read().await.clone()
    }

    pub async fn update_config_and_reload(
        &self,
        next_cfg: NovaConfig,
        home: &NovaHome,
    ) -> Result<()> {
        next_cfg.save_to_home(home)?;
        let (_, env_map) = NovaConfig::load_from_home(home)?;
        self.router
            .hot_reload(&next_cfg.providers, &env_map)
            .await?;
        let next_hot = HotContext::load(home, &next_cfg.memory)?;
        *self.hot_context.lock().await = next_hot;
        self.tools
            .mcp_pool()
            .hot_reload(next_cfg.mcp_servers.clone())
            .await;
        *self.cfg.write().await = next_cfg;
        Ok(())
    }

    pub async fn reload_hot_context(&self, home: &NovaHome) -> Result<()> {
        let mem_cfg = self.cfg.read().await.memory.clone();
        let next_hot = HotContext::load(home, &mem_cfg)?;
        *self.hot_context.lock().await = next_hot;
        Ok(())
    }

    pub async fn cancel_thread_run(&self, thread_id: &str) -> bool {
        if let Some(tx) = self.active_cancels.lock().await.remove(thread_id) {
            let _ = tx.send(());
            true
        } else {
            false
        }
    }

    pub async fn run_turn(
        &self,
        thread_id: &str,
        user_text: &str,
        channel: ChannelKind,
        reasoning_override: Option<String>,
    ) -> Result<(String, ChatMessage)> {
        self.run_turn_with_options(
            thread_id,
            user_text,
            channel,
            reasoning_override,
            None,
            Vec::new(),
            true,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn run_turn_with_options(
        &self,
        thread_id: &str,
        user_text: &str,
        channel: ChannelKind,
        reasoning_override: Option<String>,
        model_profile_id: Option<String>,
        attachments: Vec<Attachment>,
        persist_user_message: bool,
    ) -> Result<(String, ChatMessage)> {
        let run_id = format!("run_{}", &uuid::Uuid::new_v4().simple().to_string()[..12]);
        let started = Instant::now();
        let model_name = self
            .router
            .model_for_profile(model_profile_id.as_deref())
            .await;

        let (cancel_tx, mut cancel_rx) = oneshot::channel::<()>();
        self.active_cancels
            .lock()
            .await
            .insert(thread_id.to_string(), cancel_tx);

        self.store.with_conn(|conn| {
            TraceRecorder::start_trace(
                conn,
                &run_id,
                thread_id,
                &format!("{channel:?}").to_lowercase(),
                &model_name,
            )
        })?;

        self.events
            .emit(AgUiEvent::RunStarted {
                run_id: run_id.clone(),
                thread_id: thread_id.to_string(),
                model: model_name.clone(),
            })
            .await;

        let user_msg =
            ChatMessage::user_with_attachments(thread_id, user_text, channel, attachments);
        if persist_user_message {
            self.store.append_message(&user_msg)?;
        }

        // 1. Pre-turn 4-signal hybrid recall (keeps Hot System Prompt static & cache-warm).
        // Memory mutations happen exclusively through structured LLM `memory_retain` tool calls,
        // never via brittle per-turn substring heuristics.
        let recall_start = Utc::now();
        let recall_res = self.recall.recall(&RecallQuery::new(user_text)).await?;
        let recalled_uris: Vec<String> = recall_res
            .hits
            .iter()
            .map(|h| h.target_uri.clone())
            .collect();
        let pushback = detect_pushback_conflict(&self.store, user_text, &recalled_uris)?;
        if let Some(ref pb) = pushback {
            self.events
                .emit(AgUiEvent::PushbackDetected {
                    run_id: run_id.clone(),
                    atom_id: pb.atom_id.clone(),
                    subject: pb.subject.clone(),
                    content: pb.content.clone(),
                    recorded_date: pb.recorded_date.clone(),
                    trigger_summary: pb.trigger_summary.clone(),
                })
                .await;
        }
        self.store.with_conn(|conn| {
            TraceRecorder::record_span(
                conn,
                &SpanRecord {
                    span_id: format!("sp_recall_{run_id}"),
                    trace_id: run_id.clone(),
                    parent_span_id: None,
                    name: "pre_turn_recall".to_string(),
                    started_at: recall_start,
                    duration_ms: recall_res.latency_ms,
                    attributes: json!({
                        "skipped": recall_res.skipped,
                        "reason": recall_res.skip_reason,
                        "hits": recall_res.hits.len(),
                        "token_budget_used": recall_res.token_budget_used
                    }),
                },
            )
        })?;

        self.events
            .emit(AgUiEvent::RecallCompleted {
                run_id: run_id.clone(),
                skipped: recall_res.skipped,
                reason: recall_res.skip_reason.clone(),
                latency_ms: recall_res.latency_ms,
                token_budget_used: recall_res.token_budget_used,
                hits: recall_res.hits.clone(),
            })
            .await;

        let has_key = self
            .router
            .has_key_for_profile(model_profile_id.as_deref())
            .await;
        if !has_key {
            self.active_cancels.lock().await.remove(thread_id);
            let err_msg = format!(
                "Model '{model_name}' requires an API key. Open Settings -> Models to add your key or select a local Ollama model."
            );
            let _ = self.store.with_conn(|conn| {
                TraceRecorder::finish_trace(
                    conn,
                    &run_id,
                    "missing_api_key",
                    false,
                    &recall_res.hits,
                    0.0,
                )
            });
            self.events
                .emit(AgUiEvent::RunError {
                    run_id: run_id.clone(),
                    message: err_msg.clone(),
                })
                .await;
            return Err(NovaError::Config(err_msg));
        }

        let cfg_snap = self.cfg.read().await.clone();

        // 2. Load recent thread history + check lossless LCM DAG compaction threshold
        let mut history = self.store.load_thread_messages(thread_id, 60)?;
        if history.last().map(|m| m.id.as_str()) == Some(user_msg.id.as_str()) {
            history.pop();
        }
        if cfg_snap.compaction.enabled
            && should_compact(
                &history,
                cfg_snap.providers.primary.context_length,
                cfg_snap.compaction.high_water_ratio,
                cfg_snap.compaction.protect_recent_turns,
            )
        {
            let fold_len = history
                .len()
                .saturating_sub(cfg_snap.compaction.protect_recent_turns);
            let to_fold: Vec<ChatMessage> = history.drain(..fold_len).collect();
            let dag_node = fold_deterministic_dag_node(thread_id, None, &to_fold);
            self.store.save_dag_node(&dag_node)?;
            let summary_msg = ChatMessage::assistant(
                thread_id,
                format!(
                    "[LCM DAG Compaction id={}]\nAnchored Constraints: {:?}\n{}",
                    dag_node.id, dag_node.anchored_constraints, dag_node.summary_text
                ),
                None,
            );
            history.insert(0, summary_msg);
        }

        let static_sys = {
            let mut hot = self.hot_context.lock().await;
            hot.skills_catalog = self.tools.skill_loader().render_static_catalog();
            hot.mcp_catalog = self.tools.mcp_pool().render_static_catalog();
            build_static_system_prompt(&hot)
        };

        let mut dynamic_context = recall_res.context_block.clone();
        if let Some(ref pb) = pushback {
            if !dynamic_context.is_empty() {
                dynamic_context.push_str("\n\n");
            }
            dynamic_context.push_str(&format!(
                "[ACTIVE USER GUARDRAIL RECALLED]\nSaved {} '{}' (recorded {}): {}\nIf the user's request conflicts with this saved guardrail, cite it candidly and warn before proceeding.",
                pb.kind, pb.subject, pb.recorded_date, pb.content
            ));
        }
        let recalled_opt = if dynamic_context.is_empty() {
            None
        } else {
            Some(dynamic_context.as_str())
        };
        let mut working_msgs =
            assemble_turn_messages(&static_sys, &history, recalled_opt, &user_msg);
        let tool_defs = self.tools.definitions();
        let mut taint = TaintContext::default();
        let mut total_usage = nova_core::TokenUsage::default();
        let mut final_reply = String::new();
        let mut final_reasoning: Option<String> = None;

        // 3. Multi-step tool-calling & streaming loop (bounded at 12 iterations per turn)
        for step in 0..12 {
            let llm_start = Utc::now();
            let llm_t0 = Instant::now();
            let (chunk_tx, mut chunk_rx) = mpsc::channel::<StreamChunk>(64);
            let events_clone = self.events.clone();
            let run_id_clone = run_id.clone();
            let forwarder = tokio::spawn(async move {
                while let Some(chunk) = chunk_rx.recv().await {
                    match chunk {
                        StreamChunk::ReasoningDelta(d) => {
                            events_clone
                                .emit(AgUiEvent::ReasoningDelta {
                                    run_id: run_id_clone.clone(),
                                    delta: d,
                                })
                                .await;
                        }
                        StreamChunk::TextDelta(d) => {
                            events_clone
                                .emit(AgUiEvent::TextDelta {
                                    run_id: run_id_clone.clone(),
                                    delta: d,
                                })
                                .await;
                        }
                    }
                }
            });

            let req = LlmRequest {
                messages: working_msgs.clone(),
                tools: tool_defs.clone(),
                temperature: None,
                max_tokens: None,
                reasoning_effort_override: reasoning_override.clone(),
                json_mode: false,
            };

            let stream_fut = self.router.stream_profile(
                model_profile_id.as_deref(),
                ModelTier::Primary,
                req,
                chunk_tx,
            );
            let resp = tokio::select! {
                _ = &mut cancel_rx => {
                    forwarder.abort();
                    self.active_cancels.lock().await.remove(thread_id);
                    let _ = self.store.with_conn(|conn| {
                        TraceRecorder::finish_trace(
                            conn,
                            &run_id,
                            "cancelled",
                            taint.is_tainted(),
                            &recall_res.hits,
                            total_usage.estimated_cost_usd,
                        )
                    });
                    self.events
                        .emit(AgUiEvent::RunCancelled {
                            run_id: run_id.clone(),
                            thread_id: thread_id.to_string(),
                        })
                        .await;
                    return Err(NovaError::Validation("generation cancelled by user".into()));
                }
                res = stream_fut => match res {
                    Ok(r) => r,
                    Err(e) => {
                        let _ = forwarder.await;
                        self.active_cancels.lock().await.remove(thread_id);
                        let _ = self.store.with_conn(|conn| {
                            TraceRecorder::finish_trace(
                                conn,
                                &run_id,
                                "error",
                                taint.is_tainted(),
                                &recall_res.hits,
                                total_usage.estimated_cost_usd,
                            )
                        });
                        self.events
                            .emit(AgUiEvent::RunError {
                                run_id: run_id.clone(),
                                message: e.to_string(),
                            })
                            .await;
                        return Err(e);
                    }
                }
            };
            let _ = forwarder.await;
            let llm_ms = llm_t0.elapsed().as_millis() as u64;

            total_usage.prompt_tokens += resp.usage.prompt_tokens;
            total_usage.completion_tokens += resp.usage.completion_tokens;
            total_usage.cache_read_tokens += resp.usage.cache_read_tokens;
            total_usage.cache_creation_tokens += resp.usage.cache_creation_tokens;

            let span_id = format!("sp_llm_{run_id}_{step}");
            self.store.with_conn(|conn| {
                TraceRecorder::record_span(
                    conn,
                    &SpanRecord {
                        span_id: span_id.clone(),
                        trace_id: run_id.clone(),
                        parent_span_id: None,
                        name: "gen_ai.client.inference".to_string(),
                        started_at: llm_start,
                        duration_ms: llm_ms,
                        attributes: json!({
                            "gen_ai.request.model": resp.model,
                            "tool_calls": resp.tool_calls.len(),
                        }),
                    },
                )?;
                TraceRecorder::record_token_audit(
                    conn,
                    &TokenAuditRecord {
                        trace_id: run_id.clone(),
                        span_id,
                        gen_ai_system: "nova_router".to_string(),
                        model_name: resp.model.clone(),
                        usage: resp.usage.clone(),
                    },
                )
            })?;

            if resp.tool_calls.is_empty() {
                final_reply = resp.content;
                final_reasoning = resp.reasoning_content;
                break;
            }

            let mut asst_tool_msg =
                ChatMessage::assistant(thread_id, &resp.content, resp.reasoning_content.clone());
            asst_tool_msg.tool_calls = resp.tool_calls.clone();
            working_msgs.push(asst_tool_msg);

            for tc in &resp.tool_calls {
                let tier = tool_defs
                    .iter()
                    .find(|d| d.name == tc.name)
                    .map(|d| d.tier)
                    .unwrap_or(ActionTier::LocalWrite);
                self.events
                    .emit(AgUiEvent::ToolCallStart {
                        run_id: run_id.clone(),
                        tool_call_id: tc.id.clone(),
                        tool_name: tc.name.clone(),
                        tier,
                        tainted: taint.is_tainted(),
                    })
                    .await;

                let t0 = Instant::now();
                let mut outcome = match self
                    .tools
                    .execute(&tc.name, &tc.arguments, &mut taint, false)
                    .await
                {
                    Ok(o) => o,
                    Err(e) => nova_tools::ToolExecOutcome {
                        ok: false,
                        output: format!("ERROR: {e}"),
                        tainted_turn: taint.is_tainted(),
                        approval_required: None,
                        spilled_path: None,
                    },
                };

                // Interactive HITL Approval wait if taintgate or external side-effect gate triggered
                if let Some(reason) = outcome.approval_required.clone() {
                    let args_preview: String = tc.arguments.to_string().chars().take(240).collect();
                    let (pending, rx) = self
                        .approvals
                        .request(
                            &run_id,
                            &tc.name,
                            &reason,
                            taint.is_tainted(),
                            &args_preview,
                        )
                        .await;
                    self.events
                        .emit(AgUiEvent::ApprovalRequired {
                            run_id: run_id.clone(),
                            approval_id: pending.approval_id.clone(),
                            tool_name: tc.name.clone(),
                            reason: reason.clone(),
                            tainted: taint.is_tainted(),
                            arguments_preview: args_preview,
                        })
                        .await;
                    let approved = tokio::time::timeout(std::time::Duration::from_secs(300), rx)
                        .await
                        .ok()
                        .and_then(|r| r.ok())
                        .unwrap_or(false);
                    if approved {
                        outcome = match self
                            .tools
                            .execute(&tc.name, &tc.arguments, &mut taint, true)
                            .await
                        {
                            Ok(o) => o,
                            Err(e) => nova_tools::ToolExecOutcome {
                                ok: false,
                                output: format!("ERROR after approval: {e}"),
                                tainted_turn: taint.is_tainted(),
                                approval_required: None,
                                spilled_path: None,
                            },
                        };
                    } else {
                        outcome.output = format!("REJECTED_BY_USER: {reason}");
                    }
                }

                let dur_ms = t0.elapsed().as_millis() as u64;
                self.events
                    .emit(AgUiEvent::ToolCallEnd {
                        run_id: run_id.clone(),
                        tool_call_id: tc.id.clone(),
                        tool_name: tc.name.clone(),
                        ok: outcome.ok,
                        preview: outcome.output.chars().take(240).collect(),
                        duration_ms: dur_ms,
                    })
                    .await;

                // Emit live graph mutation event whenever the LLM explicitly calls `memory_retain`
                if tc.name == "memory_retain"
                    && outcome.ok
                    && let Ok(retain_res) = serde_json::from_str::<RetainOutcome>(&outcome.output)
                {
                    match retain_res {
                        RetainOutcome::Inserted { id } => {
                            if let Ok(Some(atom)) = self.store.get_atom(&id) {
                                self.events
                                    .emit(AgUiEvent::MemoryMutated {
                                        run_id: run_id.clone(),
                                        action: "created".to_string(),
                                        kind: atom.kind.as_str().to_string(),
                                        new_id: atom.id,
                                        new_subject: atom.subject,
                                        new_content: atom.content,
                                        old_id: None,
                                        old_subject: None,
                                        old_content: None,
                                    })
                                    .await;
                            }
                        }
                        RetainOutcome::Superseded { old_id, new_id } => {
                            if let Ok(Some(new_atom)) = self.store.get_atom(&new_id) {
                                let old_atom = self.store.get_atom(&old_id).ok().flatten();
                                self.events
                                    .emit(AgUiEvent::MemoryMutated {
                                        run_id: run_id.clone(),
                                        action: "superseded".to_string(),
                                        kind: new_atom.kind.as_str().to_string(),
                                        new_id: new_atom.id,
                                        new_subject: new_atom.subject,
                                        new_content: new_atom.content,
                                        old_id: Some(old_id),
                                        old_subject: old_atom.as_ref().map(|a| a.subject.clone()),
                                        old_content: old_atom.as_ref().map(|a| a.content.clone()),
                                    })
                                    .await;
                            }
                        }
                        RetainOutcome::TouchedDuplicate { .. } => {}
                    }
                }

                working_msgs.push(ChatMessage::tool_result(thread_id, &tc.id, &outcome.output));
            }
        }

        self.active_cancels.lock().await.remove(thread_id);

        // Detect rich Mermaid / HTML / DrawIO artifacts to project into Side-by-Side Canvas
        for art in extract_artifacts(&final_reply, thread_id) {
            self.events
                .emit(AgUiEvent::ArtifactCreated {
                    run_id: run_id.clone(),
                    artifact: art,
                })
                .await;
        }

        let assistant_msg = ChatMessage::assistant_with_model(
            thread_id,
            &final_reply,
            final_reasoning,
            Some(model_name),
        );
        self.store.append_message(&assistant_msg)?;

        self.store.with_conn(|conn| {
            TraceRecorder::finish_trace(
                conn,
                &run_id,
                "ok",
                taint.is_tainted(),
                &recall_res.hits,
                total_usage.estimated_cost_usd,
            )
        })?;

        self.events
            .emit(AgUiEvent::RunFinished {
                run_id: run_id.clone(),
                thread_id: thread_id.to_string(),
                usage: total_usage,
                elapsed_ms: started.elapsed().as_millis() as u64,
            })
            .await;

        Ok((run_id, assistant_msg))
    }
}

pub fn extract_artifacts(markdown: &str, thread_id: &str) -> Vec<Artifact> {
    let mut out = Vec::new();
    let mut in_fence = false;
    let mut lang = String::new();
    let mut buf = String::new();
    for line in markdown.lines() {
        let trimmed = line.trim();
        if !in_fence && trimmed.starts_with("```") {
            lang = trimmed.trim_start_matches('`').trim().to_lowercase();
            if matches!(lang.as_str(), "mermaid" | "html" | "xml" | "drawio") {
                in_fence = true;
                buf.clear();
            }
        } else if in_fence && trimmed.starts_with("```") {
            in_fence = false;
            let kind = match lang.as_str() {
                "mermaid" => ArtifactKind::Mermaid,
                "html" => ArtifactKind::Html,
                "xml" | "drawio" => ArtifactKind::DrawioXml,
                _ => ArtifactKind::Code,
            };
            if !buf.trim().is_empty() {
                out.push(Artifact {
                    id: format!("artf_{}", &uuid::Uuid::new_v4().simple().to_string()[..10]),
                    kind,
                    title: format!("{} Canvas Artifact", lang.to_uppercase()),
                    content: buf.trim().to_string(),
                    source_thread_id: Some(thread_id.to_string()),
                    created_at: Utc::now(),
                });
            }
        } else if in_fence {
            buf.push_str(line);
            buf.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn resumable_event_hub_replays_events_after_last_event_id() {
        let hub = EventStreamHub::new(64);
        let id1 = hub
            .emit(AgUiEvent::TextDelta {
                run_id: "r1".to_string(),
                delta: "part1 ".to_string(),
            })
            .await;
        let _id2 = hub
            .emit(AgUiEvent::TextDelta {
                run_id: "r1".to_string(),
                delta: "part2".to_string(),
            })
            .await;
        let missed = hub.replay_since(id1).await;
        assert_eq!(missed.len(), 1);
        assert_eq!(missed[0].id, id1 + 1);
    }
}
