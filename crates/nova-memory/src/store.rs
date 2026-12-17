use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use nova_core::compaction::ContextDagNode;
use nova_core::{ChatMessage, NovaError, Result, Role};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::embedding::f32_slice_to_le_bytes;
use crate::schema::{ensure_vec_table, open_in_memory_db, open_memory_db};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AtomKind {
    Fact,
    Constraint,
    Preference,
    Experience,
    Foresight,
}

impl AtomKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Fact => "fact",
            Self::Constraint => "constraint",
            Self::Preference => "preference",
            Self::Experience => "experience",
            Self::Foresight => "foresight",
        }
    }

    pub fn parse(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "fact" => Ok(Self::Fact),
            "constraint" => Ok(Self::Constraint),
            "preference" => Ok(Self::Preference),
            "experience" => Ok(Self::Experience),
            "foresight" => Ok(Self::Foresight),
            other => Err(NovaError::Validation(format!(
                "unsupported atom kind: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    Private,
    Shared,
}

impl Visibility {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Shared => "shared",
        }
    }

    pub fn parse(s: &str) -> Self {
        if s.eq_ignore_ascii_case("shared") {
            Self::Shared
        } else {
            Self::Private
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryAtom {
    pub id: String,
    pub kind: AtomKind,
    pub subject: String,
    pub content: String,
    pub tags: Vec<String>,
    pub confidence: f64,
    pub salience: f64,
    pub decay_exempt: bool,
    pub visibility: Visibility,
    pub valid_from: String,
    pub valid_to: Option<String>,
    pub recorded_at: String,
    pub updated_at: String,
    pub last_referenced_at: Option<String>,
    pub superseded_by: Option<String>,
    pub provenance: Value,
    pub access_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewAtomInput {
    pub id: Option<String>,
    pub kind: AtomKind,
    pub subject: String,
    pub content: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_confidence")]
    pub confidence: f64,
    #[serde(default)]
    pub decay_exempt: bool,
    #[serde(default = "default_visibility")]
    pub visibility: Visibility,
    pub valid_from: Option<String>,
    pub valid_to: Option<String>,
    pub supersedes_id: Option<String>,
    pub supersede_reason: Option<String>,
    #[serde(default)]
    pub provenance: Value,
}

fn default_confidence() -> f64 {
    1.0
}

fn default_visibility() -> Visibility {
    Visibility::Private
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum RetainOutcome {
    Inserted { id: String },
    TouchedDuplicate { id: String },
    Superseded { old_id: String, new_id: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryScene {
    pub id: String,
    pub uri: String,
    pub title: String,
    pub abstract_text: String,
    pub overview_text: String,
    pub atom_ids: Vec<String>,
    pub visibility: Visibility,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphEdge {
    pub source_key: String,
    pub target_type: String,
    pub target_id: String,
    pub relation: String,
    pub weight: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupersessionEntry {
    pub id: i64,
    pub table_name: String,
    pub record_id: String,
    pub new_record_id: Option<String>,
    pub slot_key: Option<String>,
    pub snapshot_json: Value,
    pub superseded_at: String,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct L3Proposal {
    pub id: String,
    pub target_file: String,
    pub diff_summary: String,
    pub proposed_content: String,
    pub rationale: String,
    pub status: String,
    pub created_at: String,
    pub resolved_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphNodeView {
    pub id: String,
    pub label: String,
    pub layer: String,
    pub kind: String,
    pub uri: String,
    pub decay_exempt: bool,
    pub salience: f64,
    pub summary: String,
    #[serde(default)]
    pub superseded: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub superseded_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphSnapshot {
    pub nodes: Vec<GraphNodeView>,
    pub edges: Vec<GraphEdge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryStats {
    pub atoms_active: i64,
    pub atoms_superseded: i64,
    pub scenes: i64,
    pub edges: i64,
    pub supersessions: i64,
    pub l3_pending_proposals: i64,
    pub domain_counts: serde_json::Map<String, Value>,
    pub fts_rows: i64,
    pub messages_l0: i64,
    #[serde(default)]
    pub archived_turns: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchivedTurnInput {
    pub source_format: String,
    pub conversation_title: String,
    pub role: String,
    pub content: String,
    pub turn_timestamp: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PurgeDemoReport {
    pub atoms_removed: usize,
    pub scenes_removed: usize,
    pub archived_turns_removed: usize,
    pub proposals_removed: usize,
    pub supersessions_removed: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainRecordInput {
    pub table: String,
    pub subject: String,
    pub value: String,
    #[serde(default)]
    pub secondary: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

pub const DOMAIN_TABLES: &[&str] = &[
    "media",
    "products",
    "places",
    "preferences",
    "projects",
    "decisions",
    "fables",
    "notes",
];

#[derive(Clone)]
pub struct MemoryStore {
    conn: Arc<Mutex<Connection>>,
}

impl MemoryStore {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = open_memory_db(path)?;
        let store = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        store.ensure_canonical_thread()?;
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = open_in_memory_db()?;
        let store = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        store.ensure_canonical_thread()?;
        Ok(store)
    }

    pub fn with_conn<F, T>(&self, f: F) -> Result<T>
    where
        F: FnOnce(&Connection) -> Result<T>,
    {
        let guard = self
            .conn
            .lock()
            .map_err(|e| NovaError::Validation(format!("SQLite mutex poisoned: {e}")))?;
        f(&guard)
    }

    pub fn with_conn_mut<F, T>(&self, f: F) -> Result<T>
    where
        F: FnOnce(&mut Connection) -> Result<T>,
    {
        let mut guard = self
            .conn
            .lock()
            .map_err(|e| NovaError::Validation(format!("SQLite mutex poisoned: {e}")))?;
        f(&mut guard)
    }

    /// Archives imported external turns into L0 `archived_turns` + `kb_fts` inside one atomic transaction.
    /// Deduplicates by content hash so repeated imports are strictly idempotent.
    pub fn archive_imported_turns(&self, turns: &[ArchivedTurnInput]) -> Result<(usize, usize)> {
        if turns.is_empty() {
            return Ok((0, 0));
        }
        let now = Utc::now().to_rfc3339();
        self.with_conn_mut(|conn| {
            let tx = conn.transaction()?;
            let mut inserted = 0usize;
            let mut skipped = 0usize;
            for turn in turns {
                let clean = turn.content.trim();
                if clean.is_empty() {
                    continue;
                }
                let title = turn.conversation_title.trim();
                let norm_key = format!(
                    "{}\n{}\n{}",
                    turn.source_format,
                    title,
                    clean
                );
                let hash = compute_content_hash(&norm_key);
                let id = format!("arch_{}", &hash[..16]);
                let changed = tx.execute(
                    "INSERT OR IGNORE INTO archived_turns(
                        id, source_format, conversation_title, role, content, content_hash, turn_timestamp, imported_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        id,
                        turn.source_format,
                        title,
                        turn.role,
                        clean,
                        hash,
                        turn.turn_timestamp,
                        now,
                    ],
                )?;
                if changed > 0 {
                    inserted += 1;
                    sync_fts(&tx, "archive", &id, title, clean, &turn.source_format)?;
                } else {
                    skipped += 1;
                }
            }
            tx.commit()?;
            Ok((inserted, skipped))
        })
    }

    /// Removes seeded/sample demo atoms, demo archived turns, demo scenes, and demo L3 proposals
    /// without affecting real user memories or conversations.
    pub fn purge_demo_data(&self) -> Result<PurgeDemoReport> {
        self.with_conn_mut(|conn| {
            let tx = conn.transaction()?;
            let mut rep = PurgeDemoReport::default();

            // 1. Collect all demo atom IDs (seeded showcase or sample import)
            let demo_atom_ids: Vec<String> = {
                let mut stmt = tx.prepare(
                    "SELECT id FROM memory_atoms
                     WHERE json_extract(provenance_json, '$.source') IN ('demo_seed', 'import:sample')",
                )?;
                let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
                rows.flatten().collect()
            };

            for aid in &demo_atom_ids {
                rep.atoms_removed +=
                    tx.execute("DELETE FROM memory_atoms WHERE id = ?1", params![aid])?;
                tx.execute(
                    "DELETE FROM kb_fts WHERE entity_type = 'atom' AND entity_id = ?1",
                    params![aid],
                )?;
                tx.execute(
                    "DELETE FROM memory_edges WHERE (target_type = 'atom' AND target_id = ?1) OR source_key = ?1",
                    params![aid],
                )?;
                rep.supersessions_removed += tx.execute(
                    "DELETE FROM supersession_log WHERE record_id = ?1 OR new_record_id = ?1",
                    params![aid],
                )?;
                if let Ok(rowid) = tx.query_row(
                    "SELECT vec_rowid FROM vec_registry WHERE entity_type = 'atom' AND entity_id = ?1",
                    params![aid],
                    |r| r.get::<_, i64>(0),
                ) {
                    let _ = tx.execute("DELETE FROM memory_vec WHERE rowid = ?1", params![rowid]);
                    let _ = tx.execute("DELETE FROM vec_registry WHERE vec_rowid = ?1", params![rowid]);
                }
            }

            // 2. Remove sample archived turns
            let sample_arch_ids: Vec<String> = {
                let mut stmt = tx.prepare(
                    "SELECT id FROM archived_turns WHERE source_format = 'sample'",
                )?;
                let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
                rows.flatten().collect()
            };
            for arch_id in &sample_arch_ids {
                rep.archived_turns_removed +=
                    tx.execute("DELETE FROM archived_turns WHERE id = ?1", params![arch_id])?;
                tx.execute(
                    "DELETE FROM kb_fts WHERE entity_type = 'archive' AND entity_id = ?1",
                    params![arch_id],
                )?;
            }

            // 3. Clean up scenes whose referenced atoms no longer exist after removing demo atoms
            let demo_set: std::collections::HashSet<&str> =
                demo_atom_ids.iter().map(String::as_str).collect();
            let scenes_to_check: Vec<(String, String)> = {
                let mut stmt = tx.prepare("SELECT id, atom_ids_json FROM memory_scenes")?;
                let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
                rows.flatten().collect()
            };
            for (sid, raw_ids) in scenes_to_check {
                let ids: Vec<String> = serde_json::from_str(&raw_ids).unwrap_or_default();
                let had_demo = ids.iter().any(|id| demo_set.contains(id.as_str()));
                if !had_demo {
                    continue;
                }
                let remaining: Vec<String> = ids
                    .into_iter()
                    .filter(|id| !demo_set.contains(id.as_str()))
                    .collect();
                if remaining.is_empty() {
                    rep.scenes_removed +=
                        tx.execute("DELETE FROM memory_scenes WHERE id = ?1", params![sid])?;
                    tx.execute(
                        "DELETE FROM kb_fts WHERE entity_type = 'scene' AND entity_id = ?1",
                        params![sid],
                    )?;
                    tx.execute(
                        "DELETE FROM memory_edges WHERE (target_type = 'scene' AND target_id = ?1) OR source_key = ?1",
                        params![sid],
                    )?;
                } else {
                    let updated_json = serde_json::to_string(&remaining)?;
                    tx.execute(
                        "UPDATE memory_scenes SET atom_ids_json = ?1 WHERE id = ?2",
                        params![updated_json, sid],
                    )?;
                }
            }

            // 4. Remove the seeded showcase L3 proposal if present
            rep.proposals_removed += tx.execute(
                "DELETE FROM l3_proposals
                 WHERE target_file = 'USER.md'
                   AND diff_summary = 'Add compact dining safety & engineering pointers to core profile'",
                [],
            )?;

            tx.commit()?;
            Ok(rep)
        })
    }

    fn ensure_canonical_thread(&self) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT OR IGNORE INTO threads(id, title, is_canonical, created_at, updated_at)
                 VALUES ('main', 'Main Timeline', 1, ?1, ?1)",
                params![now],
            )?;
            Ok(())
        })
    }

    // ------------------------------------------------------------------------
    // L0 Threads, Messages & LCM DAG Nodes
    // ------------------------------------------------------------------------

    pub fn create_branch_thread(&self, title: &str) -> Result<String> {
        let id = format!("th_{}", &uuid::Uuid::new_v4().simple().to_string()[..10]);
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO threads(id, title, is_canonical, created_at, updated_at)
                 VALUES (?1, ?2, 0, ?3, ?3)",
                params![id, title.trim(), now],
            )?;
            Ok(())
        })?;
        Ok(id)
    }

    pub fn list_threads(&self) -> Result<Vec<Value>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT t.id, t.title, t.is_canonical, t.updated_at,
                        (SELECT COUNT(*) FROM messages m WHERE m.thread_id = t.id) AS msg_count
                 FROM threads t
                 ORDER BY t.is_canonical DESC, t.updated_at DESC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(json!({
                    "id": r.get::<_, String>(0)?,
                    "title": r.get::<_, String>(1)?,
                    "is_canonical": r.get::<_, i64>(2)? != 0,
                    "updated_at": r.get::<_, String>(3)?,
                    "message_count": r.get::<_, i64>(4)?,
                }))
            })?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })
    }

    pub fn rename_thread(&self, thread_id: &str, title: &str) -> Result<bool> {
        let clean = title.trim();
        if clean.is_empty() {
            return Err(NovaError::Validation("thread title cannot be empty".into()));
        }
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            let n = conn.execute(
                "UPDATE threads SET title = ?1, updated_at = ?2 WHERE id = ?3",
                params![clean, now, thread_id],
            )?;
            Ok(n > 0)
        })
    }

    pub fn delete_thread(&self, thread_id: &str) -> Result<bool> {
        if thread_id == "main" {
            return Err(NovaError::Validation(
                "cannot delete canonical main thread".into(),
            ));
        }
        self.with_conn(|conn| {
            let n = conn.execute(
                "DELETE FROM threads WHERE id = ?1 AND is_canonical = 0",
                params![thread_id],
            )?;
            Ok(n > 0)
        })
    }

    pub fn delete_last_assistant_message(&self, thread_id: &str) -> Result<Option<String>> {
        self.with_conn(|conn| {
            let last_asst: Option<String> = conn
                .query_row(
                    "SELECT id FROM messages WHERE thread_id = ?1 AND role = 'assistant' ORDER BY created_at DESC LIMIT 1",
                    params![thread_id],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(id) = &last_asst {
                conn.execute("DELETE FROM messages WHERE id = ?1", params![id])?;
            }
            let last_user: Option<String> = conn
                .query_row(
                    "SELECT content FROM messages WHERE thread_id = ?1 AND role = 'user' ORDER BY created_at DESC LIMIT 1",
                    params![thread_id],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(last_user)
        })
    }

    pub fn append_message(&self, msg: &ChatMessage) -> Result<()> {
        let role = match msg.role {
            Role::System => "system",
            Role::User => "user",
            Role::Assistant => "assistant",
            Role::Tool => "tool",
        };
        let tc_json = serde_json::to_string(&msg.tool_calls)?;
        let att_json = serde_json::to_string(&msg.attachments)?;
        let channel = msg.channel.map(|c| {
            serde_json::to_string(&c)
                .unwrap_or_default()
                .trim_matches('"')
                .to_string()
        });
        let ts = msg.created_at.to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT OR IGNORE INTO threads(id, title, is_canonical, created_at, updated_at)
                 VALUES (?1, ?1, 0, ?2, ?2)",
                params![msg.thread_id, ts],
            )?;
            conn.execute(
                "INSERT INTO messages(id, thread_id, role, content, reasoning_content, tool_calls_json, tool_call_id, channel, attachments_json, model_name, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    msg.id,
                    msg.thread_id,
                    role,
                    msg.content,
                    msg.reasoning_content,
                    tc_json,
                    msg.tool_call_id,
                    channel,
                    att_json,
                    msg.model,
                    ts
                ],
            )?;
            conn.execute(
                "UPDATE threads SET updated_at = ?1 WHERE id = ?2",
                params![ts, msg.thread_id],
            )?;
            Ok(())
        })
    }

    pub fn load_thread_messages(&self, thread_id: &str, limit: usize) -> Result<Vec<ChatMessage>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, thread_id, role, content, reasoning_content, tool_calls_json, tool_call_id, channel, attachments_json, model_name, created_at
                 FROM (
                     SELECT * FROM messages WHERE thread_id = ?1 ORDER BY created_at DESC LIMIT ?2
                 )
                 ORDER BY created_at ASC",
            )?;
            let rows = stmt.query_map(params![thread_id, limit as i64], |r| {
                let role_str: String = r.get(2)?;
                let role = match role_str.as_str() {
                    "system" => Role::System,
                    "assistant" => Role::Assistant,
                    "tool" => Role::Tool,
                    _ => Role::User,
                };
                let tc_raw: String = r.get(5)?;
                let ch_raw: Option<String> = r.get(7)?;
                let att_raw: String = r.get(8)?;
                let model_raw: Option<String> = r.get(9)?;
                let ts_raw: String = r.get(10)?;
                Ok(ChatMessage {
                    id: r.get(0)?,
                    thread_id: r.get(1)?,
                    role,
                    content: r.get(3)?,
                    reasoning_content: r.get(4)?,
                    tool_calls: serde_json::from_str(&tc_raw).unwrap_or_default(),
                    tool_call_id: r.get(6)?,
                    channel: ch_raw.and_then(|s| serde_json::from_str(&format!("\"{s}\"")).ok()),
                    attachments: serde_json::from_str(&att_raw).unwrap_or_default(),
                    model: model_raw,
                    created_at: DateTime::parse_from_rfc3339(&ts_raw)
                        .map(|d| d.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                })
            })?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
    }

    pub fn save_dag_node(&self, node: &ContextDagNode) -> Result<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO context_dag_nodes(
                    id, thread_id, level, parent_ids_json, anchored_constraints_json,
                    summary_text, covered_message_ids_json, token_estimate, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    node.id,
                    node.thread_id,
                    node.level as i64,
                    serde_json::to_string(&node.parent_ids)?,
                    serde_json::to_string(&node.anchored_constraints)?,
                    node.summary_text,
                    serde_json::to_string(&node.covered_message_ids)?,
                    node.token_estimate as i64,
                    node.created_at.to_rfc3339(),
                ],
            )?;
            Ok(())
        })
    }

    pub fn expand_dag_node_messages(&self, node_id: &str) -> Result<Vec<ChatMessage>> {
        self.with_conn(|conn| {
            let raw_ids: Option<String> = conn
                .query_row(
                    "SELECT covered_message_ids_json FROM context_dag_nodes WHERE id = ?1",
                    params![node_id],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(raw_ids) = raw_ids else {
                return Ok(Vec::new());
            };
            let ids: Vec<String> = serde_json::from_str(&raw_ids).unwrap_or_default();
            let mut out = Vec::new();
            for mid in ids {
                if let Some(msg) = conn
                    .query_row(
                        "SELECT id, thread_id, role, content, reasoning_content, tool_calls_json, tool_call_id, channel, created_at
                         FROM messages WHERE id = ?1",
                        params![mid],
                        |r| {
                            let role_str: String = r.get(2)?;
                            let role = match role_str.as_str() {
                                "system" => Role::System,
                                "assistant" => Role::Assistant,
                                "tool" => Role::Tool,
                                _ => Role::User,
                            };
                            let tc_raw: String = r.get(5)?;
                            let ch_raw: Option<String> = r.get(7)?;
                            let ts_raw: String = r.get(8)?;
                            Ok(ChatMessage {
                                id: r.get(0)?,
                                thread_id: r.get(1)?,
                                role,
                                content: r.get(3)?,
                                reasoning_content: r.get(4)?,
                                tool_calls: serde_json::from_str(&tc_raw).unwrap_or_default(),
                                tool_call_id: r.get(6)?,
                                channel: ch_raw
                                    .and_then(|s| serde_json::from_str(&format!("\"{s}\"")).ok()),
                                attachments: Vec::new(),
                                model: None,
                                created_at: DateTime::parse_from_rfc3339(&ts_raw)
                                    .map(|d| d.with_timezone(&Utc))
                                    .unwrap_or_else(|_| Utc::now()),
                            })
                        },
                    )
                    .optional()?
                {
                    out.push(msg);
                }
            }
            Ok(out)
        })
    }

    // ------------------------------------------------------------------------
    // L1 Bi-Temporal Atoms + Three-Stage Retain Gate & Supersession Audit
    // ------------------------------------------------------------------------

    pub fn retain_atom(&self, input: NewAtomInput) -> Result<RetainOutcome> {
        let subject = input.subject.trim().to_string();
        let content = input.content.trim().to_string();
        if subject.is_empty() || content.is_empty() {
            return Err(NovaError::Validation(
                "memory atom requires non-empty subject and content".to_string(),
            ));
        }
        let hash =
            compute_content_hash(&format!("{}:{}:{}", input.kind.as_str(), subject, content));
        let now = Utc::now().to_rfc3339();
        let valid_from = input.valid_from.unwrap_or_else(|| now.clone());
        let tags_json = serde_json::to_string(&dedup_tags(&input.tags))?;
        let prov_json = serde_json::to_string(&input.provenance)?;

        self.with_conn(|conn| {
            // Stage 1: Exact normalized content hash deduplication
            if let Some(existing_id) = conn
                .query_row(
                    "SELECT id FROM memory_atoms WHERE content_hash = ?1 AND superseded_by IS NULL LIMIT 1",
                    params![hash],
                    |r| r.get::<_, String>(0),
                )
                .optional()?
            {
                conn.execute(
                    "UPDATE memory_atoms
                     SET updated_at = ?1, last_referenced_at = ?1, access_count = access_count + 1,
                         salience = MIN(2.0, salience + 0.1)
                     WHERE id = ?2",
                    params![now, existing_id],
                )?;
                return Ok(RetainOutcome::TouchedDuplicate { id: existing_id });
            }

            // Stage 2: Explicit or canonical-slot supersession detection.
            // Constraints are parallel additive safeguards and are NEVER auto-superseded by subject alone;
            // they require an explicit `supersedes_id` to be replaced.
            let target_old_id: Option<String> = if let Some(explicit) = &input.supersedes_id {
                Some(explicit.clone())
            } else if input.kind == AtomKind::Constraint {
                None
            } else {
                conn.query_row(
                    "SELECT id FROM memory_atoms
                     WHERE kind = ?1 AND subject = ?2 AND superseded_by IS NULL
                     ORDER BY recorded_at DESC LIMIT 1",
                    params![input.kind.as_str(), subject],
                    |r| r.get(0),
                )
                .optional()?
            };

            let new_id = input
                .id
                .clone()
                .unwrap_or_else(|| format!("atom_{}", &uuid::Uuid::new_v4().simple().to_string()[..12]));

            conn.execute(
                "INSERT INTO memory_atoms(
                    id, kind, subject, content, content_hash, tags_json,
                    confidence, salience, decay_exempt, visibility,
                    valid_from, valid_to, recorded_at, updated_at, provenance_json
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1.0, ?8, ?9, ?10, ?11, ?12, ?12, ?13)",
                params![
                    new_id,
                    input.kind.as_str(),
                    subject,
                    content,
                    hash,
                    tags_json,
                    input.confidence.clamp(0.0, 1.0),
                    if input.decay_exempt { 1 } else { 0 },
                    input.visibility.as_str(),
                    valid_from,
                    input.valid_to,
                    now,
                    prov_json,
                ],
            )?;

            // Sync FTS5 index
            let tag_str = input.tags.join(" ");
            sync_fts(conn, "atom", &new_id, &subject, &content, &tag_str)?;

            // Auto-wire trigger edges from tags to this atom
            for tag in dedup_tags(&input.tags) {
                if tag.chars().count() >= 2 {
                    let _ = conn.execute(
                        "INSERT INTO memory_edges(source_key, target_type, target_id, relation, weight, created_at, updated_at)
                         VALUES (?1, 'atom', ?2, 'tagged', 0.85, ?3, ?3)
                         ON CONFLICT(source_key, target_type, target_id, relation)
                         DO UPDATE SET updated_at = excluded.updated_at",
                        params![tag, new_id, now],
                    );
                }
            }

            // Stage 3: Bi-temporal non-destructive supersession + audit snapshot
            if let Some(old_id) = target_old_id
                && let Some(old_atom) = fetch_atom_by_id(conn, &old_id)?
            {
                let snapshot = serde_json::to_string(&old_atom)?;
                conn.execute(
                    "UPDATE memory_atoms
                     SET valid_to = ?1, superseded_by = ?2, updated_at = ?1
                     WHERE id = ?3",
                    params![now, new_id, old_id],
                )?;
                conn.execute(
                    "DELETE FROM kb_fts WHERE entity_type = 'atom' AND entity_id = ?1",
                    params![old_id],
                )?;
                conn.execute(
                    "INSERT INTO supersession_log(table_name, record_id, new_record_id, slot_key, snapshot_json, superseded_at, reason)
                     VALUES ('memory_atoms', ?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        old_id,
                        new_id,
                        format!("{}:{}", old_atom.kind.as_str(), old_atom.subject),
                        snapshot,
                        now,
                        input
                            .supersede_reason
                            .unwrap_or_else(|| "canonical slot updated".to_string()),
                    ],
                )?;
                let _ = conn.execute(
                    "INSERT INTO memory_edges(source_key, target_type, target_id, relation, weight, created_at, updated_at)
                     VALUES (?1, 'atom', ?2, 'superseded_by', 0.95, ?3, ?3)
                     ON CONFLICT(source_key, target_type, target_id, relation)
                     DO UPDATE SET updated_at = excluded.updated_at",
                    params![new_id, old_id, now],
                );
                return Ok(RetainOutcome::Superseded { old_id, new_id });
            }

            Ok(RetainOutcome::Inserted { id: new_id })
        })
    }

    pub fn get_atom(&self, id: &str) -> Result<Option<MemoryAtom>> {
        self.with_conn(|conn| fetch_atom_by_id(conn, id))
    }

    pub fn list_active_atoms(
        &self,
        visibility: Option<Visibility>,
        limit: usize,
    ) -> Result<Vec<MemoryAtom>> {
        self.with_conn(|conn| {
            let sql = match visibility {
                Some(_) => {
                    "SELECT id, kind, subject, content, tags_json, confidence, salience, decay_exempt, visibility,
                            valid_from, valid_to, recorded_at, updated_at, last_referenced_at, superseded_by,
                            provenance_json, access_count
                     FROM memory_atoms
                     WHERE superseded_by IS NULL AND visibility = ?1
                     ORDER BY salience DESC, updated_at DESC LIMIT ?2"
                }
                None => {
                    "SELECT id, kind, subject, content, tags_json, confidence, salience, decay_exempt, visibility,
                            valid_from, valid_to, recorded_at, updated_at, last_referenced_at, superseded_by,
                            provenance_json, access_count
                     FROM memory_atoms
                     WHERE superseded_by IS NULL
                     ORDER BY salience DESC, updated_at DESC LIMIT ?1"
                }
            };
            let mut stmt = conn.prepare(sql)?;
            let mut out = Vec::new();
            if let Some(vis) = visibility {
                let rows = stmt.query_map(params![vis.as_str(), limit as i64], row_to_atom)?;
                for r in rows {
                    out.push(r?);
                }
            } else {
                let rows = stmt.query_map(params![limit as i64], row_to_atom)?;
                for r in rows {
                    out.push(r?);
                }
            }
            Ok(out)
        })
    }

    pub fn update_atom(
        &self,
        id: &str,
        subject: &str,
        content: &str,
        tags: &[String],
        decay_exempt: bool,
        visibility: Option<Visibility>,
    ) -> Result<bool> {
        let clean_subject = subject.trim();
        let clean_content = content.trim();
        if clean_subject.is_empty() || clean_content.is_empty() {
            return Err(NovaError::Validation(
                "atom subject and content cannot be empty".into(),
            ));
        }
        let now = Utc::now().to_rfc3339();
        let clean_tags = dedup_tags(tags);
        let tags_json = serde_json::to_string(&clean_tags)?;
        let tags_str = clean_tags.join(" ");
        let hash = compute_content_hash(&format!("{clean_subject}\n{clean_content}"));
        self.with_conn(|conn| {
            let n = if let Some(vis) = visibility {
                conn.execute(
                    "UPDATE memory_atoms
                     SET subject = ?1, content = ?2, content_hash = ?3, tags_json = ?4,
                         decay_exempt = ?5, visibility = ?6, updated_at = ?7
                     WHERE id = ?8",
                    params![
                        clean_subject,
                        clean_content,
                        hash,
                        tags_json,
                        i32::from(decay_exempt),
                        vis.as_str(),
                        now,
                        id,
                    ],
                )?
            } else {
                conn.execute(
                    "UPDATE memory_atoms
                     SET subject = ?1, content = ?2, content_hash = ?3, tags_json = ?4,
                         decay_exempt = ?5, updated_at = ?6
                     WHERE id = ?7",
                    params![
                        clean_subject,
                        clean_content,
                        hash,
                        tags_json,
                        i32::from(decay_exempt),
                        now,
                        id,
                    ],
                )?
            };
            if n > 0 {
                sync_fts(conn, "atom", id, clean_subject, clean_content, &tags_str)?;
                conn.execute(
                    "DELETE FROM memory_edges WHERE target_type = 'atom' AND target_id = ?1 AND relation = 'tagged'",
                    params![id],
                )?;
                for tag in &clean_tags {
                    conn.execute(
                        "INSERT INTO memory_edges(source_key, target_type, target_id, relation, weight, created_at, updated_at)
                         VALUES (?1, 'atom', ?2, 'tagged', 1.0, ?3, ?3)
                         ON CONFLICT(source_key, target_type, target_id, relation)
                         DO UPDATE SET updated_at = excluded.updated_at",
                        params![tag, id, now],
                    )?;
                }
            }
            Ok(n > 0)
        })
    }

    pub fn delete_atom(&self, id: &str) -> Result<bool> {
        self.with_conn(|conn| {
            let n = conn.execute("DELETE FROM memory_atoms WHERE id = ?1", params![id])?;
            if n > 0 {
                conn.execute(
                    "DELETE FROM kb_fts WHERE entity_type = 'atom' AND entity_id = ?1",
                    params![id],
                )?;
                conn.execute(
                    "DELETE FROM memory_edges WHERE (target_type = 'atom' AND target_id = ?1) OR source_key = ?1",
                    params![id],
                )?;
                if let Ok(rowid) = conn.query_row(
                    "SELECT vec_rowid FROM vec_registry WHERE entity_type = 'atom' AND entity_id = ?1",
                    params![id],
                    |r| r.get::<_, i64>(0),
                ) {
                    let _ = conn.execute("DELETE FROM memory_vec WHERE rowid = ?1", params![rowid]);
                    let _ = conn.execute(
                        "DELETE FROM vec_registry WHERE vec_rowid = ?1",
                        params![rowid],
                    );
                }
            }
            Ok(n > 0)
        })
    }

    pub fn upsert_embedding(
        &self,
        entity_type: &str,
        entity_id: &str,
        model_name: &str,
        vector: &[f32],
    ) -> Result<()> {
        if vector.is_empty() {
            return Ok(());
        }
        let bytes = f32_slice_to_le_bytes(vector);
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            ensure_vec_table(conn, vector.len())?;
            conn.execute(
                "INSERT INTO vec_registry(entity_type, entity_id, model_name, dimensions, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(entity_type, entity_id)
                 DO UPDATE SET model_name = excluded.model_name, dimensions = excluded.dimensions, updated_at = excluded.updated_at",
                params![entity_type, entity_id, model_name, vector.len() as i64, now],
            )?;
            let rowid: i64 = conn.query_row(
                "SELECT vec_rowid FROM vec_registry WHERE entity_type = ?1 AND entity_id = ?2",
                params![entity_type, entity_id],
                |r| r.get(0),
            )?;
            conn.execute("DELETE FROM memory_vec WHERE rowid = ?1", params![rowid])?;
            conn.execute(
                "INSERT INTO memory_vec(rowid, embedding) VALUES (?1, ?2)",
                params![rowid, bytes],
            )?;
            Ok(())
        })
    }

    // ------------------------------------------------------------------------
    // L2 Living MemScenes & Graph Edges
    // ------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_scene(
        &self,
        uri: &str,
        title: &str,
        abstract_text: &str,
        overview_text: &str,
        atom_ids: &[String],
        trigger_terms: &[String],
        visibility: Visibility,
    ) -> Result<String> {
        let now = Utc::now().to_rfc3339();
        let scene_id = format!("scene_{}", short_hash(uri));
        let atoms_json = serde_json::to_string(atom_ids)?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO memory_scenes(id, uri, title, abstract_text, overview_text, atom_ids_json, visibility, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(uri) DO UPDATE SET
                    title = excluded.title,
                    abstract_text = excluded.abstract_text,
                    overview_text = excluded.overview_text,
                    atom_ids_json = excluded.atom_ids_json,
                    visibility = excluded.visibility,
                    updated_at = excluded.updated_at",
                params![
                    scene_id,
                    uri,
                    title,
                    abstract_text,
                    overview_text,
                    atoms_json,
                    visibility.as_str(),
                    now,
                ],
            )?;
            let actual_id: String = conn.query_row(
                "SELECT id FROM memory_scenes WHERE uri = ?1",
                params![uri],
                |r| r.get(0),
            )?;
            let trigger_str = trigger_terms.join(" ");
            sync_fts(
                conn,
                "scene",
                &actual_id,
                title,
                &format!("{abstract_text}\n{overview_text}"),
                &trigger_str,
            )?;
            for term in dedup_tags(trigger_terms) {
                conn.execute(
                    "INSERT INTO memory_edges(source_key, target_type, target_id, relation, weight, created_at, updated_at)
                     VALUES (?1, 'scene', ?2, 'triggers', 1.25, ?3, ?3)
                     ON CONFLICT(source_key, target_type, target_id, relation)
                     DO UPDATE SET weight = excluded.weight, updated_at = excluded.updated_at",
                    params![term, actual_id, now],
                )?;
            }
            for aid in atom_ids {
                conn.execute(
                    "INSERT INTO memory_edges(source_key, target_type, target_id, relation, weight, created_at, updated_at)
                     VALUES (?1, 'atom', ?2, 'synthesizes', 1.0, ?3, ?3)
                     ON CONFLICT(source_key, target_type, target_id, relation)
                     DO UPDATE SET updated_at = excluded.updated_at",
                    params![actual_id, aid, now],
                )?;
            }
            Ok(actual_id)
        })
    }

    pub fn list_scenes(&self, visibility: Option<Visibility>) -> Result<Vec<MemoryScene>> {
        self.with_conn(|conn| {
            let mut out = Vec::new();
            if let Some(vis) = visibility {
                let mut stmt = conn.prepare(
                    "SELECT id, uri, title, abstract_text, overview_text, atom_ids_json, visibility, updated_at
                     FROM memory_scenes WHERE visibility = ?1 ORDER BY updated_at DESC",
                )?;
                let rows = stmt.query_map(params![vis.as_str()], row_to_scene)?;
                for r in rows {
                    out.push(r?);
                }
            } else {
                let mut stmt = conn.prepare(
                    "SELECT id, uri, title, abstract_text, overview_text, atom_ids_json, visibility, updated_at
                     FROM memory_scenes ORDER BY updated_at DESC",
                )?;
                let rows = stmt.query_map([], row_to_scene)?;
                for r in rows {
                    out.push(r?);
                }
            }
            Ok(out)
        })
    }

    pub fn get_scene_by_uri(&self, uri: &str) -> Result<Option<MemoryScene>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT id, uri, title, abstract_text, overview_text, atom_ids_json, visibility, updated_at
                 FROM memory_scenes WHERE uri = ?1",
                params![uri],
                row_to_scene,
            )
            .optional()
            .map_err(Into::into)
        })
    }

    pub fn add_edge(&self, edge: &GraphEdge) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO memory_edges(source_key, target_type, target_id, relation, weight, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
                 ON CONFLICT(source_key, target_type, target_id, relation)
                 DO UPDATE SET weight = excluded.weight, updated_at = excluded.updated_at",
                params![
                    edge.source_key,
                    edge.target_type,
                    edge.target_id,
                    edge.relation,
                    edge.weight,
                    now
                ],
            )?;
            Ok(())
        })
    }

    // ------------------------------------------------------------------------
    // Structured Domain Tables (life_index superset: fables, products, notes...)
    // ------------------------------------------------------------------------

    pub fn remember_fable(
        &self,
        date: &str,
        concept: &str,
        domain: &str,
        summary: Option<&str>,
        source_file: Option<&str>,
        tags: &[String],
    ) -> Result<i64> {
        let now = Utc::now().to_rfc3339();
        let tags_json = serde_json::to_string(&dedup_tags(tags))?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO fables(date, concept, domain, source_file, summary, tags, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
                 ON CONFLICT(date, concept) DO UPDATE SET
                    domain = excluded.domain,
                    source_file = COALESCE(excluded.source_file, fables.source_file),
                    summary = COALESCE(excluded.summary, fables.summary),
                    tags = excluded.tags,
                    updated_at = excluded.updated_at",
                params![date, concept, domain, source_file, summary, tags_json, now],
            )?;
            let id: i64 = conn.query_row(
                "SELECT id FROM fables WHERE date = ?1 AND concept = ?2",
                params![date, concept],
                |r| r.get(0),
            )?;
            sync_fts(
                conn,
                "fables",
                &id.to_string(),
                concept,
                &format!("{domain} {}", summary.unwrap_or("")),
                &tags.join(" "),
            )?;
            Ok(id)
        })
    }

    pub fn check_fable_duplicate(&self, concept_query: &str) -> Result<Vec<Value>> {
        let pat = format!("%{}%", concept_query.trim());
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, date, concept, domain, summary FROM fables
                 WHERE concept LIKE ?1 OR summary LIKE ?1 OR tags LIKE ?1
                 ORDER BY date DESC LIMIT 20",
            )?;
            let rows = stmt.query_map(params![pat], |r| {
                Ok(json!({
                    "id": r.get::<_, i64>(0)?,
                    "date": r.get::<_, String>(1)?,
                    "concept": r.get::<_, String>(2)?,
                    "domain": r.get::<_, String>(3)?,
                    "summary": r.get::<_, Option<String>>(4)?,
                }))
            })?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })
    }

    pub fn upsert_domain_record(&self, input: &DomainRecordInput) -> Result<i64> {
        let now = Utc::now().to_rfc3339();
        let tags_json = serde_json::to_string(&dedup_tags(&input.tags))?;
        let tag_str = input.tags.join(" ");
        self.with_conn(|conn| match input.table.as_str() {
            "fables" => {
                let date = input
                    .secondary
                    .clone()
                    .unwrap_or_else(|| Utc::now().format("%Y-%m-%d").to_string());
                let domain = input.status.as_deref().unwrap_or("general");
                conn.execute(
                    "INSERT INTO fables(date, concept, domain, summary, tags, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
                     ON CONFLICT(date, concept) DO UPDATE SET
                        domain = excluded.domain, summary = excluded.summary, tags = excluded.tags, updated_at = excluded.updated_at",
                    params![date, input.subject, domain, input.value, tags_json, now],
                )?;
                let id: i64 = conn.query_row(
                    "SELECT id FROM fables WHERE date = ?1 AND concept = ?2",
                    params![date, input.subject],
                    |r| r.get(0),
                )?;
                sync_fts(conn, "fables", &id.to_string(), &input.subject, &input.value, &tag_str)?;
                Ok(id)
            }
            "products" => {
                let cat = input.secondary.as_deref().unwrap_or("general");
                let status = input.status.as_deref().unwrap_or("considering");
                conn.execute(
                    "INSERT INTO products(item, category, status, reason, notes, tags, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
                     ON CONFLICT(item, category) DO UPDATE SET
                        status = excluded.status, reason = excluded.reason, notes = excluded.notes, tags = excluded.tags, updated_at = excluded.updated_at",
                    params![input.subject, cat, status, input.value, input.notes, tags_json, now],
                )?;
                let id: i64 = conn.query_row(
                    "SELECT id FROM products WHERE item = ?1 AND category = ?2",
                    params![input.subject, cat],
                    |r| r.get(0),
                )?;
                sync_fts(
                    conn,
                    "products",
                    &id.to_string(),
                    &input.subject,
                    &format!("{cat} {status} {} {}", input.value, input.notes.as_deref().unwrap_or("")),
                    &tag_str,
                )?;
                Ok(id)
            }
            "preferences" => {
                conn.execute(
                    "INSERT INTO preferences(key, value, evidence, tags, last_seen, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?5)
                     ON CONFLICT(key) DO UPDATE SET
                        value = excluded.value, evidence = COALESCE(excluded.evidence, preferences.evidence),
                        tags = excluded.tags, last_seen = excluded.last_seen, updated_at = excluded.updated_at",
                    params![input.subject, input.value, input.notes, tags_json, now],
                )?;
                let id: i64 = conn.query_row(
                    "SELECT id FROM preferences WHERE key = ?1",
                    params![input.subject],
                    |r| r.get(0),
                )?;
                sync_fts(conn, "preferences", &id.to_string(), &input.subject, &input.value, &tag_str)?;
                Ok(id)
            }
            "notes" => {
                let cat = input.secondary.as_deref().unwrap_or("knowledge");
                conn.execute(
                    "INSERT INTO notes(category, title, content, tags, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?5)
                     ON CONFLICT(category, title) DO UPDATE SET
                        content = excluded.content, tags = excluded.tags, updated_at = excluded.updated_at",
                    params![cat, input.subject, input.value, tags_json, now],
                )?;
                let id: i64 = conn.query_row(
                    "SELECT id FROM notes WHERE category = ?1 AND title = ?2",
                    params![cat, input.subject],
                    |r| r.get(0),
                )?;
                sync_fts(conn, "notes", &id.to_string(), &input.subject, &input.value, &tag_str)?;
                Ok(id)
            }
            "projects" => {
                let status = input.status.as_deref().unwrap_or("active");
                conn.execute(
                    "INSERT INTO projects(name, status, summary, repo_or_path, notes, tags, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
                     ON CONFLICT(name) DO UPDATE SET
                        status = excluded.status, summary = excluded.summary,
                        repo_or_path = COALESCE(excluded.repo_or_path, projects.repo_or_path),
                        notes = COALESCE(excluded.notes, projects.notes), tags = excluded.tags, updated_at = excluded.updated_at",
                    params![input.subject, status, input.value, input.secondary, input.notes, tags_json, now],
                )?;
                let id: i64 = conn.query_row(
                    "SELECT id FROM projects WHERE name = ?1",
                    params![input.subject],
                    |r| r.get(0),
                )?;
                sync_fts(conn, "projects", &id.to_string(), &input.subject, &input.value, &tag_str)?;
                Ok(id)
            }
            "decisions" => {
                let decided_at = input
                    .secondary
                    .clone()
                    .unwrap_or_else(|| Utc::now().format("%Y-%m-%d").to_string());
                conn.execute(
                    "INSERT INTO decisions(topic, choice, rationale, decided_at, tags, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
                     ON CONFLICT(topic, decided_at) DO UPDATE SET
                        choice = excluded.choice, rationale = excluded.rationale, tags = excluded.tags, updated_at = excluded.updated_at",
                    params![input.subject, input.value, input.notes, decided_at, tags_json, now],
                )?;
                let id: i64 = conn.query_row(
                    "SELECT id FROM decisions WHERE topic = ?1 AND decided_at = ?2",
                    params![input.subject, decided_at],
                    |r| r.get(0),
                )?;
                sync_fts(conn, "decisions", &id.to_string(), &input.subject, &input.value, &tag_str)?;
                Ok(id)
            }
            "media" => {
                let kind = input.secondary.as_deref().unwrap_or("movie");
                let status = input.status.as_deref().unwrap_or("seen");
                conn.execute(
                    "INSERT INTO media(kind, canonical_title, status, user_notes, tags, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
                     ON CONFLICT(kind, canonical_title) DO UPDATE SET
                        status = excluded.status, user_notes = excluded.user_notes, tags = excluded.tags, updated_at = excluded.updated_at",
                    params![kind, input.subject, status, input.value, tags_json, now],
                )?;
                let id: i64 = conn.query_row(
                    "SELECT id FROM media WHERE kind = ?1 AND canonical_title = ?2",
                    params![kind, input.subject],
                    |r| r.get(0),
                )?;
                sync_fts(conn, "media", &id.to_string(), &input.subject, &input.value, &tag_str)?;
                Ok(id)
            }
            "places" => {
                let loc = input.secondary.as_deref().unwrap_or("");
                conn.execute(
                    "INSERT INTO places(name, location, verdict, notes, tags, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
                     ON CONFLICT(name, location) DO UPDATE SET
                        verdict = excluded.verdict, notes = excluded.notes, tags = excluded.tags, updated_at = excluded.updated_at",
                    params![input.subject, loc, input.value, input.notes, tags_json, now],
                )?;
                let id: i64 = conn.query_row(
                    "SELECT id FROM places WHERE name = ?1 AND location = ?2",
                    params![input.subject, loc],
                    |r| r.get(0),
                )?;
                sync_fts(conn, "places", &id.to_string(), &input.subject, &input.value, &tag_str)?;
                Ok(id)
            }
            other => Err(NovaError::Validation(format!(
                "unsupported domain table: {other}"
            ))),
        })
    }

    // ------------------------------------------------------------------------
    // Audit Trail, L3 Proposals & Inspectable Brain Graph Snapshot
    // ------------------------------------------------------------------------

    pub fn list_supersessions(&self, limit: usize) -> Result<Vec<SupersessionEntry>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, table_name, record_id, new_record_id, slot_key, snapshot_json, superseded_at, reason
                 FROM supersession_log ORDER BY id DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![limit as i64], |r| {
                let snap_raw: String = r.get(5)?;
                Ok(SupersessionEntry {
                    id: r.get(0)?,
                    table_name: r.get(1)?,
                    record_id: r.get(2)?,
                    new_record_id: r.get(3)?,
                    slot_key: r.get(4)?,
                    snapshot_json: serde_json::from_str(&snap_raw).unwrap_or(Value::Null),
                    superseded_at: r.get(6)?,
                    reason: r.get(7)?,
                })
            })?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })
    }

    pub fn create_l3_proposal(
        &self,
        target_file: &str,
        diff_summary: &str,
        proposed_content: &str,
        rationale: &str,
    ) -> Result<String> {
        let id = format!("prop_{}", &uuid::Uuid::new_v4().simple().to_string()[..10]);
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO l3_proposals(id, target_file, diff_summary, proposed_content, rationale, status, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 'pending', ?6)",
                params![id, target_file, diff_summary, proposed_content, rationale, now],
            )?;
            Ok(())
        })?;
        Ok(id)
    }

    pub fn list_l3_proposals(&self, only_pending: bool) -> Result<Vec<L3Proposal>> {
        self.with_conn(|conn| {
            let sql = if only_pending {
                "SELECT id, target_file, diff_summary, proposed_content, rationale, status, created_at, resolved_at
                 FROM l3_proposals WHERE status = 'pending' ORDER BY created_at DESC"
            } else {
                "SELECT id, target_file, diff_summary, proposed_content, rationale, status, created_at, resolved_at
                 FROM l3_proposals ORDER BY created_at DESC LIMIT 50"
            };
            let mut stmt = conn.prepare(sql)?;
            let rows = stmt.query_map([], |r| {
                Ok(L3Proposal {
                    id: r.get(0)?,
                    target_file: r.get(1)?,
                    diff_summary: r.get(2)?,
                    proposed_content: r.get(3)?,
                    rationale: r.get(4)?,
                    status: r.get(5)?,
                    created_at: r.get(6)?,
                    resolved_at: r.get(7)?,
                })
            })?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })
    }

    pub fn resolve_l3_proposal(&self, id: &str, approve: bool) -> Result<Option<L3Proposal>> {
        let status = if approve { "approved" } else { "rejected" };
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE l3_proposals SET status = ?1, resolved_at = ?2 WHERE id = ?3 AND status = 'pending'",
                params![status, now, id],
            )?;
            if changed == 0 {
                return Ok(None);
            }
            conn.query_row(
                "SELECT id, target_file, diff_summary, proposed_content, rationale, status, created_at, resolved_at
                 FROM l3_proposals WHERE id = ?1",
                params![id],
                |r| {
                    Ok(L3Proposal {
                        id: r.get(0)?,
                        target_file: r.get(1)?,
                        diff_summary: r.get(2)?,
                        proposed_content: r.get(3)?,
                        rationale: r.get(4)?,
                        status: r.get(5)?,
                        created_at: r.get(6)?,
                        resolved_at: r.get(7)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
        })
    }

    pub fn graph_snapshot(&self, limit: usize) -> Result<GraphSnapshot> {
        let scenes = self.list_scenes(None)?;
        let atoms = self.list_active_atoms(None, limit)?;
        let mut nodes = Vec::new();
        for s in &scenes {
            nodes.push(GraphNodeView {
                id: s.id.clone(),
                label: s.title.clone(),
                layer: "L2".to_string(),
                kind: "scene".to_string(),
                uri: s.uri.clone(),
                decay_exempt: false,
                salience: 1.5,
                summary: s.abstract_text.clone(),
                superseded: false,
                superseded_by: None,
            });
        }
        let active_ids: std::collections::HashSet<&str> =
            atoms.iter().map(|a| a.id.as_str()).collect();
        for a in &atoms {
            nodes.push(GraphNodeView {
                id: a.id.clone(),
                label: a.subject.clone(),
                layer: "L1".to_string(),
                kind: a.kind.as_str().to_string(),
                uri: format!("nova://atoms/{}", a.id),
                decay_exempt: a.decay_exempt,
                salience: a.salience,
                summary: a.content.chars().take(160).collect(),
                superseded: false,
                superseded_by: None,
            });
        }

        let superseded_atoms = self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, kind, subject, content, tags_json, confidence, salience, decay_exempt, visibility,
                        valid_from, valid_to, recorded_at, updated_at, last_referenced_at, superseded_by,
                        provenance_json, access_count
                 FROM memory_atoms
                 WHERE superseded_by IS NOT NULL
                 ORDER BY updated_at DESC LIMIT 8",
            )?;
            let rows = stmt.query_map([], row_to_atom)?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })?;

        let mut extra_edges = Vec::new();
        for old in superseded_atoms {
            if let Some(ref replacement) = old.superseded_by
                && active_ids.contains(replacement.as_str())
            {
                nodes.push(GraphNodeView {
                    id: old.id.clone(),
                    label: old.subject.clone(),
                    layer: "L1".to_string(),
                    kind: old.kind.as_str().to_string(),
                    uri: format!("nova://atoms/{}", old.id),
                    decay_exempt: old.decay_exempt,
                    salience: 0.45,
                    summary: old.content.chars().take(160).collect(),
                    superseded: true,
                    superseded_by: Some(replacement.clone()),
                });
                extra_edges.push(GraphEdge {
                    source_key: replacement.clone(),
                    target_type: "atom".to_string(),
                    target_id: old.id,
                    relation: "superseded_by".to_string(),
                    weight: 0.95,
                });
            }
        }

        let mut edges = self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT source_key, target_type, target_id, relation, weight
                 FROM memory_edges ORDER BY weight DESC LIMIT 300",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(GraphEdge {
                    source_key: r.get(0)?,
                    target_type: r.get(1)?,
                    target_id: r.get(2)?,
                    relation: r.get(3)?,
                    weight: r.get(4)?,
                })
            })?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })?;
        for ee in extra_edges {
            if !edges.iter().any(|e| {
                e.relation == "superseded_by"
                    && e.source_key == ee.source_key
                    && e.target_id == ee.target_id
            }) {
                edges.push(ee);
            }
        }

        Ok(GraphSnapshot { nodes, edges })
    }

    pub fn stats(&self) -> Result<MemoryStats> {
        self.with_conn(|conn| {
            let atoms_active: i64 = conn.query_row(
                "SELECT COUNT(*) FROM memory_atoms WHERE superseded_by IS NULL",
                [],
                |r| r.get(0),
            )?;
            let atoms_superseded: i64 = conn.query_row(
                "SELECT COUNT(*) FROM memory_atoms WHERE superseded_by IS NOT NULL",
                [],
                |r| r.get(0),
            )?;
            let scenes: i64 =
                conn.query_row("SELECT COUNT(*) FROM memory_scenes", [], |r| r.get(0))?;
            let edges: i64 =
                conn.query_row("SELECT COUNT(*) FROM memory_edges", [], |r| r.get(0))?;
            let supersessions: i64 =
                conn.query_row("SELECT COUNT(*) FROM supersession_log", [], |r| r.get(0))?;
            let l3_pending_proposals: i64 = conn.query_row(
                "SELECT COUNT(*) FROM l3_proposals WHERE status = 'pending'",
                [],
                |r| r.get(0),
            )?;
            let fts_rows: i64 = conn.query_row("SELECT COUNT(*) FROM kb_fts", [], |r| r.get(0))?;
            let messages_l0: i64 =
                conn.query_row("SELECT COUNT(*) FROM messages", [], |r| r.get(0))?;
            let archived_turns: i64 =
                conn.query_row("SELECT COUNT(*) FROM archived_turns", [], |r| r.get(0))?;
            let mut domain_counts = serde_json::Map::new();
            for tbl in DOMAIN_TABLES {
                let cnt: i64 =
                    conn.query_row(&format!("SELECT COUNT(*) FROM {tbl}"), [], |r| r.get(0))?;
                domain_counts.insert((*tbl).to_string(), json!(cnt));
            }
            Ok(MemoryStats {
                atoms_active,
                atoms_superseded,
                scenes,
                edges,
                supersessions,
                l3_pending_proposals,
                domain_counts,
                fts_rows,
                messages_l0,
                archived_turns,
            })
        })
    }
}

pub fn sync_fts(
    conn: &Connection,
    entity_type: &str,
    entity_id: &str,
    title: &str,
    body: &str,
    tags: &str,
) -> Result<()> {
    conn.execute(
        "DELETE FROM kb_fts WHERE entity_type = ?1 AND entity_id = ?2",
        params![entity_type, entity_id],
    )?;
    conn.execute(
        "INSERT INTO kb_fts(entity_type, entity_id, title, body, tags) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![entity_type, entity_id, title, body, tags],
    )?;
    Ok(())
}

pub fn compute_content_hash(normalized: &str) -> String {
    let mut h = Sha256::new();
    h.update(normalized.trim().to_lowercase().as_bytes());
    hex::encode(h.finalize())
}

fn short_hash(s: &str) -> String {
    compute_content_hash(s)[..12].to_string()
}

fn dedup_tags(tags: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for t in tags {
        let clean = t.trim();
        if !clean.is_empty() && !out.iter().any(|x: &String| x.eq_ignore_ascii_case(clean)) {
            out.push(clean.to_string());
        }
    }
    out
}

pub(crate) fn row_to_atom(r: &rusqlite::Row<'_>) -> rusqlite::Result<MemoryAtom> {
    let kind_str: String = r.get(1)?;
    let tags_raw: String = r.get(4)?;
    let vis_str: String = r.get(8)?;
    let prov_raw: String = r.get(15)?;
    Ok(MemoryAtom {
        id: r.get(0)?,
        kind: AtomKind::parse(&kind_str).unwrap_or(AtomKind::Fact),
        subject: r.get(2)?,
        content: r.get(3)?,
        tags: serde_json::from_str(&tags_raw).unwrap_or_default(),
        confidence: r.get(5)?,
        salience: r.get(6)?,
        decay_exempt: r.get::<_, i64>(7)? != 0,
        visibility: Visibility::parse(&vis_str),
        valid_from: r.get(9)?,
        valid_to: r.get(10)?,
        recorded_at: r.get(11)?,
        updated_at: r.get(12)?,
        last_referenced_at: r.get(13)?,
        superseded_by: r.get(14)?,
        provenance: serde_json::from_str(&prov_raw).unwrap_or(Value::Null),
        access_count: r.get(16)?,
    })
}

pub(crate) fn fetch_atom_by_id(conn: &Connection, id: &str) -> Result<Option<MemoryAtom>> {
    conn.query_row(
        "SELECT id, kind, subject, content, tags_json, confidence, salience, decay_exempt, visibility,
                valid_from, valid_to, recorded_at, updated_at, last_referenced_at, superseded_by,
                provenance_json, access_count
         FROM memory_atoms WHERE id = ?1",
        params![id],
        row_to_atom,
    )
    .optional()
    .map_err(Into::into)
}

pub(crate) fn row_to_scene(r: &rusqlite::Row<'_>) -> rusqlite::Result<MemoryScene> {
    let atoms_raw: String = r.get(5)?;
    let vis_str: String = r.get(6)?;
    Ok(MemoryScene {
        id: r.get(0)?,
        uri: r.get(1)?,
        title: r.get(2)?,
        abstract_text: r.get(3)?,
        overview_text: r.get(4)?,
        atom_ids: serde_json::from_str(&atoms_raw).unwrap_or_default(),
        visibility: Visibility::parse(&vis_str),
        updated_at: r.get(7)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bi_temporal_supersession_logs_snapshot_and_retires_old_fts() {
        let store = MemoryStore::open_in_memory().unwrap();
        let r1 = store
            .retain_atom(NewAtomInput {
                id: Some("a_old".to_string()),
                kind: AtomKind::Preference,
                subject: "季度运动计划".to_string(),
                content: "Q2 每周慢跑 3 公里".to_string(),
                tags: vec!["运动".to_string()],
                confidence: 0.9,
                decay_exempt: false,
                visibility: Visibility::Private,
                valid_from: None,
                valid_to: None,
                supersedes_id: None,
                supersede_reason: None,
                provenance: json!({"source": "test"}),
            })
            .unwrap();
        assert_eq!(
            r1,
            RetainOutcome::Inserted {
                id: "a_old".to_string()
            }
        );

        let dup = store
            .retain_atom(NewAtomInput {
                id: None,
                kind: AtomKind::Preference,
                subject: "季度运动计划".to_string(),
                content: "Q2 每周慢跑 3 公里".to_string(),
                tags: vec!["运动".to_string()],
                confidence: 0.9,
                decay_exempt: false,
                visibility: Visibility::Private,
                valid_from: None,
                valid_to: None,
                supersedes_id: None,
                supersede_reason: None,
                provenance: json!({}),
            })
            .unwrap();
        assert_eq!(
            dup,
            RetainOutcome::TouchedDuplicate {
                id: "a_old".to_string()
            }
        );

        let sup = store
            .retain_atom(NewAtomInput {
                id: Some("a_new".to_string()),
                kind: AtomKind::Preference,
                subject: "季度运动计划".to_string(),
                content: "Q4 每周 5 公里间歇跑".to_string(),
                tags: vec!["运动".to_string(), "跑步".to_string()],
                confidence: 1.0,
                decay_exempt: false,
                visibility: Visibility::Private,
                valid_from: None,
                valid_to: None,
                supersedes_id: None,
                supersede_reason: Some("升级训练量".to_string()),
                provenance: json!({"source": "test"}),
            })
            .unwrap();
        assert_eq!(
            sup,
            RetainOutcome::Superseded {
                old_id: "a_old".to_string(),
                new_id: "a_new".to_string()
            }
        );

        let old = store.get_atom("a_old").unwrap().unwrap();
        assert_eq!(old.superseded_by.as_deref(), Some("a_new"));
        assert!(old.valid_to.is_some());

        let logs = store.list_supersessions(10).unwrap();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].record_id, "a_old");
        assert_eq!(logs[0].new_record_id.as_deref(), Some("a_new"));
    }
}
