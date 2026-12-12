use std::collections::HashMap;

use chrono::{DateTime, Utc};
use nova_core::Result;
use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::store::{MemoryAtom, MemoryStore, Visibility};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReflectReport {
    pub decayed_atoms: usize,
    pub immune_constraints: usize,
    pub scenes_updated: usize,
    pub proposals_created: usize,
    pub ran_at: String,
}

/// Sleep-time Reflect engine:
/// 1. Applies Ebbinghaus salience decay (permanently exempting `decay_exempt = true` hard constraints).
/// 2. Incrementally clusters high-salience L1 atoms into coherent L2 Living MemScenes.
/// 3. Proposes auditable L3 Hot memory diffs without silently mutating `SOUL.md` / `USER.md` / `MEMORY.md`.
pub struct Reflector {
    store: MemoryStore,
    half_life_days: f64,
}

impl Reflector {
    pub fn new(store: MemoryStore, half_life_days: f64) -> Self {
        Self {
            store,
            half_life_days: half_life_days.max(1.0),
        }
    }

    pub fn run_sleep_cycle(&self, now: DateTime<Utc>) -> Result<ReflectReport> {
        let atoms = self.store.list_active_atoms(None, 500)?;
        let mut decayed_atoms = 0usize;
        let mut immune_constraints = 0usize;

        for atom in &atoms {
            if atom.decay_exempt {
                immune_constraints += 1;
                continue;
            }
            let reference_ts = atom
                .last_referenced_at
                .as_deref()
                .unwrap_or(&atom.updated_at);
            let elapsed_days = DateTime::parse_from_rfc3339(reference_ts)
                .map(|dt| {
                    let secs = (now - dt.with_timezone(&Utc)).num_seconds().max(0);
                    secs as f64 / 86_400.0
                })
                .unwrap_or(0.0);

            if elapsed_days < 0.5 {
                continue;
            }

            // Effective half-life lengthens logarithmically with recall reinforcement
            let eff_half_life =
                self.half_life_days * (1.0 + 0.35 * (1.0 + atom.access_count.max(0) as f64).ln());
            let new_salience =
                (atom.salience * 0.5_f64.powf(elapsed_days / eff_half_life)).clamp(0.05, 2.0);
            if (new_salience - atom.salience).abs() > 0.005 {
                self.store.with_conn(|conn| {
                    conn.execute(
                        "UPDATE memory_atoms SET salience = ?1 WHERE id = ?2",
                        params![new_salience, atom.id],
                    )?;
                    Ok(())
                })?;
                decayed_atoms += 1;
            }
        }

        // Group active high-salience atoms by primary tag to synthesize/update L2 Living Scenes
        let mut clusters: HashMap<String, Vec<&MemoryAtom>> = HashMap::new();
        for atom in &atoms {
            if atom.salience < 0.35 && !atom.decay_exempt {
                continue;
            }
            if let Some(primary_tag) = atom.tags.first() {
                clusters
                    .entry(primary_tag.to_lowercase())
                    .or_default()
                    .push(atom);
            }
        }

        let mut scenes_updated = 0usize;
        for (tag, members) in clusters {
            if members.len() < 2 {
                continue;
            }
            let slug: String = tag
                .chars()
                .map(|c| if c.is_alphanumeric() { c } else { '-' })
                .collect();
            let uri = format!("nova://scenes/topic-{slug}");
            if self.store.get_scene_by_uri(&uri)?.is_some() {
                continue;
            }
            let title = format!("主题场景：{tag}");
            let mut atom_ids = Vec::new();
            let mut trigger_terms = vec![tag.clone()];
            let mut overview_lines = Vec::new();
            for (i, a) in members.iter().take(6).enumerate() {
                atom_ids.push(a.id.clone());
                for t in &a.tags {
                    if !trigger_terms.contains(t) {
                        trigger_terms.push(t.clone());
                    }
                }
                let flag = if a.decay_exempt { " [硬约束]" } else { "" };
                overview_lines.push(format!("{}) {}{}：{}", i + 1, a.subject, flag, a.content));
            }
            let abstract_text = format!(
                "汇总关于「{tag}」的 {} 条当前有效记忆与约束。",
                atom_ids.len()
            );
            let overview_text = overview_lines.join("\n");
            let vis = if members.iter().all(|m| m.visibility == Visibility::Shared) {
                Visibility::Shared
            } else {
                Visibility::Private
            };
            self.store.upsert_scene(
                &uri,
                &title,
                &abstract_text,
                &overview_text,
                &atom_ids,
                &trigger_terms,
                vis,
            )?;
            scenes_updated += 1;
        }

        // Propose L3 Hot promotion for frequently referenced constraints (human-approved only)
        let existing_pending = self.store.list_l3_proposals(true)?;
        let mut proposals_created = 0usize;
        for atom in &atoms {
            if atom.decay_exempt && atom.access_count >= 5 {
                let already = existing_pending
                    .iter()
                    .any(|p| p.diff_summary.contains(&atom.subject));
                if !already {
                    self.store.create_l3_proposal(
                        "USER.md",
                        &format!("建议将高频硬约束「{}」提升至 Hot 摘要指针", atom.subject),
                        &format!("- {}：{}", atom.subject, atom.content),
                        &format!(
                            "该硬约束已被召回 {} 次，提升指针可进一步强化稳定触发。",
                            atom.access_count
                        ),
                    )?;
                    proposals_created += 1;
                }
            }
        }

        Ok(ReflectReport {
            decayed_atoms,
            immune_constraints,
            scenes_updated,
            proposals_created,
            ran_at: now.to_rfc3339(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{AtomKind, NewAtomInput};
    use chrono::Duration;
    use serde_json::json;

    #[test]
    fn ebbinghaus_decay_spares_hard_constraints_and_decays_ephemeral_prefs() {
        let store = MemoryStore::open_in_memory().unwrap();
        let past = (Utc::now() - Duration::days(60)).to_rfc3339();
        store
            .retain_atom(NewAtomInput {
                id: Some("hard_1".to_string()),
                kind: AtomKind::Constraint,
                subject: "饮食过敏禁忌".to_string(),
                content: "严禁花生油与坚果配料".to_string(),
                tags: vec!["健康".to_string()],
                confidence: 1.0,
                decay_exempt: true,
                visibility: Visibility::Private,
                valid_from: Some(past.clone()),
                valid_to: None,
                supersedes_id: None,
                supersede_reason: None,
                provenance: json!({}),
            })
            .unwrap();
        store
            .retain_atom(NewAtomInput {
                id: Some("soft_1".to_string()),
                kind: AtomKind::Preference,
                subject: "临时口味".to_string(),
                content: "本周想喝乌龙茶".to_string(),
                tags: vec!["饮品".to_string()],
                confidence: 0.7,
                decay_exempt: false,
                visibility: Visibility::Private,
                valid_from: Some(past.clone()),
                valid_to: None,
                supersedes_id: None,
                supersede_reason: None,
                provenance: json!({}),
            })
            .unwrap();

        // Backdate updated_at for soft_1 to simulate 60 days elapsed
        store
            .with_conn(|conn| {
                conn.execute(
                    "UPDATE memory_atoms SET updated_at = ?1 WHERE id = 'soft_1'",
                    params![past],
                )?;
                Ok(())
            })
            .unwrap();

        let reflector = Reflector::new(store.clone(), 45.0);
        let rep = reflector.run_sleep_cycle(Utc::now()).unwrap();
        assert_eq!(rep.immune_constraints, 1);
        assert_eq!(rep.decayed_atoms, 1);

        let hard = store.get_atom("hard_1").unwrap().unwrap();
        let soft = store.get_atom("soft_1").unwrap().unwrap();
        assert!((hard.salience - 1.0).abs() < 1e-6);
        assert!(soft.salience < 0.5);
    }
}
