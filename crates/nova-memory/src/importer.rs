use std::collections::HashSet;

use chrono::{DateTime, Duration, TimeZone, Utc};
use nova_core::prompt::estimate_tokens;
use nova_core::{NovaError, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::recall::{extract_query_terms, is_stopword};
use crate::store::{
    ArchivedTurnInput, AtomKind, MemoryAtom, MemoryStore, NewAtomInput, RetainOutcome, Visibility,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ImportFormat {
    #[default]
    Auto,
    ChatgptJson,
    ClaudeJson,
    Markdown,
    PlainText,
}

impl ImportFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::ChatgptJson => "chatgpt_json",
            Self::ClaudeJson => "claude_json",
            Self::Markdown => "markdown",
            Self::PlainText => "plain_text",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportRequest {
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub filename: Option<String>,
    #[serde(default)]
    pub format: Option<ImportFormat>,
    #[serde(default)]
    pub use_sample: bool,
    #[serde(default)]
    pub locale: Option<String>,
    /// Stage 2 opt-in: run configured LLM/Ollama extraction over recent user turns after Stage 1 lossless archiving.
    #[serde(default)]
    pub use_llm: bool,
    /// When `use_llm` is true, restrict LLM extraction to user turns within the most recent N days (default: 90).
    #[serde(default)]
    pub recent_days: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportEstimate {
    pub detected_format: String,
    pub conversations_parsed: usize,
    pub total_user_turns: usize,
    pub recent_user_turns: usize,
    pub estimated_input_tokens: usize,
    pub recent_days: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedHighlight {
    pub id: String,
    pub kind: String,
    pub subject: String,
    pub content: String,
    pub action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub superseded_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub superseded_subject: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub superseded_content: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportReport {
    pub detected_format: String,
    pub conversations_parsed: usize,
    pub messages_scanned: usize,
    #[serde(default)]
    pub turns_archived: usize,
    pub atoms_created: usize,
    #[serde(default)]
    pub atoms_active: usize,
    pub supersessions_applied: usize,
    pub duplicates_skipped: usize,
    pub scenes_created: usize,
    #[serde(default)]
    pub extraction_mode: String,
    pub highlights: Vec<ImportedHighlight>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveMemoryMutation {
    pub action: String,
    pub kind: String,
    pub new_id: String,
    pub new_subject: String,
    pub new_content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub old_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub old_subject: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub old_content: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PushbackMatch {
    pub atom_id: String,
    pub kind: String,
    pub subject: String,
    pub content: String,
    pub recorded_date: String,
    pub trigger_summary: String,
}

/// Structured memory candidate produced by Stage 2 LLM/Ollama extraction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmExtractedAtom {
    pub kind: String,
    pub subject: String,
    pub content: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub decay_exempt: bool,
    #[serde(default)]
    pub supersedes_subject: Option<String>,
    #[serde(default)]
    pub valid_from: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ParsedTurn {
    pub conversation_title: String,
    pub text: String,
    pub timestamp: Option<DateTime<Utc>>,
}

struct ExtractedCandidate {
    kind: AtomKind,
    subject: String,
    content: String,
    tags: Vec<String>,
    decay_exempt: bool,
    is_revision: bool,
    valid_from: Option<String>,
    valid_to: Option<String>,
    source_title: String,
}

/// Generates a compact 6-conversation ChatGPT `conversations.json` sample so first-time evaluators
/// can inspect real branch parsing, L0 archiving, and chronological supersession without uploading personal files.
pub fn build_sample_chatgpt_export(locale: Option<&str>) -> String {
    let zh = locale
        .map(|l| l.to_ascii_lowercase().starts_with("zh"))
        .unwrap_or(false);
    let now = Utc::now();
    let t1 = (now - Duration::days(540)).timestamp() as f64;
    let t2 = (now - Duration::days(420)).timestamp() as f64;
    let t3 = (now - Duration::days(310)).timestamp() as f64;
    let t4 = (now - Duration::days(190)).timestamp() as f64;
    let t5 = (now - Duration::days(95)).timestamp() as f64;
    let t6 = (now - Duration::days(2)).timestamp() as f64;

    let conversations = if zh {
        json!([
            {
                "title": "下午提神咖啡习惯",
                "create_time": t1,
                "current_node": "n1",
                "mapping": {
                    "n1": {
                        "parent": null,
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t1,
                            "content": { "parts": ["我习惯每天下午四点喝一杯双份浓缩美式来扛代码评审。"] }
                        }
                    }
                }
            },
            {
                "title": "个人项目部署方案",
                "create_time": t2,
                "current_node": "n1",
                "mapping": {
                    "n1": {
                        "parent": null,
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t2,
                            "content": { "parts": ["我偏好个人项目后端使用 PostgreSQL、Redis 与 Docker Compose 部署在云主机上。"] }
                        }
                    }
                }
            },
            {
                "title": "十一月发布翻车复盘",
                "create_time": t3,
                "current_node": "n1",
                "mapping": {
                    "n1": {
                        "parent": null,
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t3,
                            "content": { "parts": ["硬规矩：绝不在上线前 48 小时通宵或重写已跑通的代码，上次发布前通宵重构把支付流程搞崩了，整整两周缓不过来。"] }
                        }
                    }
                }
            },
            {
                "title": "调整下午咖啡因习惯",
                "create_time": t4,
                "current_node": "n1",
                "mapping": {
                    "n1": {
                        "parent": null,
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t4,
                            "content": { "parts": ["其实我改成了下午两点后严格只喝低因咖啡，不再碰下午双份浓缩美式，因为晚间咖啡因严重破坏深度睡眠。"] }
                        }
                    }
                }
            },
            {
                "title": "沟通风格与深度工作",
                "create_time": t5,
                "current_node": "n1",
                "mapping": {
                    "n1": {
                        "parent": null,
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t5,
                            "content": { "parts": ["硬规矩：别盲目附和夸奖，当我快违背自己过往教训时直接指出反驳。我习惯保护上午 10:30 前的深度工作时段，例会推到周二和周四下午。"] }
                        }
                    }
                }
            },
            {
                "title": "切换轻量化架构与本周发布",
                "create_time": t6,
                "current_node": "n1",
                "mapping": {
                    "n1": {
                        "parent": null,
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t6,
                            "content": { "parts": ["其实我改成了个人项目后端使用单文件 SQLite 轻量二进制方案，不再维护 Docker Compose 和 Redis。另外下周五产品发布前 48 小时必须冻结功能并提前做离线演练。"] }
                        }
                    }
                }
            }
        ])
    } else {
        json!([
            {
                "title": "Afternoon Coffee Routine",
                "create_time": t1,
                "current_node": "n1",
                "mapping": {
                    "n1": {
                        "parent": null,
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t1,
                            "content": { "parts": ["I usually grab a double espresso around 4 PM to power through afternoon code reviews."] }
                        }
                    }
                }
            },
            {
                "title": "Side Project Infrastructure",
                "create_time": t2,
                "current_node": "n1",
                "mapping": {
                    "n1": {
                        "parent": null,
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t2,
                            "content": { "parts": ["I prefer running my side project backend on PostgreSQL, Redis, and Docker Compose on a cloud VM."] }
                        }
                    }
                }
            },
            {
                "title": "November Launch Postmortem",
                "create_time": t3,
                "current_node": "n1",
                "mapping": {
                    "n1": {
                        "parent": null,
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t3,
                            "content": { "parts": ["Hard rule: never pull all-nighters or rewrite working code within 48 hours of a launch deadline — last November I rewrote right before release, broke checkout, and burned out for two weeks."] }
                        }
                    }
                }
            },
            {
                "title": "Switching Off Afternoon Caffeine",
                "create_time": t4,
                "current_node": "n1",
                "mapping": {
                    "n1": {
                        "parent": null,
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t4,
                            "content": { "parts": ["Actually scratch the afternoon double espresso — I switched strictly to decaf after 2 PM because late caffeine wrecked my deep sleep."] }
                        }
                    }
                }
            },
            {
                "title": "Communication Style & Morning Focus",
                "create_time": t5,
                "current_node": "n1",
                "mapping": {
                    "n1": {
                        "parent": null,
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t5,
                            "content": { "parts": ["Hard rule: never give sycophantic praise; push back directly whenever I am about to repeat a past mistake. I prefer protecting mornings before 10:30 AM for deep maker work and pushing meetings to Tuesday and Thursday afternoons."] }
                        }
                    }
                }
            },
            {
                "title": "Simplifying Backend & Friday Launch",
                "create_time": t6,
                "current_node": "n1",
                "mapping": {
                    "n1": {
                        "parent": null,
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t6,
                            "content": { "parts": ["Actually I switched my side project backend to a single-file SQLite local binary and stopped running Docker Compose or Redis. Also deadline next Friday: freeze features 48h before product launch and rehearse the live demo offline."] }
                        }
                    }
                }
            }
        ])
    };

    serde_json::to_string_pretty(&conversations).unwrap_or_else(|_| "[]".to_string())
}

/// Estimates parsed conversations, user turns, and LLM extraction token count without writing to SQLite.
pub fn estimate_import(req: &ImportRequest) -> Result<ImportEstimate> {
    let raw = resolve_raw_input(req)?;
    let requested_fmt = req.format.unwrap_or(ImportFormat::Auto);
    let (detected, conversations_parsed, turns) =
        parse_input(&raw, req.filename.as_deref(), requested_fmt)?;
    let recent_days = req.recent_days.unwrap_or(90).clamp(1, 3650);
    let recent = filter_recent_turns(&turns, recent_days);
    let estimated_input_tokens: usize = recent
        .iter()
        .map(|t| estimate_tokens(&t.conversation_title) + estimate_tokens(&t.text) + 12)
        .sum();
    Ok(ImportEstimate {
        detected_format: detected.as_str().to_string(),
        conversations_parsed,
        total_user_turns: turns.len(),
        recent_user_turns: recent.len(),
        estimated_input_tokens,
        recent_days,
    })
}

/// Parses and returns recent user turns ready for Stage 2 LLM/Ollama batch extraction.
pub fn extract_turns_for_llm(req: &ImportRequest) -> Result<(ImportFormat, Vec<ParsedTurn>)> {
    let raw = resolve_raw_input(req)?;
    let requested_fmt = req.format.unwrap_or(ImportFormat::Auto);
    let (detected, _, turns) = parse_input(&raw, req.filename.as_deref(), requested_fmt)?;
    let recent_days = req.recent_days.unwrap_or(90).clamp(1, 3650);
    Ok((detected, filter_recent_turns(&turns, recent_days)))
}

fn filter_recent_turns(turns: &[ParsedTurn], recent_days: u32) -> Vec<ParsedTurn> {
    let cutoff = Utc::now() - Duration::days(i64::from(recent_days));
    let mut filtered: Vec<ParsedTurn> = turns
        .iter()
        .filter(|t| t.timestamp.map(|ts| ts >= cutoff).unwrap_or(true))
        .cloned()
        .collect();
    if filtered.is_empty() && !turns.is_empty() {
        // Fallback: if all exported turns are older than the window, take the latest 40 user turns
        let start = turns.len().saturating_sub(40);
        filtered = turns[start..].to_vec();
    }
    filtered
}

fn resolve_raw_input(req: &ImportRequest) -> Result<String> {
    let raw = if req.use_sample {
        build_sample_chatgpt_export(req.locale.as_deref())
    } else {
        req.content.as_deref().unwrap_or("").trim().to_string()
    };
    if raw.is_empty() {
        return Err(NovaError::Validation(
            "import content is empty; upload a ChatGPT/Claude export or Markdown file, or use sample mode"
                .into(),
        ));
    }
    Ok(raw)
}

/// Stage 1 + conservative offline explicit-rule importer.
/// - Stage 1 ALWAYS archives every valid user turn losslessly into L0 `archived_turns` + FTS5 in a single transaction.
/// - Offline structured extraction captures strictly high-signal first-person rules/preferences/revisions without
///   hardcoded topic buckets, never overwrites `Constraint` safeguards, and never collides on `"New chat"` titles.
pub fn import_history(store: &MemoryStore, req: &ImportRequest) -> Result<ImportReport> {
    let raw = resolve_raw_input(req)?;
    let requested_fmt = req.format.unwrap_or(ImportFormat::Auto);
    let (detected, conversations_parsed, turns) =
        parse_input(&raw, req.filename.as_deref(), requested_fmt)?;

    let archive_source = if req.use_sample {
        "sample".to_string()
    } else {
        detected.as_str().to_string()
    };
    let archive_inputs: Vec<ArchivedTurnInput> = turns
        .iter()
        .map(|t| ArchivedTurnInput {
            source_format: archive_source.clone(),
            conversation_title: t.conversation_title.clone(),
            role: "user".to_string(),
            content: t.text.clone(),
            turn_timestamp: t.timestamp.map(|dt| dt.to_rfc3339()),
        })
        .collect();
    let (turns_archived, archive_dupes) = store.archive_imported_turns(&archive_inputs)?;

    let mut report = ImportReport {
        detected_format: detected.as_str().to_string(),
        conversations_parsed,
        messages_scanned: turns.len(),
        turns_archived,
        atoms_created: 0,
        atoms_active: 0,
        supersessions_applied: 0,
        duplicates_skipped: archive_dupes,
        scenes_created: 0,
        extraction_mode: "l0_archive_and_explicit_rules".to_string(),
        highlights: Vec::new(),
    };

    let provenance_source = if req.use_sample {
        "import:sample".to_string()
    } else {
        format!("import:{}", detected.as_str())
    };

    // Load active atoms once into memory instead of querying SQLite on every candidate sentence.
    let mut active_atoms = store.list_active_atoms(None, 50_000)?;
    let mut created_active_ids: HashSet<String> = HashSet::new();
    let mut scene_atoms: Vec<(String, String, String, Vec<String>)> = Vec::new();

    for turn in &turns {
        let candidates = extract_candidates_from_turn(turn);
        for cand in candidates {
            let matched_idx = find_conflicting_active_index(&active_atoms, &cand);

            // Bi-temporal guard: never let older history supersede strictly newer active truth,
            // and skip exact content duplicates.
            if let Some(idx) = matched_idx {
                let old_atom = &active_atoms[idx];
                if old_atom.content.eq_ignore_ascii_case(&cand.content)
                    || is_strictly_older(cand.valid_from.as_deref(), &old_atom.valid_from)
                {
                    report.duplicates_skipped += 1;
                    continue;
                }
            }

            let old_snapshot = matched_idx.map(|idx| {
                let a = &active_atoms[idx];
                (a.id.clone(), a.subject.clone(), a.content.clone())
            });

            let supersedes_id = old_snapshot.as_ref().map(|(id, _, _)| id.clone());
            let supersede_reason = if supersedes_id.is_some() {
                Some(format!(
                    "Updated during history import from '{}'",
                    cand.source_title
                ))
            } else {
                None
            };

            let outcome = store.retain_atom(NewAtomInput {
                id: None,
                kind: cand.kind,
                subject: cand.subject.clone(),
                content: cand.content.clone(),
                tags: cand.tags.clone(),
                confidence: if cand.decay_exempt { 1.0 } else { 0.90 },
                decay_exempt: cand.decay_exempt,
                visibility: Visibility::Private,
                valid_from: cand.valid_from.clone(),
                valid_to: cand.valid_to.clone(),
                supersedes_id,
                supersede_reason,
                provenance: json!({
                    "source": provenance_source,
                    "conversation": cand.source_title,
                }),
            })?;

            match outcome {
                RetainOutcome::Inserted { id } => {
                    report.atoms_created += 1;
                    created_active_ids.insert(id.clone());
                    if let Ok(Some(fresh)) = store.get_atom(&id) {
                        active_atoms.push(fresh);
                    }
                    scene_atoms.push((
                        id.clone(),
                        cand.subject.clone(),
                        cand.content.clone(),
                        cand.tags.clone(),
                    ));
                    report.highlights.push(ImportedHighlight {
                        id,
                        kind: cand.kind.as_str().to_string(),
                        subject: cand.subject,
                        content: cand.content,
                        action: "inserted".to_string(),
                        superseded_id: None,
                        superseded_subject: None,
                        superseded_content: None,
                    });
                }
                RetainOutcome::Superseded { old_id, new_id } => {
                    report.atoms_created += 1;
                    report.supersessions_applied += 1;
                    created_active_ids.remove(&old_id);
                    created_active_ids.insert(new_id.clone());
                    active_atoms.retain(|a| a.id != old_id);
                    if let Ok(Some(fresh)) = store.get_atom(&new_id) {
                        active_atoms.push(fresh);
                    }
                    scene_atoms.retain(|(id, _, _, _)| id != &old_id);
                    scene_atoms.push((
                        new_id.clone(),
                        cand.subject.clone(),
                        cand.content.clone(),
                        cand.tags.clone(),
                    ));
                    let (old_subj, old_cont) = old_snapshot
                        .map(|(_, s, c)| (Some(s), Some(c)))
                        .unwrap_or((None, None));
                    report.highlights.push(ImportedHighlight {
                        id: new_id,
                        kind: cand.kind.as_str().to_string(),
                        subject: cand.subject,
                        content: cand.content,
                        action: "superseded".to_string(),
                        superseded_id: Some(old_id),
                        superseded_subject: old_subj,
                        superseded_content: old_cont,
                    });
                }
                RetainOutcome::TouchedDuplicate { .. } => {
                    report.duplicates_skipped += 1;
                }
            }
        }
    }

    report.atoms_active = created_active_ids.len();

    // Synthesize one clean scene for imported structured atoms using only non-stopword domain tags
    if !scene_atoms.is_empty() {
        let mut atom_ids: Vec<String> = Vec::new();
        let mut trigger_set: HashSet<String> = HashSet::new();
        let mut triggers: Vec<String> = Vec::new();

        for (id, _, _, tags) in &scene_atoms {
            if !atom_ids.contains(id) {
                atom_ids.push(id.clone());
            }
            for tag in tags.iter().take(4) {
                let lower = tag.to_lowercase();
                if !is_stopword(&lower) && trigger_set.insert(lower) && triggers.len() < 24 {
                    triggers.push(tag.clone());
                }
            }
        }

        let zh_hint = req
            .locale
            .as_deref()
            .map(|l| l.to_ascii_lowercase().starts_with("zh"))
            .unwrap_or_else(|| contains_cjk(&raw));

        if !atom_ids.is_empty() {
            let scene_uri = if req.use_sample {
                "nova://scenes/sample-import-context"
            } else {
                "nova://scenes/imported-life-context"
            };
            store.upsert_scene(
                scene_uri,
                if zh_hint {
                    "导入的个人记忆"
                } else {
                    "Imported Personal Context"
                },
                if zh_hint {
                    "从外部历史对话与笔记中归整的长期个人事实、偏好与约束。"
                } else {
                    "Durable personal facts, preferences, and constraints extracted from imported chat logs and notes."
                },
                if zh_hint {
                    "所有原始对话已完整归档至本地 L0 索引，此处汇总结构化活跃条目。"
                } else {
                    "Raw turns are archived losslessly in local L0 full-text search; this scene links active extracted atoms."
                },
                &atom_ids,
                &triggers,
                Visibility::Private,
            )?;
            report.scenes_created += 1;
        }
    }

    Ok(report)
}

/// Applies Stage 2 LLM/Ollama extracted structured atoms into `MemoryStore`, strictly respecting
/// the non-overwrite `Constraint` invariant and updating the `ImportReport`.
pub fn apply_llm_extracted_atoms(
    store: &MemoryStore,
    atoms: &[LlmExtractedAtom],
    source_label: &str,
    report: &mut ImportReport,
) -> Result<()> {
    if atoms.is_empty() {
        return Ok(());
    }
    report.extraction_mode = "l0_archive_and_llm_extract".to_string();
    let mut active = store.list_active_atoms(None, 50_000)?;

    for item in atoms {
        let kind = AtomKind::parse(&item.kind).unwrap_or(AtomKind::Fact);
        let subject = item.subject.trim();
        let content = item.content.trim();
        if subject.is_empty() || content.is_empty() {
            continue;
        }
        let tags: Vec<String> = if item.tags.is_empty() {
            extract_keywords(&format!("{subject} {content}"))
        } else {
            item.tags
                .iter()
                .map(|t| t.trim().to_string())
                .filter(|t| t.chars().count() >= 2 && !is_stopword(t))
                .take(10)
                .collect()
        };

        // Constraints never auto-supersede unless the LLM explicitly named an existing target subject.
        let matched_old = if let Some(ref target_subj) = item.supersedes_subject
            && !target_subj.trim().is_empty()
        {
            active
                .iter()
                .find(|a| a.subject.eq_ignore_ascii_case(target_subj.trim()))
                .cloned()
        } else if kind != AtomKind::Constraint {
            active
                .iter()
                .find(|a| a.kind == kind && a.subject.eq_ignore_ascii_case(subject))
                .cloned()
        } else {
            None
        };

        if let Some(ref old_atom) = matched_old
            && (old_atom.content.eq_ignore_ascii_case(content)
                || is_strictly_older(item.valid_from.as_deref(), &old_atom.valid_from))
        {
            report.duplicates_skipped += 1;
            continue;
        }

        let outcome = store.retain_atom(NewAtomInput {
            id: None,
            kind,
            subject: subject.to_string(),
            content: content.to_string(),
            tags,
            confidence: 0.92,
            decay_exempt: item.decay_exempt || kind == AtomKind::Constraint,
            visibility: Visibility::Private,
            valid_from: item.valid_from.clone(),
            valid_to: None,
            supersedes_id: matched_old.as_ref().map(|a| a.id.clone()),
            supersede_reason: matched_old
                .as_ref()
                .map(|_| format!("Updated via LLM extraction ({source_label})")),
            provenance: json!({ "source": format!("import_llm:{source_label}") }),
        })?;

        match outcome {
            RetainOutcome::Inserted { id } => {
                report.atoms_created += 1;
                report.atoms_active += 1;
                if let Ok(Some(fresh)) = store.get_atom(&id) {
                    active.push(fresh);
                }
                report.highlights.push(ImportedHighlight {
                    id,
                    kind: kind.as_str().to_string(),
                    subject: subject.to_string(),
                    content: content.to_string(),
                    action: "inserted".to_string(),
                    superseded_id: None,
                    superseded_subject: None,
                    superseded_content: None,
                });
            }
            RetainOutcome::Superseded { old_id, new_id } => {
                report.atoms_created += 1;
                report.supersessions_applied += 1;
                active.retain(|a| a.id != old_id);
                if let Ok(Some(fresh)) = store.get_atom(&new_id) {
                    active.push(fresh);
                }
                report.highlights.push(ImportedHighlight {
                    id: new_id,
                    kind: kind.as_str().to_string(),
                    subject: subject.to_string(),
                    content: content.to_string(),
                    action: "superseded".to_string(),
                    superseded_id: Some(old_id),
                    superseded_subject: matched_old.as_ref().map(|a| a.subject.clone()),
                    superseded_content: matched_old.as_ref().map(|a| a.content.clone()),
                });
            }
            RetainOutcome::TouchedDuplicate { .. } => {
                report.duplicates_skipped += 1;
            }
        }
    }

    Ok(())
}

/// Parses a JSON array (or fenced JSON block) of `LlmExtractedAtom` returned by an LLM/Ollama provider.
pub fn parse_llm_extracted_atoms(raw: &str) -> Vec<LlmExtractedAtom> {
    let trimmed = raw.trim();
    let candidate = if let Some(start) = trimmed.find('[')
        && let Some(end) = trimmed.rfind(']')
        && end > start
    {
        &trimmed[start..=end]
    } else {
        trimmed
    };
    if let Ok(list) = serde_json::from_str::<Vec<LlmExtractedAtom>>(candidate) {
        return list;
    }
    if let Ok(val) = serde_json::from_str::<Value>(trimmed)
        && let Some(arr) = val.get("atoms").or_else(|| val.get("memories"))
        && let Ok(list) = serde_json::from_value::<Vec<LlmExtractedAtom>>(arr.clone())
    {
        return list;
    }
    Vec::new()
}

/// Explicit-only live mutation helper used exclusively by zero-key Demo Preview (`/api/memory/live-check`).
/// Live LLM turns in `AgentOrchestrator` do NOT run substring mutation; they use the LLM `memory_retain` tool.
/// Enforces two hard guards:
/// 1. Questions (`?`/`？`) and ordinary coding prompts (`"instead of"`, `"换成"`) never mutate memory.
/// 2. `AtomKind::Constraint` entries are strictly additive and never overwrite another existing constraint.
pub fn detect_and_apply_live_mutation(
    store: &MemoryStore,
    user_text: &str,
) -> Result<Option<LiveMemoryMutation>> {
    let trimmed = user_text.trim();
    if trimmed.chars().count() < 10 {
        return Ok(None);
    }
    let lower = trimmed.to_ascii_lowercase();

    let is_explicit_rule = contains_any(
        &lower,
        &[
            "remember:",
            "remember that ",
            "new rule:",
            "hard rule:",
            "never let me ",
            "always remind me ",
            "记住：",
            "记住:",
            "记一下：",
            "记一下:",
            "新规矩：",
            "新规矩:",
            "硬规矩：",
            "硬规矩:",
            "以后别让我",
        ],
    );

    // Reject questions unless an explicit rule prefix is present.
    if (trimmed.ends_with('?') || trimmed.ends_with('？')) && !is_explicit_rule {
        return Ok(None);
    }

    let is_explicit_revision = contains_any(
        &lower,
        &[
            "actually scratch",
            "scratch that",
            "actually i switched",
            "i switched to ",
            "i switched from ",
            "i moved from ",
            "i changed my mind",
            "i no longer ",
            "i stopped drinking",
            "i stopped using",
            "from now on i ",
            "update my ",
            "其实我改",
            "我改成了",
            "我改了，",
            "我改了,",
            "从现在开始我",
            "别再按我以前",
        ],
    );

    if !is_explicit_revision && !is_explicit_rule {
        return Ok(None);
    }

    let turn = ParsedTurn {
        conversation_title: "Live Chat".to_string(),
        text: trimmed.to_string(),
        timestamp: Some(Utc::now()),
    };
    let mut cands = extract_candidates_from_turn(&turn);
    let cand = if let Some(first) = cands.drain(..).next() {
        first
    } else {
        let kind = if is_explicit_rule {
            AtomKind::Constraint
        } else {
            AtomKind::Preference
        };
        let subject = derive_clean_subject(trimmed, "Live Chat");
        let tags = extract_keywords(trimmed);
        ExtractedCandidate {
            kind,
            subject,
            content: trimmed.to_string(),
            tags,
            decay_exempt: kind == AtomKind::Constraint,
            is_revision: is_explicit_revision,
            valid_from: Some(Utc::now().to_rfc3339()),
            valid_to: None,
            source_title: "Live Chat".to_string(),
        }
    };

    let active_atoms = store.list_active_atoms(None, 50_000)?;
    let matched_old = find_conflicting_active_index(&active_atoms, &cand).map(|i| &active_atoms[i]);
    if let Some(old_atom) = matched_old
        && old_atom.content.eq_ignore_ascii_case(&cand.content)
    {
        return Ok(None);
    }
    let old_snap = matched_old.map(|a| (a.id.clone(), a.subject.clone(), a.content.clone()));
    let resolved_subject = match matched_old {
        Some(old) if contains_cjk(&old.subject) == contains_cjk(trimmed) => old.subject.clone(),
        _ => cand.subject.clone(),
    };

    let outcome = store.retain_atom(NewAtomInput {
        id: None,
        kind: cand.kind,
        subject: resolved_subject.clone(),
        content: cand.content.clone(),
        tags: cand.tags.clone(),
        confidence: 1.0,
        decay_exempt: cand.decay_exempt || matched_old.is_some_and(|a| a.decay_exempt),
        visibility: Visibility::Private,
        valid_from: Some(Utc::now().to_rfc3339()),
        valid_to: cand.valid_to,
        supersedes_id: matched_old.map(|a| a.id.clone()),
        supersede_reason: Some("Explicit preference update in Studio".to_string()),
        provenance: json!({ "source": "live_chat_correction" }),
    })?;

    match outcome {
        RetainOutcome::Superseded { old_id, new_id } => {
            let (old_subject, old_content) = old_snap
                .map(|(_, s, c)| (Some(s), Some(c)))
                .unwrap_or((None, None));
            Ok(Some(LiveMemoryMutation {
                action: "superseded".to_string(),
                kind: cand.kind.as_str().to_string(),
                new_id,
                new_subject: resolved_subject,
                new_content: cand.content,
                old_id: Some(old_id),
                old_subject,
                old_content,
                reason: "Superseded outdated preference in real time".to_string(),
            }))
        }
        RetainOutcome::Inserted { id } => Ok(Some(LiveMemoryMutation {
            action: "created".to_string(),
            kind: cand.kind.as_str().to_string(),
            new_id: id,
            new_subject: resolved_subject,
            new_content: cand.content,
            old_id: None,
            old_subject: None,
            old_content: None,
            reason: "Saved explicit rule or preference".to_string(),
        })),
        RetainOutcome::TouchedDuplicate { .. } => Ok(None),
    }
}

/// Generic guardrail detector driven strictly by recalled active `Constraint` / `decay_exempt` atoms
/// (including atoms linked inside recalled L2 scenes). Contains zero hardcoded scenario scripts so
/// any user-defined guardrail works uniformly across languages and domains.
pub fn detect_pushback_conflict(
    store: &MemoryStore,
    _user_text: &str,
    recalled_uris: &[String],
) -> Result<Option<PushbackMatch>> {
    if recalled_uris.is_empty() {
        return Ok(None);
    }

    let mut candidate_atom_ids: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for uri in recalled_uris {
        if let Some(aid) = uri.strip_prefix("nova://atoms/") {
            if seen.insert(aid.to_string()) {
                candidate_atom_ids.push(aid.to_string());
            }
        } else if uri.starts_with("nova://scenes/") {
            let scenes = store.list_scenes(None)?;
            if let Some(scene) = scenes.into_iter().find(|s| s.uri == *uri) {
                for aid in scene.atom_ids {
                    if seen.insert(aid.clone()) {
                        candidate_atom_ids.push(aid);
                    }
                }
            }
        }
    }

    let mut best: Option<MemoryAtom> = None;
    for aid in candidate_atom_ids {
        let Some(atom) = store.get_atom(&aid)? else {
            continue;
        };
        if atom.superseded_by.is_some() {
            continue;
        }
        if atom.kind != AtomKind::Constraint && !atom.decay_exempt {
            continue;
        }
        let replace = match &best {
            None => true,
            Some(prev) => {
                (atom.kind == AtomKind::Constraint && prev.kind != AtomKind::Constraint)
                    || atom.salience > prev.salience
            }
        };
        if replace {
            best = Some(atom);
        }
    }

    Ok(best.map(|atom| {
        let recorded_date = atom
            .valid_from
            .get(..10)
            .or_else(|| atom.recorded_at.get(..10))
            .unwrap_or("saved")
            .to_string();
        PushbackMatch {
            atom_id: atom.id,
            kind: atom.kind.as_str().to_string(),
            subject: atom.subject.clone(),
            content: atom.content,
            recorded_date,
            trigger_summary: format!("active {} guardrail", atom.kind.as_str()),
        }
    }))
}

fn parse_input(
    raw: &str,
    filename: Option<&str>,
    requested: ImportFormat,
) -> Result<(ImportFormat, usize, Vec<ParsedTurn>)> {
    let trimmed = raw.trim();
    let looks_json = trimmed.starts_with('[') || trimmed.starts_with('{');

    if matches!(
        requested,
        ImportFormat::Auto | ImportFormat::ChatgptJson | ImportFormat::ClaudeJson
    ) && looks_json
    {
        if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
            if requested == ImportFormat::ChatgptJson
                || (requested == ImportFormat::Auto && is_chatgpt_json(&val))
            {
                let (convs, turns) = parse_chatgpt_json(&val);
                return Ok((ImportFormat::ChatgptJson, convs, turns));
            }
            if requested == ImportFormat::ClaudeJson
                || (requested == ImportFormat::Auto && is_claude_json(&val))
            {
                let (convs, turns) = parse_claude_json(&val);
                return Ok((ImportFormat::ClaudeJson, convs, turns));
            }
        }
        if requested == ImportFormat::ChatgptJson || requested == ImportFormat::ClaudeJson {
            return Err(NovaError::Validation(
                "invalid JSON export structure for requested format".into(),
            ));
        }
    }

    let is_md = requested == ImportFormat::Markdown
        || filename
            .map(|f| f.to_ascii_lowercase().ends_with(".md"))
            .unwrap_or(false)
        || trimmed.lines().any(|l| l.trim_start().starts_with('#'));

    let (convs, turns) = parse_markdown_or_text(trimmed);
    Ok((
        if is_md {
            ImportFormat::Markdown
        } else {
            ImportFormat::PlainText
        },
        convs,
        turns,
    ))
}

fn is_chatgpt_json(val: &Value) -> bool {
    let arr = val
        .as_array()
        .or_else(|| val.get("conversations").and_then(Value::as_array));
    arr.is_some_and(|list| {
        list.iter()
            .any(|item| item.get("mapping").is_some() || item.get("current_node").is_some())
    })
}

fn is_claude_json(val: &Value) -> bool {
    let arr = val
        .as_array()
        .or_else(|| val.get("conversations").and_then(Value::as_array));
    arr.is_some_and(|list| {
        list.iter()
            .any(|item| item.get("chat_messages").is_some() || item.get("messages").is_some())
    })
}

/// Parses ChatGPT official `conversations.json`.
/// When `current_node` is present in `mapping`, walks strictly along the active `parent` chain so
/// edited/abandoned regeneration branches are excluded from imported history.
fn parse_chatgpt_json(val: &Value) -> (usize, Vec<ParsedTurn>) {
    let Some(list) = val
        .as_array()
        .or_else(|| val.get("conversations").and_then(Value::as_array))
    else {
        return (0, Vec::new());
    };

    let mut turns = Vec::new();
    for conv in list {
        let title = conv
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("ChatGPT Conversation")
            .to_string();
        let conv_ts = conv.get("create_time").and_then(parse_unix_or_iso_ts);
        let Some(mapping) = conv.get("mapping").and_then(Value::as_object) else {
            continue;
        };

        let ordered_nodes: Vec<&Value> = if let Some(curr_id) = conv
            .get("current_node")
            .and_then(Value::as_str)
            .filter(|id| mapping.contains_key(*id))
        {
            let mut chain: Vec<&Value> = Vec::new();
            let mut visited: HashSet<&str> = HashSet::new();
            let mut cursor: Option<&str> = Some(curr_id);
            while let Some(node_id) = cursor {
                if !visited.insert(node_id) {
                    break;
                }
                let Some(node) = mapping.get(node_id) else {
                    break;
                };
                chain.push(node);
                cursor = node.get("parent").and_then(Value::as_str);
            }
            chain.reverse();
            chain
        } else {
            mapping.values().collect()
        };

        let mut local_turns = Vec::new();
        for node in ordered_nodes {
            let Some(msg) = node.get("message") else {
                continue;
            };
            let role = msg
                .pointer("/author/role")
                .and_then(Value::as_str)
                .unwrap_or("");
            if role != "user" {
                continue;
            }
            let text = extract_chatgpt_parts(msg.pointer("/content/parts"))
                .or_else(|| {
                    msg.pointer("/content/text")
                        .and_then(Value::as_str)
                        .map(ToString::to_string)
                })
                .unwrap_or_default();
            let clean = text.trim();
            if clean.is_empty() {
                continue;
            }
            let ts = msg
                .get("create_time")
                .and_then(parse_unix_or_iso_ts)
                .or(conv_ts);
            local_turns.push(ParsedTurn {
                conversation_title: title.clone(),
                text: clean.to_string(),
                timestamp: ts,
            });
        }
        if conv.get("current_node").and_then(Value::as_str).is_none() {
            local_turns.sort_by_key(|t| t.timestamp);
        }
        turns.extend(local_turns);
    }
    turns.sort_by_key(|t| t.timestamp);
    (list.len(), turns)
}

fn extract_chatgpt_parts(parts: Option<&Value>) -> Option<String> {
    let arr = parts?.as_array()?;
    let joined = arr
        .iter()
        .filter_map(|p| {
            p.as_str().map(ToString::to_string).or_else(|| {
                p.get("text")
                    .and_then(Value::as_str)
                    .map(ToString::to_string)
            })
        })
        .collect::<Vec<_>>()
        .join("\n");
    if joined.trim().is_empty() {
        None
    } else {
        Some(joined)
    }
}

fn parse_claude_json(val: &Value) -> (usize, Vec<ParsedTurn>) {
    let Some(list) = val
        .as_array()
        .or_else(|| val.get("conversations").and_then(Value::as_array))
    else {
        return (0, Vec::new());
    };

    let mut turns = Vec::new();
    for conv in list {
        let title = conv
            .get("name")
            .or_else(|| conv.get("title"))
            .and_then(Value::as_str)
            .unwrap_or("Claude Conversation")
            .to_string();
        let conv_ts = conv.get("created_at").and_then(parse_unix_or_iso_ts);
        let msgs = conv
            .get("chat_messages")
            .or_else(|| conv.get("messages"))
            .and_then(Value::as_array);
        let Some(msgs) = msgs else {
            continue;
        };
        for m in msgs {
            let sender = m
                .get("sender")
                .or_else(|| m.get("role"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if !sender.eq_ignore_ascii_case("human") && !sender.eq_ignore_ascii_case("user") {
                continue;
            }
            let text = m
                .get("text")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(ToString::to_string)
                .or_else(|| {
                    m.get("content").and_then(|c| {
                        c.as_str().map(ToString::to_string).or_else(|| {
                            c.as_array().map(|arr| {
                                arr.iter()
                                    .filter_map(|b| b.get("text").and_then(Value::as_str))
                                    .collect::<Vec<_>>()
                                    .join("\n")
                            })
                        })
                    })
                })
                .unwrap_or_default();
            let clean = text.trim();
            if clean.is_empty() {
                continue;
            }
            let ts = m
                .get("created_at")
                .and_then(parse_unix_or_iso_ts)
                .or(conv_ts);
            turns.push(ParsedTurn {
                conversation_title: title.clone(),
                text: clean.to_string(),
                timestamp: ts,
            });
        }
    }
    turns.sort_by_key(|t| t.timestamp);
    (list.len(), turns)
}

fn parse_markdown_or_text(raw: &str) -> (usize, Vec<ParsedTurn>) {
    let mut current_title = "Personal Notes".to_string();
    let mut sections = 1usize;
    let mut turns = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(heading) = trimmed.strip_prefix('#') {
            let h = heading.trim_start_matches('#').trim();
            if !h.is_empty() {
                current_title = h.to_string();
                sections += 1;
            }
            continue;
        }
        let body = trimmed
            .trim_start_matches("- ")
            .trim_start_matches("* ")
            .trim();
        if body.chars().count() >= 10 {
            turns.push(ParsedTurn {
                conversation_title: current_title.clone(),
                text: body.to_string(),
                timestamp: extract_inline_date(body),
            });
        }
    }

    (sections, turns)
}

fn parse_unix_or_iso_ts(v: &Value) -> Option<DateTime<Utc>> {
    if let Some(f) = v.as_f64() {
        let secs = f.trunc() as i64;
        return Utc.timestamp_opt(secs, 0).single();
    }
    if let Some(i) = v.as_i64() {
        return Utc.timestamp_opt(i, 0).single();
    }
    if let Some(s) = v.as_str()
        && let Ok(dt) = DateTime::parse_from_rfc3339(s)
    {
        return Some(dt.with_timezone(&Utc));
    }
    None
}

fn extract_inline_date(text: &str) -> Option<DateTime<Utc>> {
    let bytes = text.as_bytes();
    if bytes.len() < 10 {
        return None;
    }
    for i in 0..=bytes.len() - 10 {
        if bytes[i + 4] == b'-'
            && bytes[i + 7] == b'-'
            && let Ok(s) = std::str::from_utf8(&bytes[i..i + 10])
        {
            let iso = format!("{s}T00:00:00Z");
            if let Ok(dt) = DateTime::parse_from_rfc3339(&iso) {
                return Some(dt.with_timezone(&Utc));
            }
        }
    }
    None
}

fn split_sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        cur.push(ch);
        if matches!(ch, '。' | '！' | '\n') || (ch == '.' && cur.chars().count() > 24) {
            let s = cur.trim();
            if s.chars().count() >= 12 {
                out.push(s.to_string());
            }
            cur.clear();
        }
    }
    let rem = cur.trim();
    if rem.chars().count() >= 12 {
        out.push(rem.to_string());
    }
    if out.is_empty() && text.trim().chars().count() >= 10 {
        out.push(text.trim().to_string());
    }
    out
}

fn extract_candidates_from_turn(turn: &ParsedTurn) -> Vec<ExtractedCandidate> {
    let mut results = Vec::new();
    let valid_from = turn.timestamp.map(|dt| dt.to_rfc3339());

    for sentence in split_sentences(&turn.text) {
        // Ignore pure questions in offline extraction so prompts asking for advice aren't saved as facts.
        let trimmed_s = sentence.trim();
        let lower = trimmed_s.to_ascii_lowercase();
        let is_explicit_rule = contains_any(
            &lower,
            &[
                "hard rule:",
                "hard rule ",
                "lesson learned:",
                "remember:",
                "remember that ",
                "i am allergic",
                "i'm allergic",
                "severe allergy",
                "strictly avoid ",
                "never let me ",
                "硬规矩：",
                "硬规矩:",
                "血泪教训：",
                "记住：",
                "记住:",
                "我对",
            ],
        ) && (contains_any(
            &lower,
            &[
                "hard rule",
                "lesson learned",
                "remember:",
                "remember that",
                "allergic",
                "allergy",
                "strictly avoid",
                "never let me",
                "硬规矩",
                "血泪教训",
                "记住",
                "过敏",
                "绝不",
                "底线",
            ],
        ));

        if (trimmed_s.ends_with('?') || trimmed_s.ends_with('？')) && !is_explicit_rule {
            continue;
        }

        let is_revision = contains_any(
            &lower,
            &[
                "actually scratch ",
                "scratch that",
                "actually i switched ",
                "i switched ",
                "i moved from ",
                "i changed my mind",
                "i no longer ",
                "i stopped ",
                "from now on i ",
                "其实我改",
                "我改成了",
                "我改了，",
                "我改了,",
                "从现在开始我",
            ],
        );

        let is_foresight = contains_any(
            &lower,
            &[
                "deadline next ",
                "next friday:",
                "by friday:",
                "before product launch",
                "下周五",
                "发布前 48 小时",
                "截止日期",
            ],
        );

        let is_preference = contains_any(
            &lower,
            &[
                "i prefer ",
                "i usually ",
                "my style is ",
                "我习惯",
                "我偏好",
                "我更喜欢",
            ],
        );

        if !(is_explicit_rule || is_revision || is_foresight || is_preference) {
            continue;
        }

        let kind = if is_foresight && !is_explicit_rule && !is_revision {
            AtomKind::Foresight
        } else if is_explicit_rule {
            AtomKind::Constraint
        } else {
            AtomKind::Preference
        };

        let subject = derive_clean_subject(trimmed_s, &turn.conversation_title);
        let tags = extract_keywords(&format!("{} {trimmed_s}", turn.conversation_title));
        let valid_to = if kind == AtomKind::Foresight {
            Some((Utc::now() + Duration::days(10)).to_rfc3339())
        } else {
            None
        };

        results.push(ExtractedCandidate {
            kind,
            subject,
            content: trimmed_s.to_string(),
            tags,
            decay_exempt: kind == AtomKind::Constraint,
            is_revision,
            valid_from: valid_from.clone(),
            valid_to,
            source_title: turn.conversation_title.clone(),
        });
    }

    results
}

fn is_generic_title(title: &str) -> bool {
    let lower = title.trim().to_ascii_lowercase();
    lower.is_empty()
        || matches!(
            lower.as_str(),
            "new chat"
                | "untitled"
                | "untitled chat"
                | "chatgpt conversation"
                | "claude conversation"
                | "live chat"
                | "personal notes"
                | "新对话"
                | "未命名"
        )
}

/// Derives a specific, non-colliding subject directly from the sentence content (never collapsing
/// distinct sentences or `"New chat"` conversations into one overwriting slot).
fn derive_clean_subject(sentence: &str, conv_title: &str) -> String {
    let mut cleaned = sentence.trim();
    for prefix in [
        "Hard rule:",
        "Hard Rule:",
        "hard rule:",
        "Remember:",
        "remember:",
        "New rule:",
        "new rule:",
        "硬规矩：",
        "硬规矩:",
        "记住：",
        "记住:",
        "记一下：",
        "记一下:",
    ] {
        if let Some(rest) = cleaned.strip_prefix(prefix) {
            cleaned = rest.trim();
            break;
        }
    }

    let first_clause = cleaned
        .split(['—', '；', ';', '\n'])
        .next()
        .unwrap_or(cleaned)
        .trim();
    let snippet: String = first_clause.chars().take(44).collect();
    let snippet = snippet.trim_end_matches(['.', ',', '，', '。', ':', '：']);

    if !is_generic_title(conv_title) {
        let title_short: String = conv_title.trim().chars().take(24).collect();
        if !snippet.is_empty()
            && !snippet
                .to_ascii_lowercase()
                .starts_with(&title_short.to_ascii_lowercase())
        {
            let combined = format!("{title_short} · {snippet}");
            return combined.chars().take(56).collect();
        }
    }

    if snippet.is_empty() {
        cleaned.chars().take(48).collect()
    } else {
        snippet.to_string()
    }
}

/// Matches an existing active atom ONLY when a non-Constraint candidate explicitly revises or
/// shares a specific non-generic subject/topic with >= 2 meaningful non-stopword tags.
/// `AtomKind::Constraint` entries are strictly additive safeguards and NEVER auto-overwrite each other.
fn find_conflicting_active_index(
    active_atoms: &[MemoryAtom],
    cand: &ExtractedCandidate,
) -> Option<usize> {
    if cand.kind == AtomKind::Constraint {
        return None;
    }

    // 1. Exact subject match among non-Constraint active atoms
    if let Some(idx) = active_atoms.iter().position(|a| {
        a.kind != AtomKind::Constraint && a.subject.eq_ignore_ascii_case(&cand.subject)
    }) {
        return Some(idx);
    }

    // 2. Explicit revision matching strongest non-stopword topical token overlap (>= 2 shared tokens)
    if cand.is_revision {
        let mut cand_tokens: HashSet<String> = cand
            .tags
            .iter()
            .map(|t| t.to_lowercase())
            .filter(|t| t.chars().count() >= 2 && !is_stopword(t))
            .collect();
        for t in extract_query_terms(&format!("{} {}", cand.subject, cand.content)) {
            let low = t.to_lowercase();
            if low.chars().count() >= 2 && !is_stopword(&low) {
                cand_tokens.insert(low);
            }
        }
        let mut best: Option<(usize, usize)> = None;
        for (idx, atom) in active_atoms.iter().enumerate() {
            if atom.kind == AtomKind::Constraint {
                continue;
            }
            let atom_tokens = build_topic_token_set(atom);
            let overlap = cand_tokens
                .iter()
                .filter(|tok| atom_tokens.contains(*tok))
                .count();
            if overlap >= 2 && best.map(|(b, _)| overlap > b).unwrap_or(true) {
                best = Some((overlap, idx));
            }
        }
        if let Some((_, idx)) = best {
            return Some(idx);
        }
    }

    None
}

fn build_topic_token_set(atom: &MemoryAtom) -> HashSet<String> {
    let mut set: HashSet<String> = atom
        .tags
        .iter()
        .map(|t| t.to_lowercase())
        .filter(|t| t.chars().count() >= 2 && !is_stopword(t))
        .collect();
    for t in extract_query_terms(&format!("{} {}", atom.subject, atom.content)) {
        let low = t.to_lowercase();
        if low.chars().count() >= 2 && !is_stopword(&low) {
            set.insert(low);
        }
    }
    set
}

fn extract_keywords(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for term in extract_query_terms(text) {
        let clean = term.trim();
        let lower = clean.to_lowercase();
        let is_cjk_term = contains_cjk(clean);
        let char_len = clean.chars().count();
        // Keep compact 2-char CJK bigrams (avoiding 3/4-char sliding-window bloat) and >=3-char ASCII words.
        let keep = if is_cjk_term {
            char_len == 2
        } else {
            char_len >= 3
        };
        if keep && !is_stopword(&lower) && seen.insert(lower) {
            tags.push(clean.to_string());
            if tags.len() >= 24 {
                break;
            }
        }
    }
    tags
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

fn parse_rfc3339_utc(ts: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(ts.trim())
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

fn is_strictly_older(cand_valid_from: Option<&str>, existing_valid_from: &str) -> bool {
    let Some(cand_ts) = cand_valid_from.and_then(parse_rfc3339_utc) else {
        return false;
    };
    let Some(existing_ts) = parse_rfc3339_utc(existing_valid_from) else {
        return false;
    };
    cand_ts < existing_ts
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.contains(n))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use nova_core::config::MemoryConfig;

    use super::*;
    use crate::embedding::NoopEmbeddingProvider;
    use crate::recall::{RecallEngine, RecallQuery};

    #[test]
    fn sample_chatgpt_import_archives_l0_and_supersedes_revised_preferences() {
        let store = MemoryStore::open_in_memory().unwrap();
        let rep = import_history(
            &store,
            &ImportRequest {
                content: None,
                filename: None,
                format: Some(ImportFormat::Auto),
                use_sample: true,
                locale: Some("en".to_string()),
                use_llm: false,
                recent_days: None,
            },
        )
        .unwrap();

        assert_eq!(rep.detected_format, "chatgpt_json");
        assert_eq!(rep.conversations_parsed, 6);
        assert_eq!(rep.turns_archived, 6);
        assert!(
            rep.supersessions_applied >= 2,
            "expected >= 2 supersessions (coffee & backend), got {:?}",
            rep
        );
        assert!(store.list_supersessions(10).unwrap().len() >= 2);
        assert_eq!(store.stats().unwrap().archived_turns, 6);
    }

    #[test]
    fn new_allergy_constraint_never_overwrites_peanut_allergy() {
        let store = MemoryStore::open_in_memory().unwrap();
        store
            .retain_atom(NewAtomInput {
                id: Some("atom_allergy_peanut".to_string()),
                kind: AtomKind::Constraint,
                subject: "Severe Peanut & Tree-Nut Allergy".to_string(),
                content: "Severe peanut and tree-nut allergy: avoid peanut oil and satay sauce."
                    .to_string(),
                tags: vec![
                    "allergy".into(),
                    "peanut".into(),
                    "过敏".into(),
                    "花生".into(),
                ],
                confidence: 1.0,
                decay_exempt: true,
                visibility: Visibility::Private,
                valid_from: Some("2025-09-01T00:00:00+00:00".to_string()),
                valid_to: None,
                supersedes_id: None,
                supersede_reason: None,
                provenance: json!({"source": "user"}),
            })
            .unwrap();

        // Adding penicillin allergy via explicit live rule must NOT supersede peanut allergy
        let m =
            detect_and_apply_live_mutation(&store, "记住：我对青霉素过敏，严禁使用青霉素类药物。")
                .unwrap()
                .expect("expected penicillin constraint to be inserted");
        assert_eq!(m.action, "created");
        assert!(m.old_id.is_none());

        let peanut = store.get_atom("atom_allergy_peanut").unwrap().unwrap();
        assert!(
            peanut.superseded_by.is_none(),
            "peanut allergy must NEVER be superseded by penicillin allergy"
        );

        // Importing a newer cat-dander allergy must ALSO keep peanut allergy active
        let md = "# Health\n- Hard rule: I am allergic to cat dander and dust mites.\n";
        import_history(
            &store,
            &ImportRequest {
                content: Some(md.to_string()),
                filename: Some("health.md".to_string()),
                format: Some(ImportFormat::Markdown),
                use_sample: false,
                locale: Some("en".to_string()),
                use_llm: false,
                recent_days: None,
            },
        )
        .unwrap();
        let peanut_after = store.get_atom("atom_allergy_peanut").unwrap().unwrap();
        assert!(peanut_after.superseded_by.is_none());
        let active_constraints: Vec<_> = store
            .list_active_atoms(None, 50)
            .unwrap()
            .into_iter()
            .filter(|a| a.kind == AtomKind::Constraint)
            .collect();
        assert_eq!(active_constraints.len(), 3);
    }

    #[test]
    fn multiple_new_chat_conversations_never_overwrite_each_other() {
        let store = MemoryStore::open_in_memory().unwrap();
        let export = json!([
            {
                "title": "New chat",
                "create_time": 1700000100,
                "current_node": "n1",
                "mapping": {
                    "n1": {
                        "parent": null,
                        "message": {
                            "author": { "role": "user" },
                            "create_time": 1700000100,
                            "content": { "parts": ["I prefer dark themes in every IDE and terminal emulator."] }
                        }
                    }
                }
            },
            {
                "title": "New chat",
                "create_time": 1700000200,
                "current_node": "n1",
                "mapping": {
                    "n1": {
                        "parent": null,
                        "message": {
                            "author": { "role": "user" },
                            "create_time": 1700000200,
                            "content": { "parts": ["I prefer window seats on overnight international flights."] }
                        }
                    }
                }
            }
        ])
        .to_string();

        let rep = import_history(
            &store,
            &ImportRequest {
                content: Some(export),
                filename: Some("conversations.json".to_string()),
                format: Some(ImportFormat::ChatgptJson),
                use_sample: false,
                locale: Some("en".to_string()),
                use_llm: false,
                recent_days: None,
            },
        )
        .unwrap();

        assert_eq!(rep.turns_archived, 2);
        assert_eq!(rep.supersessions_applied, 0);
        assert_eq!(rep.atoms_active, 2);
        assert_eq!(store.list_active_atoms(None, 20).unwrap().len(), 2);
    }

    #[test]
    fn chatgpt_parser_follows_current_node_and_skips_abandoned_branches() {
        let store = MemoryStore::open_in_memory().unwrap();
        let export = json!([
            {
                "title": "Editor Choice",
                "create_time": 1700000100,
                "current_node": "active_leaf",
                "mapping": {
                    "root": { "parent": null, "message": null },
                    "abandoned_branch": {
                        "parent": "root",
                        "message": {
                            "author": { "role": "user" },
                            "create_time": 1700000110,
                            "content": { "parts": ["I prefer abandoned_secret_editor_xyz for coding."] }
                        }
                    },
                    "active_leaf": {
                        "parent": "root",
                        "message": {
                            "author": { "role": "user" },
                            "create_time": 1700000120,
                            "content": { "parts": ["I prefer Neovim with Helix keybindings for coding."] }
                        }
                    }
                }
            }
        ])
        .to_string();

        let rep = import_history(
            &store,
            &ImportRequest {
                content: Some(export),
                filename: Some("conversations.json".to_string()),
                format: Some(ImportFormat::ChatgptJson),
                use_sample: false,
                locale: Some("en".to_string()),
                use_llm: false,
                recent_days: None,
            },
        )
        .unwrap();

        assert_eq!(rep.turns_archived, 1);
        let active = store.list_active_atoms(None, 20).unwrap();
        assert_eq!(active.len(), 1);
        assert!(active[0].content.contains("Neovim"));
        assert!(!active[0].content.contains("abandoned_secret_editor_xyz"));
    }

    #[test]
    fn coding_questions_never_trigger_live_mutation() {
        let store = MemoryStore::open_in_memory().unwrap();
        store
            .retain_atom(NewAtomInput {
                id: Some("atom_backend_v2".to_string()),
                kind: AtomKind::Preference,
                subject: "Default Backend Architecture".to_string(),
                content: "Build new services in Rust Axum + SQLite.".to_string(),
                tags: vec!["backend".into(), "rust".into(), "python".into()],
                confidence: 1.0,
                decay_exempt: false,
                visibility: Visibility::Shared,
                valid_from: None,
                valid_to: None,
                supersedes_id: None,
                supersede_reason: None,
                provenance: json!({}),
            })
            .unwrap();

        for prompt in [
            "Use map instead of a for loop in this Python snippet",
            "帮我把这段代码换成 Python 写一遍",
            "Actually, can you explain Rust closures?",
        ] {
            let res = detect_and_apply_live_mutation(&store, prompt).unwrap();
            assert!(
                res.is_none(),
                "coding prompt must never mutate memory: {prompt}"
            );
        }
        assert!(
            store
                .get_atom("atom_backend_v2")
                .unwrap()
                .unwrap()
                .superseded_by
                .is_none()
        );
    }

    #[tokio::test]
    async fn generic_constraint_guardrail_and_l0_archive_search_work_without_hardcoded_scripts() {
        let store = MemoryStore::open_in_memory().unwrap();
        // 1. Custom arbitrary constraint (NOT in any hardcoded list)
        store
            .retain_atom(NewAtomInput {
                id: Some("atom_redeye_rule".to_string()),
                kind: AtomKind::Constraint,
                subject: "No Red-Eye Flights Before Client Demos".to_string(),
                content: "Never book overnight red-eye flights the night before a client demo."
                    .to_string(),
                tags: vec![
                    "flights".into(),
                    "red-eye".into(),
                    "client".into(),
                    "demo".into(),
                ],
                confidence: 1.0,
                decay_exempt: true,
                visibility: Visibility::Private,
                valid_from: Some("2026-01-15T00:00:00+00:00".to_string()),
                valid_to: None,
                supersedes_id: None,
                supersede_reason: None,
                provenance: json!({"source": "user"}),
            })
            .unwrap();

        // 2. Stage 1 L0 archive search on ordinary non-rule turn (zero-loss archive)
        let plain_md = "# Sailing Notes\n- Visited Marina Bay harbor and tested the Yanmar marine diesel impeller spare kit.\n";
        let rep = import_history(
            &store,
            &ImportRequest {
                content: Some(plain_md.to_string()),
                filename: Some("sailing.md".to_string()),
                format: Some(ImportFormat::Markdown),
                use_sample: false,
                locale: Some("en".to_string()),
                use_llm: false,
                recent_days: None,
            },
        )
        .unwrap();
        assert_eq!(rep.turns_archived, 1);

        let engine = RecallEngine::new(
            store.clone(),
            Arc::new(NoopEmbeddingProvider),
            MemoryConfig::default(),
        );

        // Generic constraint guardrail surfaces custom red-eye rule
        let flight_recall = engine
            .recall(&RecallQuery::new(
                "Thinking of booking a red-eye flight before the client demo",
            ))
            .await
            .unwrap();
        let uris: Vec<String> = flight_recall
            .hits
            .iter()
            .map(|h| h.target_uri.clone())
            .collect();
        let pb = detect_pushback_conflict(&store, "red-eye flight", &uris)
            .unwrap()
            .expect("expected custom constraint guardrail");
        assert_eq!(pb.atom_id, "atom_redeye_rule");

        // L0 archive search recalls ordinary imported text offline, while Shared MCP hides it
        let archive_hit = engine
            .recall(&RecallQuery::new("Yanmar marine diesel impeller"))
            .await
            .unwrap();
        assert!(
            archive_hit.context_block.contains("Yanmar"),
            "expected L0 archive turn to be searchable offline"
        );
        let mut shared_q = RecallQuery::new("Yanmar marine diesel impeller");
        shared_q.visibility_filter = Some(Visibility::Shared);
        let shared_hit = engine.recall(&shared_q).await.unwrap();
        assert!(
            !shared_hit.context_block.contains("Yanmar"),
            "private L0 archive must never leak to Shared MCP recall"
        );
    }

    #[test]
    fn purge_demo_removes_sample_without_touching_real_user_atoms() {
        let store = MemoryStore::open_in_memory().unwrap();
        store
            .retain_atom(NewAtomInput {
                id: Some("real_user_atom".to_string()),
                kind: AtomKind::Fact,
                subject: "Real Home City".to_string(),
                content: "Lives in Zurich.".to_string(),
                tags: vec!["zurich".into()],
                confidence: 1.0,
                decay_exempt: false,
                visibility: Visibility::Private,
                valid_from: None,
                valid_to: None,
                supersedes_id: None,
                supersede_reason: None,
                provenance: json!({"source": "user"}),
            })
            .unwrap();

        import_history(
            &store,
            &ImportRequest {
                content: None,
                filename: None,
                format: None,
                use_sample: true,
                locale: Some("en".to_string()),
                use_llm: false,
                recent_days: None,
            },
        )
        .unwrap();
        assert!(store.stats().unwrap().atoms_active > 1);
        assert!(store.stats().unwrap().archived_turns >= 6);

        let purged = store.purge_demo_data().unwrap();
        assert!(purged.atoms_removed >= 4);
        assert_eq!(purged.archived_turns_removed, 6);
        assert_eq!(store.stats().unwrap().atoms_active, 1);
        assert_eq!(store.stats().unwrap().archived_turns, 0);
        assert!(store.get_atom("real_user_atom").unwrap().is_some());
    }
}
