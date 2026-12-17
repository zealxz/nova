use std::path::{Path, PathBuf};
use std::sync::Arc;

use nova_core::compaction::spill_oversized_tool_output;
use nova_core::{ActionTier, NovaError, Result, ToolDefinition};
use nova_memory::{
    AtomKind, DomainRecordInput, MemoryStore, NewAtomInput, RecallEngine, RecallQuery, Visibility,
};
use nova_sandbox::{PolicyDecision, PolicyEngine, SandboxDriver, TaintContext};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::mcp_pool::LazyMcpPool;
use crate::skills::SkillLoader;
use crate::web::WebCascade;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecOutcome {
    pub ok: bool,
    pub output: String,
    pub tainted_turn: bool,
    pub approval_required: Option<String>,
    pub spilled_path: Option<String>,
}

/// Central tool dispatcher uniting Memory, Skills, Web Cascade, Lazy MCP, and Sandboxed File/Shell ops.
pub struct ToolRegistry {
    store: MemoryStore,
    recall: Arc<RecallEngine>,
    policy: PolicyEngine,
    sandbox: Arc<dyn SandboxDriver>,
    skills: SkillLoader,
    web: WebCascade,
    mcp: LazyMcpPool,
    work_dir: PathBuf,
    artifacts_dir: PathBuf,
    inline_max_chars: usize,
}

impl ToolRegistry {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        store: MemoryStore,
        recall: Arc<RecallEngine>,
        policy: PolicyEngine,
        sandbox: Arc<dyn SandboxDriver>,
        skills: SkillLoader,
        web: WebCascade,
        mcp: LazyMcpPool,
        work_dir: PathBuf,
        artifacts_dir: PathBuf,
        inline_max_chars: usize,
    ) -> Self {
        Self {
            store,
            recall,
            policy,
            sandbox,
            skills,
            web,
            mcp,
            work_dir,
            artifacts_dir,
            inline_max_chars: inline_max_chars.max(500),
        }
    }

    pub fn mcp_pool(&self) -> &LazyMcpPool {
        &self.mcp
    }

    pub fn skill_loader(&self) -> &SkillLoader {
        &self.skills
    }

    pub fn policy_engine(&self) -> &PolicyEngine {
        &self.policy
    }

    pub fn definitions(&self) -> Vec<ToolDefinition> {
        vec![
            ToolDefinition {
                name: "memory_recall".to_string(),
                namespace: "memory".to_string(),
                description: "Query Nova's four-tier memory engine (L2 scenes, L1 bi-temporal atoms, and structured life_index tables).".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": { "query": { "type": "string" } },
                    "required": ["query"]
                }),
                tier: ActionTier::ReadOnly,
                untrusted_output: false,
            },
            ToolDefinition {
                name: "memory_retain".to_string(),
                namespace: "memory".to_string(),
                description: "Store or bi-temporally supersede a durable fact, hard constraint, preference, experience, or foresight signal. Pass supersedes_id when the user explicitly revises an existing preference; never overwrite unrelated constraints.".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "kind": { "type": "string", "enum": ["fact","constraint","preference","experience","foresight"] },
                        "subject": { "type": "string" },
                        "content": { "type": "string" },
                        "tags": { "type": "array", "items": { "type": "string" } },
                        "decay_exempt": { "type": "boolean" },
                        "visibility": { "type": "string", "enum": ["private", "shared"] },
                        "supersedes_id": { "type": "string", "description": "Optional active atom ID (from nova://atoms/<id>) to bi-temporally supersede." },
                        "valid_to": { "type": "string" },
                        "reason": { "type": "string" }
                    },
                    "required": ["kind", "subject", "content"]
                }),
                tier: ActionTier::LocalWrite,
                untrusted_output: false,
            },
            ToolDefinition {
                name: "memory_domain_remember".to_string(),
                namespace: "memory".to_string(),
                description: "Upsert a structured life_index record (media, products, places, preferences, projects, decisions, fables, notes).".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "table": { "type": "string" },
                        "subject": { "type": "string" },
                        "value": { "type": "string" },
                        "secondary": { "type": "string" },
                        "status": { "type": "string" },
                        "notes": { "type": "string" },
                        "tags": { "type": "array", "items": { "type": "string" } }
                    },
                    "required": ["table", "subject", "value"]
                }),
                tier: ActionTier::LocalWrite,
                untrusted_output: false,
            },
            ToolDefinition {
                name: "memory_fables_check".to_string(),
                namespace: "memory".to_string(),
                description: "Check recent fable concepts for duplicate prevention before writing a new fable.".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": { "concept": { "type": "string" } },
                    "required": ["concept"]
                }),
                tier: ActionTier::ReadOnly,
                untrusted_output: false,
            },
            ToolDefinition {
                name: "expand_context".to_string(),
                namespace: "memory".to_string(),
                description: "Losslessly expand a compacted LCM DAG summary node back to its raw L0 messages.".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": { "node_id": { "type": "string" } },
                    "required": ["node_id"]
                }),
                tier: ActionTier::ReadOnly,
                untrusted_output: false,
            },
            ToolDefinition {
                name: "skill_load".to_string(),
                namespace: "skills".to_string(),
                description: "Load the full Markdown instructions of a registered skill by name.".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": { "name": { "type": "string" } },
                    "required": ["name"]
                }),
                tier: ActionTier::ReadOnly,
                untrusted_output: false,
            },
            ToolDefinition {
                name: "web_search".to_string(),
                namespace: "web".to_string(),
                description: "Search the web via Exa / local SearXNG cascade.".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "query": { "type": "string" },
                        "limit": { "type": "integer" }
                    },
                    "required": ["query"]
                }),
                tier: ActionTier::ReadOnly,
                untrusted_output: true,
            },
            ToolDefinition {
                name: "web_fetch".to_string(),
                namespace: "web".to_string(),
                description: "Fetch and convert a web URL into clean Markdown via native Readability + Jina fallback.".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": { "url": { "type": "string" } },
                    "required": ["url"]
                }),
                tier: ActionTier::ReadOnly,
                untrusted_output: true,
            },
            ToolDefinition {
                name: "read_file".to_string(),
                namespace: "fs".to_string(),
                description: "Read a local UTF-8 text file respecting denied security paths.".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": { "path": { "type": "string" } },
                    "required": ["path"]
                }),
                tier: ActionTier::ReadOnly,
                untrusted_output: false,
            },
            ToolDefinition {
                name: "write_file".to_string(),
                namespace: "fs".to_string(),
                description: "Write a local text file outside configured readonly zones.".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string" },
                        "content": { "type": "string" }
                    },
                    "required": ["path", "content"]
                }),
                tier: ActionTier::LocalWrite,
                untrusted_output: false,
            },
            ToolDefinition {
                name: "shell_exec".to_string(),
                namespace: "shell".to_string(),
                description: "Execute a shell command inside Nova's OS sandbox (Linux Landlock + PolicyEngine).".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "command": { "type": "string" },
                        "timeout_secs": { "type": "integer" }
                    },
                    "required": ["command"]
                }),
                tier: ActionTier::LocalWrite,
                untrusted_output: false,
            },
            ToolDefinition {
                name: "mcp_describe".to_string(),
                namespace: "mcp".to_string(),
                description: "Two-phase lazy MCP discovery: inspect tool schemas for a configured namespace.".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": { "namespace": { "type": "string" } },
                    "required": ["namespace"]
                }),
                tier: ActionTier::ReadOnly,
                untrusted_output: false,
            },
            ToolDefinition {
                name: "mcp_call".to_string(),
                namespace: "mcp".to_string(),
                description: "Invoke a tool inside a lazy-loaded MCP server namespace.".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "namespace": { "type": "string" },
                        "tool": { "type": "string" },
                        "arguments": { "type": "object" }
                    },
                    "required": ["namespace", "tool"]
                }),
                tier: ActionTier::ExternalSideEffect,
                untrusted_output: true,
            },
        ]
    }

    pub async fn execute(
        &self,
        tool_name: &str,
        args: &Value,
        taint: &mut TaintContext,
        approved_override: bool,
    ) -> Result<ToolExecOutcome> {
        let tier = if tool_name == "mcp_call" {
            let ns = args.get("namespace").and_then(Value::as_str).unwrap_or("");
            self.mcp.tier_for_namespace(ns)
        } else {
            self.definitions()
                .into_iter()
                .find(|d| d.name == tool_name)
                .map(|d| d.tier)
                .unwrap_or(ActionTier::LocalWrite)
        };

        let cmd_text = if tool_name == "shell_exec" {
            args.get("command").and_then(Value::as_str)
        } else {
            None
        };

        // Policy & TaintGate check
        match self
            .policy
            .evaluate_tool_action(tool_name, tier, taint, cmd_text)
        {
            PolicyDecision::Deny { reason } => return Err(NovaError::SandboxDenied(reason)),
            PolicyDecision::AskApproval { reason, .. } if !approved_override => {
                return Ok(ToolExecOutcome {
                    ok: false,
                    output: String::new(),
                    tainted_turn: taint.is_tainted(),
                    approval_required: Some(reason),
                    spilled_path: None,
                });
            }
            _ => {}
        }

        let raw_output = match tool_name {
            "memory_recall" => {
                let q = args.get("query").and_then(Value::as_str).unwrap_or("");
                let res = self.recall.recall(&RecallQuery::new(q)).await?;
                serde_json::to_string_pretty(&res)?
            }
            "memory_retain" => {
                let kind =
                    AtomKind::parse(args.get("kind").and_then(Value::as_str).unwrap_or("fact"))?;
                let subject = args.get("subject").and_then(Value::as_str).unwrap_or("");
                let content = args.get("content").and_then(Value::as_str).unwrap_or("");
                let tags: Vec<String> = args
                    .get("tags")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .map(ToString::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                let decay_exempt = args
                    .get("decay_exempt")
                    .and_then(Value::as_bool)
                    .unwrap_or(kind == AtomKind::Constraint);
                let visibility = args
                    .get("visibility")
                    .and_then(Value::as_str)
                    .map(Visibility::parse)
                    .unwrap_or(Visibility::Private);
                let supersedes_id = args
                    .get("supersedes_id")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| s.strip_prefix("nova://atoms/").unwrap_or(s).to_string());
                let out = self.store.retain_atom(NewAtomInput {
                    id: None,
                    kind,
                    subject: subject.to_string(),
                    content: content.to_string(),
                    tags,
                    confidence: 1.0,
                    decay_exempt,
                    visibility,
                    valid_from: None,
                    valid_to: args
                        .get("valid_to")
                        .and_then(Value::as_str)
                        .map(ToString::to_string),
                    supersedes_id,
                    supersede_reason: args
                        .get("reason")
                        .and_then(Value::as_str)
                        .map(ToString::to_string),
                    provenance: json!({"source": "agent_tool"}),
                })?;
                serde_json::to_string(&out)?
            }
            "memory_domain_remember" => {
                let input: DomainRecordInput = serde_json::from_value(args.clone())?;
                let id = self.store.upsert_domain_record(&input)?;
                json!({ "ok": true, "table": input.table, "id": id }).to_string()
            }
            "memory_fables_check" => {
                let concept = args.get("concept").and_then(Value::as_str).unwrap_or("");
                let matches = self.store.check_fable_duplicate(concept)?;
                json!({ "duplicate_found": !matches.is_empty(), "matches": matches }).to_string()
            }
            "expand_context" => {
                let node_id = args.get("node_id").and_then(Value::as_str).unwrap_or("");
                let msgs = self.store.expand_dag_node_messages(node_id)?;
                serde_json::to_string_pretty(&msgs)?
            }
            "skill_load" => {
                let name = args.get("name").and_then(Value::as_str).unwrap_or("");
                self.skills
                    .load_body(name)?
                    .unwrap_or_else(|| format!("skill '{name}' not found"))
            }
            "web_search" => {
                let query = args.get("query").and_then(Value::as_str).unwrap_or("");
                let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(5) as usize;
                let hits = self.web.search(query, limit).await?;
                taint.mark_tainted(format!("web_search:{query}"));
                serde_json::to_string_pretty(&hits)?
            }
            "web_fetch" => {
                let url = args.get("url").and_then(Value::as_str).unwrap_or("");
                let page = self.web.fetch_markdown(url).await?;
                taint.mark_tainted(format!("web_fetch:{url}"));
                format!(
                    "# {}\n(extractor: {})\n\n{}",
                    page.title, page.extractor, page.markdown
                )
            }
            "read_file" => {
                let raw_path = args.get("path").and_then(Value::as_str).unwrap_or("");
                let target = resolve_path(&self.work_dir, raw_path);
                match self.policy.evaluate_path_access(&target, false, taint) {
                    PolicyDecision::Deny { reason } => {
                        return Err(NovaError::SandboxDenied(reason));
                    }
                    PolicyDecision::AskApproval { reason, .. } if !approved_override => {
                        return Ok(ToolExecOutcome {
                            ok: false,
                            output: String::new(),
                            tainted_turn: taint.is_tainted(),
                            approval_required: Some(reason),
                            spilled_path: None,
                        });
                    }
                    _ => {}
                }
                std::fs::read_to_string(&target)?
            }
            "write_file" => {
                let raw_path = args.get("path").and_then(Value::as_str).unwrap_or("");
                let content = args.get("content").and_then(Value::as_str).unwrap_or("");
                let target = resolve_path(&self.work_dir, raw_path);
                match self.policy.evaluate_path_access(&target, true, taint) {
                    PolicyDecision::Deny { reason } => {
                        return Err(NovaError::SandboxDenied(reason));
                    }
                    PolicyDecision::AskApproval { reason, .. } if !approved_override => {
                        return Ok(ToolExecOutcome {
                            ok: false,
                            output: String::new(),
                            tainted_turn: taint.is_tainted(),
                            approval_required: Some(reason),
                            spilled_path: None,
                        });
                    }
                    _ => {}
                }
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&target, content)?;
                json!({ "ok": true, "written_bytes": content.len(), "path": target.display().to_string() }).to_string()
            }
            "shell_exec" => {
                let command = args.get("command").and_then(Value::as_str).unwrap_or("");
                let timeout_secs = args
                    .get("timeout_secs")
                    .and_then(Value::as_u64)
                    .unwrap_or(60)
                    .clamp(1, 600);
                let out = self
                    .sandbox
                    .exec_shell(
                        command,
                        &self.work_dir,
                        timeout_secs,
                        &[self.work_dir.clone(), self.artifacts_dir.clone()],
                        self.policy.readonly_zones(),
                    )
                    .await?;
                serde_json::to_string_pretty(&out)?
            }
            "mcp_describe" => {
                let ns = args.get("namespace").and_then(Value::as_str).unwrap_or("");
                let tools = self.mcp.describe_namespace(ns).await?;
                serde_json::to_string_pretty(&tools)?
            }
            "mcp_call" => {
                let ns = args.get("namespace").and_then(Value::as_str).unwrap_or("");
                let tool = args.get("tool").and_then(Value::as_str).unwrap_or("");
                let tool_args = args.get("arguments").cloned().unwrap_or_else(|| json!({}));
                let res = self.mcp.call_tool(ns, tool, tool_args).await?;
                taint.mark_tainted(format!("mcp:{ns}:{tool}"));
                serde_json::to_string_pretty(&res)?
            }
            other => {
                return Err(NovaError::Tool {
                    tool: other.to_string(),
                    message: "unknown tool".to_string(),
                });
            }
        };

        let (preview, spilled_path) =
            spill_oversized_tool_output(&raw_output, self.inline_max_chars, &self.artifacts_dir)?;

        Ok(ToolExecOutcome {
            ok: true,
            output: preview,
            tainted_turn: taint.is_tainted(),
            approval_required: None,
            spilled_path,
        })
    }
}

fn resolve_path(base: &Path, raw: &str) -> PathBuf {
    let p = nova_core::config::expand_tilde(raw);
    if p.is_absolute() { p } else { base.join(p) }
}
