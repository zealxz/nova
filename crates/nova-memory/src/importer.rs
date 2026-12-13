use chrono::{DateTime, Duration, TimeZone, Utc};
use nova_core::{NovaError, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::store::{AtomKind, MemoryAtom, MemoryStore, NewAtomInput, RetainOutcome, Visibility};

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
    pub atoms_created: usize,
    pub supersessions_applied: usize,
    pub duplicates_skipped: usize,
    pub scenes_created: usize,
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

#[derive(Debug, Clone)]
struct ParsedTurn {
    conversation_title: String,
    text: String,
    timestamp: Option<DateTime<Utc>>,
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

/// Generates a realistic 2-year ChatGPT official `conversations.json` payload
/// so zero-setup visitors can experience real parsing, chronological memory extraction,
/// automatic bi-temporal supersession, and candid pushback guardrails.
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
                "mapping": {
                    "n1": {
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
                "mapping": {
                    "n1": {
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t2,
                            "content": { "parts": ["我的个人项目后端偏好使用 PostgreSQL 加 Redis 加 Docker Compose 部署在云主机上。"] }
                        }
                    }
                }
            },
            {
                "title": "十一月发布翻车复盘",
                "create_time": t3,
                "mapping": {
                    "n1": {
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t3,
                            "content": { "parts": ["记一条硬规矩和血泪教训：绝不在上线前 48 小时通宵或重写已跑通的代码，上次发布前通宵重构把支付流程搞崩了，整整两周缓不过来。"] }
                        }
                    }
                }
            },
            {
                "title": "戒掉下午咖啡因",
                "create_time": t4,
                "mapping": {
                    "n1": {
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t4,
                            "content": { "parts": ["其实我改成了下午两点后严格只喝低因咖啡，不再碰下午浓缩美式，因为晚间咖啡因严重破坏深度睡眠。"] }
                        }
                    }
                }
            },
            {
                "title": "沟通风格与深度工作",
                "create_time": t5,
                "mapping": {
                    "n1": {
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t5,
                            "content": { "parts": ["我的沟通底线：别盲目附和夸奖，也别写冗长道歉；当我快违背自己过往教训时直接指出反驳。另外我习惯保护上午 10:30 前的深度工作时段，例会尽量推到周二和周四下午。"] }
                        }
                    }
                }
            },
            {
                "title": "切换轻量化架构与本周发布",
                "create_time": t6,
                "mapping": {
                    "n1": {
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t6,
                            "content": { "parts": ["其实我的个人项目已经换成了单文件 SQLite 轻量二进制方案，不再维护 Docker Compose 和常驻 Redis。另外下周五产品发布前 48 小时必须冻结功能并提前做离线演练。"] }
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
                "mapping": {
                    "n1": {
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
                "mapping": {
                    "n1": {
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
                "mapping": {
                    "n1": {
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t3,
                            "content": { "parts": ["Hard rule and lesson learned: never pull all-nighters or rewrite working code within 48 hours of a launch deadline — last November I rewrote right before release, broke checkout, and burned out for two weeks."] }
                        }
                    }
                }
            },
            {
                "title": "Switching Off Afternoon Caffeine",
                "create_time": t4,
                "mapping": {
                    "n1": {
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t4,
                            "content": { "parts": ["Actually scratch the afternoon espresso — I switched strictly to decaf after 2 PM because late caffeine wrecked my deep sleep."] }
                        }
                    }
                }
            },
            {
                "title": "Communication Style & Morning Focus",
                "create_time": t5,
                "mapping": {
                    "n1": {
                        "message": {
                            "author": { "role": "user" },
                            "create_time": t5,
                            "content": { "parts": ["Hard rule for how you talk to me: never give sycophantic praise or long apologies; push back directly whenever I am about to repeat a past mistake. I also prefer protecting mornings before 10:30 AM for deep maker work and pushing meetings to Tuesday and Thursday afternoons."] }
                        }
                    }
                }
            },
            {
                "title": "Simplifying Backend & Friday Launch",
                "create_time": t6,
                "mapping": {
                    "n1": {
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

/// Imports real ChatGPT (`conversations.json`), Claude (`conversations.json`),
/// Markdown, or plain-text notes into Nova's bi-temporal SQLite memory store.
pub fn import_history(store: &MemoryStore, req: &ImportRequest) -> Result<ImportReport> {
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

    let requested_fmt = req.format.unwrap_or(ImportFormat::Auto);
    let (detected, conversations_parsed, turns) =
        parse_input(&raw, req.filename.as_deref(), requested_fmt)?;

    let mut report = ImportReport {
        detected_format: detected.as_str().to_string(),
        conversations_parsed,
        messages_scanned: turns.len(),
        atoms_created: 0,
        supersessions_applied: 0,
        duplicates_skipped: 0,
        scenes_created: 0,
        highlights: Vec::new(),
    };

    let mut inserted_by_scene: Vec<(String, String, String, Vec<String>)> = Vec::new();

    for turn in &turns {
        let candidates = extract_candidates_from_turn(turn);
        for cand in candidates {
            let active_atoms = store.list_active_atoms(None, 200)?;
            let matched_old = find_conflicting_active_atom(&active_atoms, &cand);
            let old_snapshot = matched_old
                .as_ref()
                .map(|a| (a.id.clone(), a.subject.clone(), a.content.clone()));

            let supersedes_id = matched_old.as_ref().map(|a| a.id.clone());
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
                confidence: if cand.decay_exempt { 1.0 } else { 0.92 },
                decay_exempt: cand.decay_exempt,
                visibility: Visibility::Private,
                valid_from: cand.valid_from.clone(),
                valid_to: cand.valid_to.clone(),
                supersedes_id,
                supersede_reason,
                provenance: json!({
                    "source": format!("import:{}", detected.as_str()),
                    "conversation": cand.source_title,
                }),
            })?;

            match outcome {
                RetainOutcome::Inserted { id } => {
                    report.atoms_created += 1;
                    inserted_by_scene.push((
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
                    inserted_by_scene.push((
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
                RetainOutcome::TouchedDuplicate { id: _ } => {
                    report.duplicates_skipped += 1;
                }
            }
        }
    }

    // Group imported memories into cohesive L2 scenes with trigger edges for instant recall
    if !inserted_by_scene.is_empty() {
        let mut work_ids = Vec::new();
        let mut work_triggers = vec![
            "launch".to_string(),
            "deadline".to_string(),
            "rewrite".to_string(),
            "all-nighter".to_string(),
            "backend".to_string(),
            "architecture".to_string(),
            "发布".to_string(),
            "上线".to_string(),
            "通宵".to_string(),
            "重写".to_string(),
            "架构".to_string(),
        ];
        let mut rhythm_ids = Vec::new();
        let mut rhythm_triggers = vec![
            "coffee".to_string(),
            "espresso".to_string(),
            "caffeine".to_string(),
            "sleep".to_string(),
            "morning".to_string(),
            "meeting".to_string(),
            "咖啡".to_string(),
            "浓缩".to_string(),
            "睡眠".to_string(),
            "早会".to_string(),
            "上午".to_string(),
        ];
        let mut general_ids = Vec::new();
        let mut general_triggers: Vec<String> = Vec::new();

        for (id, subj, cont, tags) in &inserted_by_scene {
            let lower = format!("{subj} {cont}").to_ascii_lowercase();
            if contains_any(
                &lower,
                &[
                    "launch",
                    "deadline",
                    "all-nighter",
                    "rewrite",
                    "backend",
                    "sqlite",
                    "docker",
                    "postgres",
                    "code",
                    "发布",
                    "上线",
                    "通宵",
                    "重写",
                    "后端",
                    "架构",
                ],
            ) {
                work_ids.push(id.clone());
                for t in tags {
                    if !work_triggers.iter().any(|x| x.eq_ignore_ascii_case(t)) {
                        work_triggers.push(t.clone());
                    }
                }
            } else if contains_any(
                &lower,
                &[
                    "coffee",
                    "espresso",
                    "decaf",
                    "caffeine",
                    "sleep",
                    "morning",
                    "meeting",
                    "communication",
                    "sycophantic",
                    "咖啡",
                    "低因",
                    "睡眠",
                    "上午",
                    "会议",
                    "沟通",
                ],
            ) {
                rhythm_ids.push(id.clone());
                for t in tags {
                    if !rhythm_triggers.iter().any(|x| x.eq_ignore_ascii_case(t)) {
                        rhythm_triggers.push(t.clone());
                    }
                }
            } else {
                general_ids.push(id.clone());
                for t in tags.iter().take(4) {
                    if !general_triggers.iter().any(|x| x.eq_ignore_ascii_case(t)) {
                        general_triggers.push(t.clone());
                    }
                }
            }
        }

        if !work_ids.is_empty() {
            let zh_hint = req
                .locale
                .as_deref()
                .map(|l| l.starts_with("zh"))
                .unwrap_or(false);
            store.upsert_scene(
                "nova://scenes/launch-and-work-guardrails",
                if zh_hint {
                    "发布守则与工程决策"
                } else {
                    "Launch Guardrails & Project Decisions"
                },
                if zh_hint {
                    "汇总过往上线教训、防通宵红线与轻量架构演进，在关键决策前主动拦住重复踩坑。"
                } else {
                    "Synthesizes hard launch-week lessons, anti-all-nighter rules, and current project architecture decisions."
                },
                "Automatically populated from imported AI history. Protects release stability and enforces active engineering decisions.",
                &work_ids,
                &work_triggers,
                Visibility::Private,
            )?;
            report.scenes_created += 1;
        }
        if !rhythm_ids.is_empty() {
            let zh_hint = req
                .locale
                .as_deref()
                .map(|l| l.starts_with("zh"))
                .unwrap_or(false);
            store.upsert_scene(
                "nova://scenes/daily-rhythm-and-style",
                if zh_hint {
                    "日常节律与沟通风格"
                } else {
                    "Daily Rhythm & Candid Communication"
                },
                if zh_hint {
                    "记录咖啡因边界、上午深度工作时段与直言反驳偏好，确保每次交互合拍不废话。"
                } else {
                    "Tracks caffeine cutoffs, protected morning maker hours, and candid non-sycophantic communication rules."
                },
                "Automatically populated from imported AI history. Keeps daily habits and communication style aligned across models.",
                &rhythm_ids,
                &rhythm_triggers,
                Visibility::Private,
            )?;
            report.scenes_created += 1;
        }
        if !general_ids.is_empty() {
            store.upsert_scene(
                "nova://scenes/imported-life-context",
                "Imported Personal Context",
                "Durable personal facts, preferences, and constraints extracted from imported chat logs and notes.",
                "Imported personal knowledge organized for cross-model continuity.",
                &general_ids,
                &general_triggers,
                Visibility::Private,
            )?;
            report.scenes_created += 1;
        }
    }

    Ok(report)
}

/// Detects live user self-corrections or explicit new rules directly during chat,
/// applying real SQLite bi-temporal supersession so the Living Memory Graph mutates immediately.
pub fn detect_and_apply_live_mutation(
    store: &MemoryStore,
    user_text: &str,
) -> Result<Option<LiveMemoryMutation>> {
    let trimmed = user_text.trim();
    if trimmed.chars().count() < 8 {
        return Ok(None);
    }
    let lower = trimmed.to_ascii_lowercase();

    let is_revision = contains_any(
        &lower,
        &[
            "actually",
            "scratch that",
            "scratch the",
            "switched to",
            "switched from",
            "moved from",
            "changed my mind",
            "no longer",
            "stopped drinking",
            "stopped using",
            "instead of",
            "from now on",
            "update my",
            "其实我",
            "改成",
            "换成",
            "不再",
            "别再按",
            "推翻",
            "以后改",
            "从现在开始",
        ],
    );

    let is_explicit_rule = contains_any(
        &lower,
        &[
            "remember:",
            "remember that",
            "new rule:",
            "hard rule:",
            "never let me",
            "always remind me",
            "记住：",
            "记住:",
            "记一下",
            "新规矩",
            "硬规矩",
            "以后别让我",
        ],
    );

    if !is_revision && !is_explicit_rule {
        return Ok(None);
    }

    // Do not treat pure questions ("Should I switch to Go?") as committed state mutations
    if (trimmed.ends_with('?') || trimmed.ends_with('？'))
        && !is_explicit_rule
        && contains_any(
            &lower,
            &[
                "should i",
                "what if",
                "do you think",
                "要不要",
                "该不该",
                "行不行",
            ],
        )
    {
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
        let subject = infer_subject(trimmed, "Live Chat", kind);
        let tags = extract_keywords(trimmed);
        ExtractedCandidate {
            kind,
            subject,
            content: trimmed.to_string(),
            tags,
            decay_exempt: kind == AtomKind::Constraint,
            is_revision,
            valid_from: Some(Utc::now().to_rfc3339()),
            valid_to: None,
            source_title: "Live Chat".to_string(),
        }
    };

    let active_atoms = store.list_active_atoms(None, 200)?;
    let matched_old = find_conflicting_active_atom(&active_atoms, &cand);
    let old_snap = matched_old
        .as_ref()
        .map(|a| (a.id.clone(), a.subject.clone(), a.content.clone()));

    let outcome = store.retain_atom(NewAtomInput {
        id: None,
        kind: cand.kind,
        subject: matched_old
            .as_ref()
            .map(|a| a.subject.clone())
            .unwrap_or_else(|| cand.subject.clone()),
        content: cand.content.clone(),
        tags: cand.tags.clone(),
        confidence: 1.0,
        decay_exempt: cand.decay_exempt || matched_old.as_ref().is_some_and(|a| a.decay_exempt),
        visibility: Visibility::Private,
        valid_from: Some(Utc::now().to_rfc3339()),
        valid_to: cand.valid_to,
        supersedes_id: matched_old.as_ref().map(|a| a.id.clone()),
        supersede_reason: Some("Live user self-correction in chat".to_string()),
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
                new_subject: old_subject.clone().unwrap_or(cand.subject),
                new_content: cand.content,
                old_id: Some(old_id),
                old_subject,
                old_content,
                reason: "Superseded outdated memory in real time".to_string(),
            }))
        }
        RetainOutcome::Inserted { id } => Ok(Some(LiveMemoryMutation {
            action: "created".to_string(),
            kind: cand.kind.as_str().to_string(),
            new_id: id,
            new_subject: cand.subject,
            new_content: cand.content,
            old_id: None,
            old_subject: None,
            old_content: None,
            reason: "Captured new durable preference/rule from live chat".to_string(),
        })),
        RetainOutcome::TouchedDuplicate { .. } => Ok(None),
    }
}

/// Checks whether the user's proposal conflicts with a pinned Constraint or past Lesson
/// so Nova can push back candidly with exact memory provenance instead of sycophantic agreement.
pub fn detect_pushback_conflict(
    store: &MemoryStore,
    user_text: &str,
    recalled_uris: &[String],
) -> Result<Option<PushbackMatch>> {
    let lower = user_text.to_ascii_lowercase();
    let active_atoms = store.list_active_atoms(None, 120)?;

    // Candidate conflict detectors linking risky user proposals to saved constraints/lessons
    let proposals: &[(&[&str], &[&str], &str)] = &[
        (
            &[
                "all-nighter",
                "pull an all-nighter",
                "stay up all night",
                "rewrite",
                "通宵",
                "熬夜",
                "连夜重写",
                "重写",
            ],
            &[
                "all-nighter",
                "launch",
                "rewrite",
                "通宵",
                "重写",
                "发布",
                "上线",
            ],
            "launch/all-nighter guardrail",
        ),
        (
            &[
                "espresso", "coffee", "latte", "caffeine", "浓缩", "美式", "咖啡",
            ],
            &[
                "decaf",
                "caffeine",
                "espresso",
                "2 pm",
                "低因",
                "咖啡因",
                "两点",
            ],
            "caffeine cutoff guardrail",
        ),
        (
            &[
                "thai",
                "satay",
                "peanut",
                "pad thai",
                "泰餐",
                "泰国菜",
                "花生",
                "沙嗲",
            ],
            &["peanut", "allergy", "tree-nut", "花生", "过敏", "坚果"],
            "allergy safety guardrail",
        ),
        (
            &[
                "create index",
                "add index",
                "migration",
                "加索引",
                "数据库索引",
            ],
            &["concurrently", "lock", "postgres", "索引"],
            "zero-downtime database rule",
        ),
        (
            &["9 am", "9:00", "9:30", "early meeting", "早会", "九点开会"],
            &["10:30", "morning", "deep maker", "上午", "深度工作"],
            "morning focus boundary",
        ),
    ];

    for (user_cues, atom_cues, summary) in proposals {
        if !contains_any(&lower, user_cues) {
            continue;
        }
        // Prefer recalled atoms first, then any active constraint/preference
        let mut best: Option<&MemoryAtom> = None;
        for atom in &active_atoms {
            let atom_blob = format!("{} {} {}", atom.subject, atom.content, atom.tags.join(" "))
                .to_ascii_lowercase();
            if !contains_any(&atom_blob, atom_cues) {
                continue;
            }
            let uri = format!("nova://atoms/{}", atom.id);
            let is_recalled = recalled_uris.iter().any(|u| u == &uri);
            if is_recalled || atom.decay_exempt || atom.kind == AtomKind::Constraint {
                best = Some(atom);
                if is_recalled {
                    break;
                }
            }
        }
        if let Some(atom) = best {
            let date = atom.valid_from.chars().take(10).collect::<String>();
            return Ok(Some(PushbackMatch {
                atom_id: atom.id.clone(),
                kind: atom.kind.as_str().to_string(),
                subject: atom.subject.clone(),
                content: atom.content.clone(),
                recorded_date: date,
                trigger_summary: (*summary).to_string(),
            }));
        }
    }

    Ok(None)
}

fn parse_input(
    raw: &str,
    filename: Option<&str>,
    requested: ImportFormat,
) -> Result<(ImportFormat, usize, Vec<ParsedTurn>)> {
    let trimmed = raw.trim();
    if requested == ImportFormat::ChatgptJson
        || requested == ImportFormat::ClaudeJson
        || (requested == ImportFormat::Auto
            && (trimmed.starts_with('[') || trimmed.starts_with('{')))
    {
        if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
            if requested == ImportFormat::ChatgptJson || is_chatgpt_json(&val) {
                let (convs, turns) = parse_chatgpt_json(&val);
                return Ok((ImportFormat::ChatgptJson, convs, turns));
            }
            if requested == ImportFormat::ClaudeJson || is_claude_json(&val) {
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
        if let Some(mapping) = conv.get("mapping").and_then(Value::as_object) {
            let mut local_turns = Vec::new();
            for node in mapping.values() {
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
            local_turns.sort_by_key(|t| t.timestamp);
            turns.extend(local_turns);
        }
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
    if out.is_empty() && text.trim().chars().count() >= 8 {
        out.push(text.trim().to_string());
    }
    out
}

fn extract_candidates_from_turn(turn: &ParsedTurn) -> Vec<ExtractedCandidate> {
    let mut results = Vec::new();
    let valid_from = turn.timestamp.map(|dt| dt.to_rfc3339());

    for sentence in split_sentences(&turn.text) {
        let lower = sentence.to_ascii_lowercase();
        let is_constraint = contains_any(
            &lower,
            &[
                "hard rule",
                "lesson learned",
                "never ",
                "allergic",
                "strictly avoid",
                "don't ever",
                "no more ",
                "push back",
                "硬规矩",
                "血泪教训",
                "教训",
                "绝不",
                "千万别",
                "过敏",
                "底线",
                "别盲目",
            ],
        );
        let is_revision = contains_any(
            &lower,
            &[
                "actually ",
                "scratch ",
                "switched ",
                "moved from",
                "no longer",
                "stopped ",
                "changed my mind",
                "instead of",
                "其实我",
                "改成",
                "换成",
                "不再",
                "推翻",
            ],
        );
        let is_foresight = contains_any(
            &lower,
            &[
                "next friday",
                "next week",
                "deadline",
                "by friday",
                "before product launch",
                "下周五",
                "下周",
                "发布前",
                "截止",
            ],
        );
        let is_preference = contains_any(
            &lower,
            &[
                "i prefer",
                "i usually",
                "protecting mornings",
                "my style",
                "always ",
                "remember:",
                "remember that",
                "i like ",
                "我习惯",
                "我偏好",
                "偏好",
                "我更喜欢",
                "记住",
                "保护上午",
            ],
        );

        if !(is_constraint || is_revision || is_foresight || is_preference) {
            continue;
        }

        let kind = if is_foresight && !is_constraint && !is_revision {
            AtomKind::Foresight
        } else if is_constraint {
            AtomKind::Constraint
        } else if is_revision || is_preference {
            AtomKind::Preference
        } else {
            AtomKind::Fact
        };

        let subject = infer_subject(&sentence, &turn.conversation_title, kind);
        let tags = extract_keywords(&format!("{subject} {sentence}"));
        let valid_to = if kind == AtomKind::Foresight {
            Some((Utc::now() + Duration::days(10)).to_rfc3339())
        } else {
            None
        };

        results.push(ExtractedCandidate {
            kind,
            subject,
            content: sentence,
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

fn infer_subject(sentence: &str, conv_title: &str, kind: AtomKind) -> String {
    let lower = sentence.to_ascii_lowercase();
    let zh = sentence
        .chars()
        .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));

    if contains_any(
        &lower,
        &[
            "espresso", "coffee", "decaf", "caffeine", "咖啡", "低因", "浓缩",
        ],
    ) {
        return if zh {
            "咖啡因习惯".to_string()
        } else {
            "Caffeine & Afternoon Coffee".to_string()
        };
    }
    if contains_any(
        &lower,
        &[
            "backend",
            "postgres",
            "sqlite",
            "docker",
            "redis",
            "rust",
            "go ",
            "golang",
            "python",
            "后端",
            "架构",
            "数据库",
        ],
    ) && !contains_any(&lower, &["concurrently", "index", "索引"])
    {
        return if zh {
            "个人项目后端架构".to_string()
        } else {
            "Default Backend Architecture".to_string()
        };
    }
    if contains_any(
        &lower,
        &[
            "all-nighter",
            "rewrite",
            "postmortem",
            "checkout",
            "通宵",
            "重写",
            "血泪教训",
        ],
    ) {
        return if zh {
            "上线前 48 小时防通宵红线".to_string()
        } else {
            "Launch-Week Anti-All-Nighter Rule".to_string()
        };
    }
    if contains_any(
        &lower,
        &[
            "sycophantic",
            "apologies",
            "push back",
            "盲目附和",
            "沟通底线",
            "反驳",
        ],
    ) {
        return if zh {
            "直言反驳沟通偏好".to_string()
        } else {
            "Candid Non-Sycophantic Style".to_string()
        };
    }
    if contains_any(
        &lower,
        &[
            "morning",
            "10:30",
            "10 am",
            "meeting",
            "上午",
            "深度工作",
            "早会",
            "例会",
        ],
    ) {
        return if zh {
            "上午深度工作边界".to_string()
        } else {
            "Morning Deep-Work Boundary".to_string()
        };
    }
    if contains_any(
        &lower,
        &["peanut", "allergy", "tree-nut", "花生", "过敏", "坚果"],
    ) {
        return if zh {
            "花生坚果过敏防线".to_string()
        } else {
            "Peanut & Tree-Nut Allergy".to_string()
        };
    }
    if kind == AtomKind::Foresight {
        return if zh {
            "近期发布检查窗口".to_string()
        } else {
            "Upcoming Launch Freeze Window".to_string()
        };
    }

    let clean_title = conv_title.trim();
    if !clean_title.is_empty() && clean_title != "Live Chat" && clean_title != "Personal Notes" {
        return clean_title.chars().take(48).collect();
    }
    sentence
        .chars()
        .take(42)
        .collect::<String>()
        .trim()
        .to_string()
}

fn find_conflicting_active_atom<'a>(
    active_atoms: &'a [MemoryAtom],
    cand: &ExtractedCandidate,
) -> Option<&'a MemoryAtom> {
    // 1. Exact canonical subject match (case-insensitive)
    if let Some(found) = active_atoms
        .iter()
        .find(|a| a.subject.eq_ignore_ascii_case(&cand.subject))
    {
        if !found.content.eq_ignore_ascii_case(&cand.content) {
            return Some(found);
        }
        return None;
    }

    // 2. When the user explicitly revises a topic, match strongest tag/topic overlap
    if cand.is_revision {
        let mut best: Option<(usize, &MemoryAtom)> = None;
        for atom in active_atoms {
            let mut overlap = 0usize;
            for tag in &cand.tags {
                if atom.tags.iter().any(|t| t.eq_ignore_ascii_case(tag))
                    || atom
                        .subject
                        .to_ascii_lowercase()
                        .contains(&tag.to_ascii_lowercase())
                {
                    overlap += 1;
                }
            }
            if overlap >= 2 && best.map(|(b, _)| overlap > b).unwrap_or(true) {
                best = Some((overlap, atom));
            }
        }
        if let Some((_, atom)) = best {
            return Some(atom);
        }
    }
    None
}

fn extract_keywords(text: &str) -> Vec<String> {
    let stopwords = [
        "that", "this", "with", "from", "have", "will", "your", "about", "after", "before",
        "because", "actually", "switched", "usually", "prefer", "never", "always", "rule", "hard",
        "into", "just", "more", "than", "when", "they", "them", "been", "were", "what", "should",
    ];
    let mut tags = Vec::new();

    // ASCII tokens
    for raw in text.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_') {
        let clean = raw.trim_matches('-').trim_matches('_');
        let lower = clean.to_ascii_lowercase();
        if clean.len() >= 3
            && clean.len() <= 24
            && !stopwords.contains(&lower.as_str())
            && !tags.iter().any(|t: &String| t.eq_ignore_ascii_case(clean))
        {
            tags.push(clean.to_string());
        }
        if tags.len() >= 8 {
            break;
        }
    }

    // Targeted high-signal Chinese topical keywords
    let zh_terms = [
        "咖啡",
        "低因",
        "浓缩",
        "睡眠",
        "后端",
        "架构",
        "通宵",
        "重写",
        "发布",
        "上线",
        "教训",
        "反驳",
        "沟通",
        "上午",
        "深度工作",
        "早会",
        "过敏",
        "花生",
        "数据库",
        "索引",
    ];
    for term in zh_terms {
        if text.contains(term) && !tags.iter().any(|t| t == term) {
            tags.push(term.to_string());
        }
    }

    tags
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.contains(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_chatgpt_import_creates_real_supersessions_and_deduplicates() {
        let store = MemoryStore::open_in_memory().unwrap();
        let req = ImportRequest {
            content: None,
            filename: Some("conversations.json".to_string()),
            format: Some(ImportFormat::Auto),
            use_sample: true,
            locale: Some("en".to_string()),
        };

        let rep = import_history(&store, &req).unwrap();
        assert_eq!(rep.detected_format, "chatgpt_json");
        assert_eq!(rep.conversations_parsed, 6);
        assert!(rep.atoms_created >= 6);
        assert!(
            rep.supersessions_applied >= 2,
            "expected caffeine + backend supersessions, got {}",
            rep.supersessions_applied
        );
        assert!(rep.scenes_created >= 2);

        let graph = store.graph_snapshot(40).unwrap();
        assert!(
            graph.nodes.iter().any(|n| n.superseded),
            "graph snapshot should surface superseded nodes for visual evolution"
        );
        assert!(
            graph.edges.iter().any(|e| e.relation == "superseded_by"),
            "graph snapshot should include superseded_by edges"
        );

        // Re-importing identical export deduplicates cleanly
        let rep2 = import_history(&store, &req).unwrap();
        assert!(rep2.duplicates_skipped >= 2);
    }

    #[test]
    fn claude_json_and_markdown_importers_parse_and_detect_live_corrections() {
        let store = MemoryStore::open_in_memory().unwrap();
        let claude_export = json!([
            {
                "uuid": "c1",
                "name": "Coffee Habits",
                "created_at": "2025-05-01T10:00:00Z",
                "chat_messages": [
                    { "sender": "human", "text": "I usually drink a double espresso at 4 PM." },
                    { "sender": "assistant", "text": "Got it." }
                ]
            }
        ])
        .to_string();

        let rep = import_history(
            &store,
            &ImportRequest {
                content: Some(claude_export),
                filename: Some("claude_conversations.json".to_string()),
                format: Some(ImportFormat::Auto),
                use_sample: false,
                locale: Some("en".to_string()),
            },
        )
        .unwrap();
        assert_eq!(rep.detected_format, "claude_json");
        assert_eq!(rep.atoms_created, 1);

        // Live self-correction supersedes the imported Claude coffee habit
        let mutation = detect_and_apply_live_mutation(
            &store,
            "Actually scratch the afternoon espresso — I switched strictly to decaf after 2 PM.",
        )
        .unwrap()
        .expect("expected live supersession");
        assert_eq!(mutation.action, "superseded");
        assert!(mutation.old_id.is_some());

        // Markdown import of a hard launch rule triggers candid pushback
        let md = "# Engineering Rules\n- Hard rule: never pull all-nighters or rewrite code 48h before launch.\n";
        let md_rep = import_history(
            &store,
            &ImportRequest {
                content: Some(md.to_string()),
                filename: Some("rules.md".to_string()),
                format: Some(ImportFormat::Auto),
                use_sample: false,
                locale: Some("en".to_string()),
            },
        )
        .unwrap();
        assert_eq!(md_rep.detected_format, "markdown");
        assert_eq!(md_rep.atoms_created, 1);

        let pushback = detect_pushback_conflict(
            &store,
            "I'm thinking of pulling an all-nighter to rewrite the backend before launch.",
            &[],
        )
        .unwrap()
        .expect("expected candid pushback match");
        assert!(pushback.subject.to_ascii_lowercase().contains("launch"));
    }
}
