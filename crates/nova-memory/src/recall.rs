use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use chrono::{DateTime, Utc};
use nova_core::config::MemoryConfig;
use nova_core::prompt::estimate_tokens;
use nova_core::{RecallSignalBreakdown, Result};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::embedding::{EmbeddingProvider, f32_slice_to_le_bytes};
use crate::store::{
    MemoryAtom, MemoryScene, MemoryStore, Visibility, fetch_atom_by_id, row_to_scene,
};

const RRF_K: f64 = 60.0;

#[derive(Debug, Clone)]
pub struct RecallQuery {
    pub text: String,
    pub now: DateTime<Utc>,
    pub visibility_filter: Option<Visibility>,
    pub token_budget_override: Option<usize>,
    /// Optional pre-computed query vector (used by tests or upstream fast router).
    pub query_vector: Option<Vec<f32>>,
}

impl RecallQuery {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            now: Utc::now(),
            visibility_filter: None,
            token_budget_override: None,
            query_vector: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecallOutcome {
    pub skipped: bool,
    pub skip_reason: String,
    pub latency_ms: u64,
    pub token_budget_used: usize,
    pub context_block: String,
    pub hits: Vec<RecallSignalBreakdown>,
}

#[derive(Debug, Clone, Default)]
struct CandidateScores {
    entity_type: String,
    entity_id: String,
    fts_rank: Option<usize>,
    vec_rank: Option<usize>,
    graph_score_raw: f64,
    graph_rank: Option<usize>,
    temporal_rank: Option<usize>,
}

pub struct RecallEngine {
    store: MemoryStore,
    embedding: Arc<dyn EmbeddingProvider>,
    cfg: MemoryConfig,
}

impl RecallEngine {
    pub fn new(
        store: MemoryStore,
        embedding: Arc<dyn EmbeddingProvider>,
        cfg: MemoryConfig,
    ) -> Self {
        Self {
            store,
            embedding,
            cfg,
        }
    }

    pub async fn recall(&self, query: &RecallQuery) -> Result<RecallOutcome> {
        let started = Instant::now();
        let trimmed = query.text.trim();

        // Stage 0: 0ms fast-path chitchat / slash-command skip gate
        if is_chitchat_fast_path(trimmed) {
            return Ok(RecallOutcome {
                skipped: true,
                skip_reason: "chitchat_fast_path".to_string(),
                latency_ms: started.elapsed().as_millis() as u64,
                token_budget_used: 0,
                context_block: String::new(),
                hits: Vec::new(),
            });
        }

        // Compute dense vector if embedding provider is active and caller did not supply one.
        let query_vec = if let Some(v) = &query.query_vector {
            Some(v.clone())
        } else if self.embedding.is_enabled() {
            match self.embedding.embed(&[trimmed.to_string()]).await {
                Ok(mut vecs) => vecs.pop(),
                Err(_) => None, // Graceful degradation to zero-vector lexical+graph mode
            }
        } else {
            None
        };

        let terms = extract_query_terms(trimmed);
        let budget = query
            .token_budget_override
            .unwrap_or(self.cfg.recall_token_budget);
        let now = query.now;
        let vis_filter = query.visibility_filter;

        let (context_block, hits, used_tokens) = self.store.with_conn(|conn| {
            let mut candidates: HashMap<(String, String), CandidateScores> = HashMap::new();

            // Signal 1: FTS5 trigram + CJK 2-char lexical search
            let fts_ranked = lexical_signal(conn, trimmed, &terms)?;
            for (idx, (etype, eid)) in fts_ranked.into_iter().enumerate() {
                let entry = candidates
                    .entry((etype.clone(), eid.clone()))
                    .or_insert_with(|| CandidateScores {
                        entity_type: etype,
                        entity_id: eid,
                        ..Default::default()
                    });
                entry.fts_rank = Some(idx + 1);
            }

            // Signal 2: sqlite-vec dense vector KNN search
            if let Some(vec) = &query_vec {
                let vec_ranked = vector_signal(conn, vec, 12)?;
                for (idx, (etype, eid)) in vec_ranked.into_iter().enumerate() {
                    let entry = candidates
                        .entry((etype.clone(), eid.clone()))
                        .or_insert_with(|| CandidateScores {
                            entity_type: etype,
                            entity_id: eid,
                            ..Default::default()
                        });
                    entry.vec_rank = Some(idx + 1);
                }
            }

            // Signal 3: SQLite 1-2 hop concept / entity / trigger graph traversal
            let graph_ranked = graph_signal(conn, trimmed, &terms)?;
            for (idx, (etype, eid, raw_w)) in graph_ranked.into_iter().enumerate() {
                let entry = candidates
                    .entry((etype.clone(), eid.clone()))
                    .or_insert_with(|| CandidateScores {
                        entity_type: etype,
                        entity_id: eid,
                        ..Default::default()
                    });
                entry.graph_rank = Some(idx + 1);
                entry.graph_score_raw = raw_w;
            }

            // Signal 4: Active temporal / foresight window boost (only when query has topic overlap)
            let temporal_ranked = temporal_foresight_signal(conn, &terms, now)?;
            for (idx, (etype, eid)) in temporal_ranked.into_iter().enumerate() {
                let entry = candidates
                    .entry((etype.clone(), eid.clone()))
                    .or_insert_with(|| CandidateScores {
                        entity_type: etype,
                        entity_id: eid,
                        ..Default::default()
                    });
                entry.temporal_rank = Some(idx + 1);
            }

            // Hydrate, enforce bi-temporal validity & visibility ACL, compute weighted RRF * Salience
            let mut scored_items: Vec<HydratedItem> = Vec::new();
            for cand in candidates.into_values() {
                let Some(item) = hydrate_and_validate(
                    conn,
                    &cand.entity_type,
                    &cand.entity_id,
                    now,
                    vis_filter,
                )?
                else {
                    continue;
                };

                let fts_s = cand
                    .fts_rank
                    .map(|r| self.cfg.rrf_weight_fts / (RRF_K + r as f64))
                    .unwrap_or(0.0);
                let vec_s = cand
                    .vec_rank
                    .map(|r| self.cfg.rrf_weight_vec / (RRF_K + r as f64))
                    .unwrap_or(0.0);
                let graph_s = cand
                    .graph_rank
                    .map(|r| {
                        let base = self.cfg.rrf_weight_graph / (RRF_K + r as f64);
                        base * cand.graph_score_raw.clamp(0.5, 2.0)
                    })
                    .unwrap_or(0.0);
                let temp_s = cand
                    .temporal_rank
                    .map(|r| self.cfg.rrf_weight_temporal / (RRF_K + r as f64))
                    .unwrap_or(0.0);

                let rrf_sum = fts_s + vec_s + graph_s + temp_s;
                let constraint_bonus = if item.decay_exempt { 1.15 } else { 1.0 };
                let scene_bonus = if item.layer == "L2" { 1.12 } else { 1.0 };
                let final_score = rrf_sum * item.salience * constraint_bonus * scene_bonus;

                // Filter weak noise so unrelated queries cleanly abstain
                if final_score < 0.010 {
                    continue;
                }

                scored_items.push(HydratedItem {
                    breakdown: RecallSignalBreakdown {
                        target_uri: item.uri.clone(),
                        title: item.title.clone(),
                        layer: item.layer.clone(),
                        fts_score: round4(fts_s),
                        vec_score: round4(vec_s),
                        graph_score: round4(graph_s),
                        temporal_score: round4(temp_s),
                        salience: round4(item.salience),
                        final_score: round4(final_score),
                    },
                    ..item
                });
            }

            scored_items.sort_by(|a, b| {
                b.breakdown
                    .final_score
                    .partial_cmp(&a.breakdown.final_score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });

            // Progressive disclosure packing within strict token budget:
            // Prioritize L2 Scenes first and skip redundant L1 atoms already synthesized inside an included L2 Scene.
            let mut included_sections: Vec<String> = Vec::new();
            let mut included_hits: Vec<RecallSignalBreakdown> = Vec::new();
            let mut covered_atom_ids: HashSet<String> = HashSet::new();
            let mut used_tokens = 0usize;
            let now_iso = now.to_rfc3339();

            for item in scored_items {
                if item.entity_type == "atom"
                    && !item.decay_exempt
                    && covered_atom_ids.contains(&item.entity_id)
                {
                    continue;
                }
                let block_tokens = estimate_tokens(&item.rendered_block);
                if used_tokens + block_tokens > budget && !included_sections.is_empty() {
                    continue;
                }
                used_tokens += block_tokens;
                included_sections.push(item.rendered_block);
                included_hits.push(item.breakdown);
                for aid in item.covered_atom_ids {
                    covered_atom_ids.insert(aid);
                }

                // Reinforce recalled atom/scene against Ebbinghaus decay
                if item.entity_type == "atom" {
                    let _ = conn.execute(
                        "UPDATE memory_atoms
                         SET access_count = access_count + 1,
                             last_referenced_at = ?1,
                             salience = MIN(2.0, salience + 0.05)
                         WHERE id = ?2",
                        params![now_iso, item.entity_id],
                    );
                } else if item.entity_type == "scene" {
                    let _ = conn.execute(
                        "UPDATE memory_scenes SET last_referenced_at = ?1 WHERE id = ?2",
                        params![now_iso, item.entity_id],
                    );
                }

                if included_hits.len() >= 8 {
                    break;
                }
            }

            Ok((included_sections.join("\n\n"), included_hits, used_tokens))
        })?;

        Ok(RecallOutcome {
            skipped: false,
            skip_reason: if hits.is_empty() {
                "no_relevant_match".to_string()
            } else {
                "matched".to_string()
            },
            latency_ms: started.elapsed().as_millis() as u64,
            token_budget_used: used_tokens,
            context_block,
            hits,
        })
    }
}

struct HydratedItem {
    entity_type: String,
    entity_id: String,
    uri: String,
    title: String,
    layer: String,
    salience: f64,
    decay_exempt: bool,
    rendered_block: String,
    covered_atom_ids: Vec<String>,
    breakdown: RecallSignalBreakdown,
}

fn hydrate_and_validate(
    conn: &Connection,
    entity_type: &str,
    entity_id: &str,
    now: DateTime<Utc>,
    vis_filter: Option<Visibility>,
) -> Result<Option<HydratedItem>> {
    let empty_bd = RecallSignalBreakdown {
        target_uri: String::new(),
        title: String::new(),
        layer: String::new(),
        fts_score: 0.0,
        vec_score: 0.0,
        graph_score: 0.0,
        temporal_score: 0.0,
        salience: 1.0,
        final_score: 0.0,
    };

    if entity_type == "scene" {
        let Some(scene): Option<MemoryScene> = conn
            .query_row(
                "SELECT id, uri, title, abstract_text, overview_text, atom_ids_json, visibility, updated_at
                 FROM memory_scenes WHERE id = ?1",
                params![entity_id],
                row_to_scene,
            )
            .optional()?
        else {
            return Ok(None);
        };
        if let Some(req_vis) = vis_filter
            && scene.visibility != req_vis
        {
            return Ok(None);
        }
        let rendered = format!(
            "[L2 Scene | {} | {}]\n{}",
            scene.uri, scene.title, scene.overview_text
        );
        return Ok(Some(HydratedItem {
            entity_type: "scene".to_string(),
            entity_id: scene.id,
            uri: scene.uri,
            title: scene.title,
            layer: "L2".to_string(),
            salience: 1.25,
            decay_exempt: false,
            rendered_block: rendered,
            covered_atom_ids: scene.atom_ids,
            breakdown: empty_bd,
        }));
    }

    if entity_type == "atom" {
        let Some(atom): Option<MemoryAtom> = fetch_atom_by_id(conn, entity_id)? else {
            return Ok(None);
        };
        if atom.superseded_by.is_some() {
            return Ok(None);
        }
        if !is_temporally_valid(&atom, now) {
            return Ok(None);
        }
        if let Some(req_vis) = vis_filter
            && atom.visibility != req_vis
        {
            return Ok(None);
        }
        let badge = if atom.decay_exempt {
            format!("L1 {} · HARD_CONSTRAINT", atom.kind.as_str())
        } else {
            format!("L1 {}", atom.kind.as_str())
        };
        let uri = format!("nova://atoms/{}", atom.id);
        let rendered = format!("[{badge} | {uri} | {}]\n{}", atom.subject, atom.content);
        return Ok(Some(HydratedItem {
            entity_type: "atom".to_string(),
            entity_id: atom.id,
            uri,
            title: atom.subject,
            layer: "L1".to_string(),
            salience: atom.salience,
            decay_exempt: atom.decay_exempt,
            rendered_block: rendered,
            covered_atom_ids: Vec::new(),
            breakdown: empty_bd,
        }));
    }

    // L0 imported archive turns (strictly private; never exposed to Visibility::Shared MCP clients)
    if entity_type == "archive" {
        if vis_filter == Some(Visibility::Shared) {
            return Ok(None);
        }
        let row: Option<(String, String, Option<String>)> = conn
            .query_row(
                "SELECT conversation_title, content, turn_timestamp FROM archived_turns WHERE id = ?1",
                params![entity_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((title, content, ts)) = row else {
            return Ok(None);
        };
        let uri = format!("nova://archive/{entity_id}");
        let snippet: String = content.chars().take(360).collect();
        let date_tag = ts
            .as_deref()
            .and_then(|s| s.get(..10))
            .unwrap_or("archived");
        let rendered = format!("[L0 Archive ({date_tag}) | {uri} | {title}]\n{snippet}");
        return Ok(Some(HydratedItem {
            entity_type: "archive".to_string(),
            entity_id: entity_id.to_string(),
            uri,
            title,
            layer: "L0".to_string(),
            salience: 0.85,
            decay_exempt: false,
            rendered_block: rendered,
            covered_atom_ids: Vec::new(),
            breakdown: empty_bd,
        }));
    }

    // Structured life_index domain tables (private by default unless visibility filter allows all)
    if vis_filter == Some(Visibility::Shared) {
        return Ok(None);
    }
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT title, body FROM kb_fts WHERE entity_type = ?1 AND entity_id = ?2 LIMIT 1",
            params![entity_type, entity_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((title, body)) = row else {
        return Ok(None);
    };
    let uri = format!("nova://kb/{entity_type}/{entity_id}");
    let rendered = format!("[L1 Domain:{entity_type} | {uri} | {title}]\n{body}");
    Ok(Some(HydratedItem {
        entity_type: entity_type.to_string(),
        entity_id: entity_id.to_string(),
        uri,
        title,
        layer: "L1".to_string(),
        salience: 1.0,
        decay_exempt: false,
        rendered_block: rendered,
        covered_atom_ids: Vec::new(),
        breakdown: empty_bd,
    }))
}

fn is_temporally_valid(atom: &MemoryAtom, now: DateTime<Utc>) -> bool {
    if let Some(valid_to) = &atom.valid_to
        && let Ok(dt) = DateTime::parse_from_rfc3339(valid_to)
        && dt.with_timezone(&Utc) < now
    {
        return false;
    }
    true
}

fn lexical_signal(
    conn: &Connection,
    raw_query: &str,
    terms: &[String],
) -> Result<Vec<(String, String)>> {
    let mut scores: HashMap<(String, String), f64> = HashMap::new();

    // 1. Direct FTS5 trigram BM25 search for terms >= 3 chars
    let mut fts_terms: Vec<String> = terms
        .iter()
        .filter(|t| t.chars().count() >= 3)
        .cloned()
        .collect();
    if raw_query.chars().count() >= 3 && raw_query.chars().count() <= 24 {
        fts_terms.push(raw_query.to_string());
    }
    for term in fts_terms.iter().take(12) {
        let escaped = format!("\"{}\"", term.replace('"', "\"\""));
        let mut stmt = conn.prepare(
            "SELECT entity_type, entity_id, bm25(kb_fts) AS rank
             FROM kb_fts WHERE kb_fts MATCH ?1 ORDER BY rank LIMIT 10",
        )?;
        if let Ok(rows) = stmt.query_map(params![escaped], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, f64>(2)?,
            ))
        }) {
            for row in rows.flatten() {
                let bonus = 1.5 / (1.0 + row.2.abs());
                *scores.entry((row.0, row.1)).or_insert(0.0) += bonus;
            }
        }
    }

    // 2. Short-token (2-char CJK / alphanumeric like "K1", "跑步", "腰靠", "体检") exact substring fallback
    for term in terms.iter().filter(|t| t.chars().count() == 2).take(14) {
        let pat = format!("%{term}%");
        let mut stmt = conn.prepare(
            "SELECT entity_type, entity_id FROM kb_fts
             WHERE title LIKE ?1 OR body LIKE ?1 OR tags LIKE ?1 LIMIT 10",
        )?;
        if let Ok(rows) = stmt.query_map(params![pat], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        }) {
            for row in rows.flatten() {
                *scores.entry(row).or_insert(0.0) += 1.0;
            }
        }
    }

    let mut ranked: Vec<((String, String), f64)> = scores.into_iter().collect();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    Ok(ranked.into_iter().take(15).map(|(k, _)| k).collect())
}

fn vector_signal(conn: &Connection, query_vec: &[f32], k: usize) -> Result<Vec<(String, String)>> {
    let has_vec: bool = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='memory_vec'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;
    if !has_vec || query_vec.is_empty() {
        return Ok(Vec::new());
    }
    let qbytes = f32_slice_to_le_bytes(query_vec);
    let mut stmt = match conn.prepare(
        "SELECT r.entity_type, r.entity_id, v.distance
         FROM (SELECT rowid, distance FROM memory_vec WHERE embedding MATCH ?1 AND k = ?2) v
         JOIN vec_registry r ON r.vec_rowid = v.rowid
         ORDER BY v.distance ASC",
    ) {
        Ok(s) => s,
        Err(_) => return Ok(Vec::new()),
    };
    let mut out = Vec::new();
    let rows = stmt.query_map(params![qbytes, k as i64], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    for row in rows.flatten() {
        out.push(row);
    }
    Ok(out)
}

/// 1-2 hop SQLite trigger & Zettelkasten graph traversal using indexed `source_key` / `target_id` lookups
/// instead of full-table scans or error-prone substring matching.
fn graph_signal(
    conn: &Connection,
    raw_query: &str,
    terms: &[String],
) -> Result<Vec<(String, String, f64)>> {
    let mut lookup_keys: Vec<String> = Vec::new();
    let mut seen_keys: HashSet<String> = HashSet::new();

    let mut push_key = |k: &str| {
        let trimmed = k.trim();
        if trimmed.chars().count() < 2 {
            return;
        }
        let lower = trimmed.to_lowercase();
        if is_stopword(&lower) {
            return;
        }
        if seen_keys.insert(lower) {
            lookup_keys.push(trimmed.to_string());
        }
    };

    for t in terms {
        push_key(t);
    }

    // Also include adjacent 2-word ASCII bigrams (e.g. "green tea", "pad thai", "deep work")
    // so multi-word trigger edges match accurately without scanning the entire edges table.
    let ascii_words: Vec<&str> = raw_query
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
        .map(|w| w.trim_matches(|c| c == '-' || c == '_'))
        .filter(|w| w.len() >= 2)
        .collect();
    for win in ascii_words.windows(2).take(24) {
        let bigram = format!("{} {}", win[0], win[1]);
        push_key(&bigram);
    }

    if lookup_keys.is_empty() {
        return Ok(Vec::new());
    }
    lookup_keys.truncate(96);

    // Hop 1: indexed exact case-insensitive lookup on memory_edges(source_key COLLATE NOCASE)
    let placeholders = (1..=lookup_keys.len())
        .map(|i| format!("?{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    let hop1_sql = format!(
        "SELECT target_type, target_id, weight
         FROM memory_edges
         WHERE relation != 'synthesizes' AND source_key IN ({placeholders})"
    );
    let mut hop1_stmt = conn.prepare(&hop1_sql)?;
    let hop1_params: Vec<&dyn rusqlite::ToSql> = lookup_keys
        .iter()
        .map(|s| s as &dyn rusqlite::ToSql)
        .collect();

    let mut scores: HashMap<(String, String), f64> = HashMap::new();
    let mut hop1_weights: HashMap<String, f64> = HashMap::new();

    let hop1_rows = hop1_stmt.query_map(hop1_params.as_slice(), |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, f64>(2)?,
        ))
    })?;
    for row in hop1_rows.flatten() {
        let (ttype, tid, weight) = row;
        *scores.entry((ttype, tid.clone())).or_insert(0.0) += weight;
        *hop1_weights.entry(tid).or_insert(0.0) += weight;
    }

    if !hop1_weights.is_empty() {
        let hop1_ids: Vec<String> = hop1_weights.keys().take(48).cloned().collect();
        let hop2_ph = (1..=hop1_ids.len())
            .map(|i| format!("?{i}"))
            .collect::<Vec<_>>()
            .join(", ");
        let hop2_params: Vec<&dyn rusqlite::ToSql> =
            hop1_ids.iter().map(|s| s as &dyn rusqlite::ToSql).collect();

        // Hop 2A: outgoing edges from triggered nodes (e.g. L2 Scene -> synthesized L1 atoms) via idx_edges_source
        let out_sql = format!(
            "SELECT source_key, target_type, target_id, weight
             FROM memory_edges
             WHERE source_key IN ({hop2_ph})"
        );
        let mut out_stmt = conn.prepare(&out_sql)?;
        let out_rows = out_stmt.query_map(hop2_params.as_slice(), |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, f64>(3)?,
            ))
        })?;
        for (src, ttype, tid, weight) in out_rows.flatten() {
            if let Some(&hop1_w) = hop1_weights.get(&src) {
                let w = hop1_w * weight * 0.65;
                *scores.entry((ttype, tid)).or_insert(0.0) += w;
            }
        }

        // Hop 2B: reverse synthesizes edges (triggered L1 atom -> parent L2 Scene) via idx_edges_target
        let in_sql = format!(
            "SELECT source_key, target_id, weight
             FROM memory_edges
             WHERE target_type = 'atom' AND relation = 'synthesizes' AND target_id IN ({hop2_ph})"
        );
        let mut in_stmt = conn.prepare(&in_sql)?;
        let in_rows = in_stmt.query_map(hop2_params.as_slice(), |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, f64>(2)?,
            ))
        })?;
        for (scene_id, atom_id, weight) in in_rows.flatten() {
            if let Some(&hop1_w) = hop1_weights.get(&atom_id) {
                let w = hop1_w * weight * 0.80;
                *scores.entry(("scene".to_string(), scene_id)).or_insert(0.0) += w;
            }
        }
    }

    let mut ranked: Vec<(String, String, f64)> =
        scores.into_iter().map(|((t, id), w)| (t, id, w)).collect();
    ranked.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    ranked.truncate(12);
    Ok(ranked)
}

fn temporal_foresight_signal(
    conn: &Connection,
    terms: &[String],
    now: DateTime<Utc>,
) -> Result<Vec<(String, String)>> {
    let mut stmt = conn.prepare(
        "SELECT id, subject, content, tags_json, valid_from, valid_to
         FROM memory_atoms
         WHERE kind = 'foresight' AND superseded_by IS NULL",
    )?;
    let mut out = Vec::new();
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, Option<String>>(5)?,
        ))
    })?;
    for (id, subject, content, tags_json, valid_from, valid_to) in rows.flatten() {
        let starts_ok = DateTime::parse_from_rfc3339(&valid_from)
            .map(|d| d.with_timezone(&Utc) <= now)
            .unwrap_or(true);
        let ends_ok = valid_to
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&Utc) >= now)
            .unwrap_or(true);
        if !(starts_ok && ends_ok) {
            continue;
        }
        let haystack = format!("{subject} {content} {tags_json}").to_lowercase();
        if terms
            .iter()
            .any(|t| t.chars().count() >= 2 && haystack.contains(&t.to_lowercase()))
        {
            out.push(("atom".to_string(), id));
        }
    }
    Ok(out)
}

pub fn is_chitchat_fast_path(text: &str) -> bool {
    let clean = text
        .trim()
        .trim_matches(|c: char| c.is_ascii_punctuation() || "。，！？、～…".contains(c));
    if clean.is_empty() || clean.starts_with('/') {
        return true;
    }
    let lower = clean.to_lowercase();
    const TRIVIAL: &[&str] = &[
        "好",
        "好的",
        "收到",
        "好的收到",
        "明白",
        "了解",
        "行",
        "可以",
        "嗯",
        "嗯嗯",
        "哈哈",
        "哈哈哈",
        "谢谢",
        "多谢",
        "ok",
        "okay",
        "thanks",
        "thank you",
        "thx",
        "got it",
        "got it thanks",
        "got it, thanks",
        "ok thanks",
        "okay thanks",
        "sounds good",
        "sure",
        "yes",
        "no",
        "hi",
        "hello",
        "你好",
        "在吗",
    ];
    if TRIVIAL.contains(&lower.as_str()) {
        return true;
    }
    clean.chars().count() <= 2 && !clean.chars().any(|c| c.is_ascii_digit())
}

const STOP_TERMS: &[&str] = &[
    "什么",
    "怎么",
    "如何",
    "可以",
    "这个",
    "那个",
    "一下",
    "我们",
    "你们",
    "他们",
    "今天",
    "今晚",
    "明天",
    "现在",
    "之前",
    "以后",
    "需要",
    "重点",
    "注意",
    "有什么",
    "是什么",
    "怎么看",
    "为什么",
    "是不是",
    "有没有",
    "一下吧",
    "the",
    "and",
    "for",
    "with",
    "that",
    "this",
    "from",
    "what",
    "how",
    "are",
    "you",
    "can",
    "not",
    "but",
    "use",
    "to",
    "in",
    "on",
    "at",
    "of",
    "is",
    "it",
    "be",
    "as",
    "or",
    "by",
    "an",
    "we",
    "us",
    "my",
    "me",
    "do",
    "so",
    "if",
    "up",
    "no",
    "any",
    "some",
    "should",
    "would",
    "could",
    "about",
    "there",
    "their",
    "they",
    "them",
    "have",
    "has",
    "had",
    "been",
    "were",
    "was",
    "will",
    "just",
    "more",
    "than",
    "then",
    "into",
    "over",
    "also",
    "your",
    "our",
    "out",
    "all",
    "new",
    "get",
    "got",
    "after",
    "before",
    "because",
    "actually",
    "switched",
    "usually",
    "prefer",
    "never",
    "always",
    "rule",
    "hard",
    "when",
    "looking",
    "tonight",
    "today",
    "tomorrow",
];

pub fn is_stopword(word: &str) -> bool {
    let lower = word.trim().to_lowercase();
    STOP_TERMS.contains(&lower.as_str())
}

pub fn extract_query_terms(text: &str) -> Vec<String> {
    let stop: HashSet<&str> = STOP_TERMS.iter().copied().collect();
    let mut terms: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    let mut push_term = |t: String| {
        let lower = t.to_lowercase();
        if !stop.contains(lower.as_str()) && seen.insert(lower) {
            terms.push(t);
        }
    };

    // 1. Extract ASCII alphanumeric tokens (e.g. K1, Q4, 5km, Rust)
    let mut ascii_buf = String::new();
    let mut cjk_run: Vec<char> = Vec::new();

    let flush_ascii = |buf: &mut String, push: &mut dyn FnMut(String)| {
        if buf.len() >= 2 {
            push(buf.clone());
        }
        buf.clear();
    };
    let flush_cjk = |run: &mut Vec<char>, push: &mut dyn FnMut(String)| {
        let n = run.len();
        if n == 2 {
            let s: String = run.iter().collect();
            push(s);
        } else if n >= 3 {
            for win in run.windows(2) {
                push(win.iter().collect());
            }
            for win in run.windows(3) {
                push(win.iter().collect());
            }
            if n >= 4 {
                for win in run.windows(4) {
                    push(win.iter().collect());
                }
            }
        }
        run.clear();
    };

    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            flush_cjk(&mut cjk_run, &mut push_term);
            ascii_buf.push(ch);
        } else if is_cjk(ch) {
            flush_ascii(&mut ascii_buf, &mut push_term);
            cjk_run.push(ch);
        } else {
            flush_ascii(&mut ascii_buf, &mut push_term);
            flush_cjk(&mut cjk_run, &mut push_term);
        }
    }
    flush_ascii(&mut ascii_buf, &mut push_term);
    flush_cjk(&mut cjk_run, &mut push_term);

    terms
}

fn is_cjk(ch: char) -> bool {
    matches!(ch as u32, 0x4E00..=0x9FFF | 0x3400..=0x4DBF)
}

fn round4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embedding::NoopEmbeddingProvider;
    use crate::store::{AtomKind, NewAtomInput};
    use serde_json::json;

    #[tokio::test]
    async fn semantic_bridge_and_vector_recall_fuse_cleanly() {
        let store = MemoryStore::open_in_memory().unwrap();
        store
            .retain_atom(NewAtomInput {
                id: Some("a_allergy".to_string()),
                kind: AtomKind::Constraint,
                subject: "花生与坚果重度过敏约束".to_string(),
                content:
                    "严禁含花生油、沙爹酱及碎坚果配料的菜品，点餐前必须向餐厅确认后厨交叉污染。"
                        .to_string(),
                tags: vec!["过敏".to_string(), "饮食安全".to_string()],
                confidence: 1.0,
                decay_exempt: true,
                visibility: Visibility::Private,
                valid_from: None,
                valid_to: None,
                supersedes_id: None,
                supersede_reason: None,
                provenance: json!({}),
            })
            .unwrap();
        store
            .upsert_scene(
                "nova://scenes/dining-safety",
                "饮食与聚餐安全场景",
                "外出聚餐、泰餐与东南亚菜系自动关联花生与坚果重度过敏约束",
                "硬约束：存在花生与坚果重度过敏，避开花生油与沙爹酱。",
                &["a_allergy".to_string()],
                &["泰餐".to_string(), "聚餐".to_string(), "dinner".to_string()],
                Visibility::Private,
            )
            .unwrap();

        // Also index a real 4-dim vector into sqlite-vec to exercise KNN fusion end-to-end
        store
            .upsert_embedding("atom", "a_allergy", "test-embed", &[0.9, 0.1, 0.0, 0.0])
            .unwrap();

        let engine = RecallEngine::new(
            store,
            Arc::new(NoopEmbeddingProvider),
            MemoryConfig::default(),
        );
        let mut q = RecallQuery::new("今晚想约朋友吃顿泰餐，有什么推荐吗？");
        q.query_vector = Some(vec![0.88, 0.12, 0.0, 0.0]);
        let res = engine.recall(&q).await.unwrap();

        assert!(!res.skipped);
        assert!(res.context_block.contains("花生"));
        assert!(res.context_block.contains("沙爹酱"));
        // L2 scene covers a_allergy so it should be deduplicated rather than repeated verbatim
        assert_eq!(res.hits[0].layer, "L2");
        assert!(res.hits[0].graph_score > 0.0);
    }

    #[tokio::test]
    async fn chitchat_skips_in_zero_ms() {
        let store = MemoryStore::open_in_memory().unwrap();
        let engine = RecallEngine::new(
            store,
            Arc::new(NoopEmbeddingProvider),
            MemoryConfig::default(),
        );
        let res = engine.recall(&RecallQuery::new("好的收到")).await.unwrap();
        assert!(res.skipped);
        assert_eq!(res.skip_reason, "chitchat_fast_path");
        assert!(res.hits.is_empty());
    }
}
