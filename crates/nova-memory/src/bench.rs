use std::path::Path;
use std::sync::Arc;

use chrono::DateTime;
use nova_core::Result;
use nova_core::config::MemoryConfig;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::embedding::NoopEmbeddingProvider;
use crate::recall::{RecallEngine, RecallQuery};
use crate::store::{AtomKind, MemoryStore, NewAtomInput, Visibility};

#[derive(Debug, Deserialize)]
struct BenchmarkDataset {
    version: String,
    seed_atoms: Vec<SeedAtom>,
    seed_scenes: Vec<SeedScene>,
    #[serde(default)]
    seed_fables: Vec<SeedFable>,
    cases: Vec<EvalCase>,
}

#[derive(Debug, Deserialize)]
struct SeedAtom {
    id: String,
    kind: String,
    subject: String,
    content: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    decay_exempt: bool,
    #[serde(default = "default_one")]
    confidence: f64,
    valid_from: Option<String>,
    valid_to: Option<String>,
    supersedes: Option<String>,
    supersede_reason: Option<String>,
}

fn default_one() -> f64 {
    1.0
}

#[derive(Debug, Deserialize)]
struct SeedScene {
    uri: String,
    title: String,
    abstract_text: String,
    overview_text: String,
    atom_ids: Vec<String>,
    trigger_terms: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct SeedFable {
    date: String,
    concept: String,
    domain: String,
    summary: Option<String>,
}

#[derive(Debug, Deserialize)]
struct EvalCase {
    id: String,
    category: String,
    query: String,
    now: String,
    expect_recall: bool,
    #[serde(default)]
    must_contain_any: Vec<String>,
    #[serde(default)]
    must_also_contain: Vec<String>,
    #[serde(default)]
    must_not_contain: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkCaseResult {
    pub id: String,
    pub category: String,
    pub passed: bool,
    pub latency_ms: u64,
    pub hits_count: usize,
    pub token_budget_used: usize,
    pub failure_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkReport {
    pub dataset_version: String,
    pub total_cases: usize,
    pub passed_cases: usize,
    pub pass_rate_pct: f64,
    pub p50_latency_ms: u64,
    pub p95_latency_ms: u64,
    pub supersessions_audited: usize,
    pub results: Vec<BenchmarkCaseResult>,
}

pub async fn run_memory_benchmark(dataset_path: &Path) -> Result<BenchmarkReport> {
    let raw = std::fs::read_to_string(dataset_path)?;
    let dataset: BenchmarkDataset = serde_json::from_str(&raw)?;

    let store = MemoryStore::open_in_memory()?;
    for a in &dataset.seed_atoms {
        store.retain_atom(NewAtomInput {
            id: Some(a.id.clone()),
            kind: AtomKind::parse(&a.kind)?,
            subject: a.subject.clone(),
            content: a.content.clone(),
            tags: a.tags.clone(),
            confidence: a.confidence,
            decay_exempt: a.decay_exempt,
            visibility: Visibility::Private,
            valid_from: a.valid_from.clone(),
            valid_to: a.valid_to.clone(),
            supersedes_id: a.supersedes.clone(),
            supersede_reason: a.supersede_reason.clone(),
            provenance: json!({"source": "benchmark_fixture"}),
        })?;
    }
    for s in &dataset.seed_scenes {
        store.upsert_scene(
            &s.uri,
            &s.title,
            &s.abstract_text,
            &s.overview_text,
            &s.atom_ids,
            &s.trigger_terms,
            Visibility::Private,
        )?;
    }
    for f in &dataset.seed_fables {
        store.remember_fable(
            &f.date,
            &f.concept,
            &f.domain,
            f.summary.as_deref(),
            None,
            std::slice::from_ref(&f.domain),
        )?;
    }

    let engine = RecallEngine::new(
        store.clone(),
        Arc::new(NoopEmbeddingProvider),
        MemoryConfig::default(),
    );

    let mut results = Vec::with_capacity(dataset.cases.len());
    let mut latencies = Vec::with_capacity(dataset.cases.len());
    let mut passed_cases = 0usize;

    for case in &dataset.cases {
        let now = DateTime::parse_from_rfc3339(&case.now)
            .map(|d| d.with_timezone(&chrono::Utc))
            .unwrap_or_else(|_| chrono::Utc::now());
        let mut q = RecallQuery::new(&case.query);
        q.now = now;
        let out = engine.recall(&q).await?;
        latencies.push(out.latency_ms);

        let mut failure = None;
        let has_hits = !out.hits.is_empty();
        if case.expect_recall && !has_hits {
            failure = Some("expected recall hits, got none".to_string());
        } else if !case.expect_recall && has_hits {
            failure = Some(format!("expected abstention, got {} hits", out.hits.len()));
        }
        if failure.is_none()
            && !case.must_contain_any.is_empty()
            && !case
                .must_contain_any
                .iter()
                .any(|needle| out.context_block.contains(needle))
        {
            failure = Some(format!(
                "missing any of {:?} in recalled context",
                case.must_contain_any
            ));
        }
        if failure.is_none() {
            for needle in &case.must_also_contain {
                if !out.context_block.contains(needle) {
                    failure = Some(format!("missing required token '{needle}'"));
                    break;
                }
            }
        }
        if failure.is_none() {
            for forbidden in &case.must_not_contain {
                if out.context_block.contains(forbidden) {
                    failure = Some(format!("forbidden stale/noisy token '{forbidden}' leaked"));
                    break;
                }
            }
        }

        let passed = failure.is_none();
        if passed {
            passed_cases += 1;
        }
        results.push(BenchmarkCaseResult {
            id: case.id.clone(),
            category: case.category.clone(),
            passed,
            latency_ms: out.latency_ms,
            hits_count: out.hits.len(),
            token_budget_used: out.token_budget_used,
            failure_reason: failure,
        });
    }

    latencies.sort_unstable();
    let p50 = percentile(&latencies, 0.50);
    let p95 = percentile(&latencies, 0.95);
    let total = results.len();
    let pass_rate_pct = if total == 0 {
        100.0
    } else {
        ((passed_cases as f64) * 1000.0 / (total as f64)).round() / 10.0
    };
    let supersessions_audited = store.list_supersessions(100)?.len();

    Ok(BenchmarkReport {
        dataset_version: dataset.version,
        total_cases: total,
        passed_cases,
        pass_rate_pct,
        p50_latency_ms: p50,
        p95_latency_ms: p95,
        supersessions_audited,
        results,
    })
}

fn percentile(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn synthetic_memory_benchmark_suite_passes_100_percent() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks/memory_eval_dataset.json");
        let report = run_memory_benchmark(&path).await.unwrap();
        assert_eq!(
            report.passed_cases, report.total_cases,
            "benchmark failures: {:?}",
            report.results
        );
        assert!(report.supersessions_audited >= 1);
    }
}
