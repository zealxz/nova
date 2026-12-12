use chrono::{DateTime, Utc};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Result;
use crate::types::{RecallSignalBreakdown, TokenUsage};

pub const TELEMETRY_SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS traces (
    trace_id TEXT PRIMARY KEY,
    thread_id TEXT NOT NULL,
    channel TEXT NOT NULL,
    model_name TEXT NOT NULL,
    started_at TEXT NOT NULL,
    finished_at TEXT,
    status TEXT NOT NULL DEFAULT 'running',
    recall_json TEXT NOT NULL DEFAULT '[]',
    tainted INTEGER NOT NULL DEFAULT 0,
    total_cost_usd REAL NOT NULL DEFAULT 0.0
);

CREATE TABLE IF NOT EXISTS spans (
    span_id TEXT PRIMARY KEY,
    trace_id TEXT NOT NULL,
    parent_span_id TEXT,
    name TEXT NOT NULL,
    started_at TEXT NOT NULL,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    attributes_json TEXT NOT NULL DEFAULT '{}',
    FOREIGN KEY(trace_id) REFERENCES traces(trace_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS token_audits (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    trace_id TEXT NOT NULL,
    span_id TEXT NOT NULL,
    gen_ai_system TEXT NOT NULL,
    model_name TEXT NOT NULL,
    prompt_tokens INTEGER NOT NULL DEFAULT 0,
    completion_tokens INTEGER NOT NULL DEFAULT 0,
    cache_read_tokens INTEGER NOT NULL DEFAULT 0,
    cache_creation_tokens INTEGER NOT NULL DEFAULT 0,
    estimated_cost_usd REAL NOT NULL DEFAULT 0.0,
    recorded_at TEXT NOT NULL,
    FOREIGN KEY(trace_id) REFERENCES traces(trace_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_traces_started ON traces(started_at DESC);
CREATE INDEX IF NOT EXISTS idx_spans_trace ON spans(trace_id);
CREATE INDEX IF NOT EXISTS idx_token_audits_trace ON token_audits(trace_id);
"#;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpanRecord {
    pub span_id: String,
    pub trace_id: String,
    pub parent_span_id: Option<String>,
    pub name: String,
    pub started_at: DateTime<Utc>,
    pub duration_ms: u64,
    pub attributes: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenAuditRecord {
    pub trace_id: String,
    pub span_id: String,
    pub gen_ai_system: String,
    pub model_name: String,
    pub usage: TokenUsage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceSummary {
    pub trace_id: String,
    pub thread_id: String,
    pub channel: String,
    pub model_name: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub status: String,
    pub tainted: bool,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_hit_pct: f64,
    pub total_cost_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurnXRay {
    pub summary: TraceSummary,
    pub recall_hits: Vec<RecallSignalBreakdown>,
    pub spans: Vec<SpanRecord>,
}

/// Local-first OpenTelemetry GenAI Semantic Convention recorder stored directly in SQLite.
pub struct TraceRecorder;

impl TraceRecorder {
    pub fn init_schema(conn: &Connection) -> Result<()> {
        conn.execute_batch(TELEMETRY_SCHEMA_SQL)?;
        Ok(())
    }

    pub fn start_trace(
        conn: &Connection,
        trace_id: &str,
        thread_id: &str,
        channel: &str,
        model_name: &str,
    ) -> Result<()> {
        conn.execute(
            "INSERT INTO traces(trace_id, thread_id, channel, model_name, started_at, status)
             VALUES (?1, ?2, ?3, ?4, ?5, 'running')",
            params![
                trace_id,
                thread_id,
                channel,
                model_name,
                Utc::now().to_rfc3339()
            ],
        )?;
        Ok(())
    }

    pub fn record_span(conn: &Connection, span: &SpanRecord) -> Result<()> {
        let attrs = serde_json::to_string(&span.attributes)?;
        conn.execute(
            "INSERT INTO spans(span_id, trace_id, parent_span_id, name, started_at, duration_ms, attributes_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                span.span_id,
                span.trace_id,
                span.parent_span_id,
                span.name,
                span.started_at.to_rfc3339(),
                span.duration_ms as i64,
                attrs
            ],
        )?;
        Ok(())
    }

    pub fn record_token_audit(conn: &Connection, audit: &TokenAuditRecord) -> Result<()> {
        conn.execute(
            "INSERT INTO token_audits(
                trace_id, span_id, gen_ai_system, model_name,
                prompt_tokens, completion_tokens, cache_read_tokens, cache_creation_tokens,
                estimated_cost_usd, recorded_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                audit.trace_id,
                audit.span_id,
                audit.gen_ai_system,
                audit.model_name,
                audit.usage.prompt_tokens as i64,
                audit.usage.completion_tokens as i64,
                audit.usage.cache_read_tokens as i64,
                audit.usage.cache_creation_tokens as i64,
                audit.usage.estimated_cost_usd,
                Utc::now().to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn finish_trace(
        conn: &Connection,
        trace_id: &str,
        status: &str,
        tainted: bool,
        recall_hits: &[RecallSignalBreakdown],
        total_cost_usd: f64,
    ) -> Result<()> {
        let recall_json = serde_json::to_string(recall_hits)?;
        conn.execute(
            "UPDATE traces
             SET finished_at = ?1, status = ?2, tainted = ?3, recall_json = ?4, total_cost_usd = ?5
             WHERE trace_id = ?6",
            params![
                Utc::now().to_rfc3339(),
                status,
                if tainted { 1 } else { 0 },
                recall_json,
                total_cost_usd,
                trace_id
            ],
        )?;
        Ok(())
    }

    pub fn list_recent_traces(conn: &Connection, limit: usize) -> Result<Vec<TraceSummary>> {
        let mut stmt = conn.prepare(
            "SELECT
                t.trace_id, t.thread_id, t.channel, t.model_name, t.started_at, t.finished_at,
                t.status, t.tainted, t.total_cost_usd,
                COALESCE(SUM(a.prompt_tokens), 0),
                COALESCE(SUM(a.completion_tokens), 0),
                COALESCE(SUM(a.cache_read_tokens), 0)
             FROM traces t
             LEFT JOIN token_audits a ON t.trace_id = a.trace_id
             GROUP BY t.trace_id
             ORDER BY t.started_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| {
            let prompt = r.get::<_, i64>(9)? as u64;
            let comp = r.get::<_, i64>(10)? as u64;
            let cached = r.get::<_, i64>(11)? as u64;
            let pct = if prompt == 0 {
                0.0
            } else {
                ((cached as f64) * 100.0 / (prompt as f64) * 10.0).round() / 10.0
            };
            Ok(TraceSummary {
                trace_id: r.get(0)?,
                thread_id: r.get(1)?,
                channel: r.get(2)?,
                model_name: r.get(3)?,
                started_at: r.get(4)?,
                finished_at: r.get(5)?,
                status: r.get(6)?,
                tainted: r.get::<_, i64>(7)? != 0,
                total_cost_usd: r.get(8)?,
                prompt_tokens: prompt,
                completion_tokens: comp,
                cache_read_tokens: cached,
                cache_hit_pct: pct,
            })
        })?;
        let mut out = Vec::new();
        for item in rows {
            out.push(item?);
        }
        Ok(out)
    }

    pub fn get_turn_xray(conn: &Connection, trace_id: &str) -> Result<Option<TurnXRay>> {
        let traces = Self::list_recent_traces(conn, 200)?;
        let Some(summary) = traces.into_iter().find(|t| t.trace_id == trace_id) else {
            return Ok(None);
        };
        let recall_raw: String = conn.query_row(
            "SELECT recall_json FROM traces WHERE trace_id = ?1",
            params![trace_id],
            |r| r.get(0),
        )?;
        let recall_hits: Vec<RecallSignalBreakdown> =
            serde_json::from_str(&recall_raw).unwrap_or_default();

        let mut stmt = conn.prepare(
            "SELECT span_id, trace_id, parent_span_id, name, started_at, duration_ms, attributes_json
             FROM spans WHERE trace_id = ?1 ORDER BY started_at ASC",
        )?;
        let rows = stmt.query_map(params![trace_id], |r| {
            let started_str: String = r.get(4)?;
            let attrs_str: String = r.get(6)?;
            Ok(SpanRecord {
                span_id: r.get(0)?,
                trace_id: r.get(1)?,
                parent_span_id: r.get(2)?,
                name: r.get(3)?,
                started_at: DateTime::parse_from_rfc3339(&started_str)
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
                duration_ms: r.get::<_, i64>(5)? as u64,
                attributes: serde_json::from_str(&attrs_str).unwrap_or(Value::Null),
            })
        })?;
        let mut spans = Vec::new();
        for s in rows {
            spans.push(s?);
        }
        Ok(Some(TurnXRay {
            summary,
            recall_hits,
            spans,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn records_and_computes_cache_hit_ratio_in_xray() {
        let conn = Connection::open_in_memory().unwrap();
        TraceRecorder::init_schema(&conn).unwrap();
        TraceRecorder::start_trace(&conn, "tr_1", "main", "web_studio", "glm-5.4").unwrap();
        TraceRecorder::record_span(
            &conn,
            &SpanRecord {
                span_id: "sp_recall".to_string(),
                trace_id: "tr_1".to_string(),
                parent_span_id: None,
                name: "pre_turn_recall".to_string(),
                started_at: Utc::now(),
                duration_ms: 14,
                attributes: json!({"hits": 2}),
            },
        )
        .unwrap();
        TraceRecorder::record_token_audit(
            &conn,
            &TokenAuditRecord {
                trace_id: "tr_1".to_string(),
                span_id: "sp_llm".to_string(),
                gen_ai_system: "zai".to_string(),
                model_name: "glm-5.4".to_string(),
                usage: TokenUsage {
                    prompt_tokens: 4000,
                    completion_tokens: 320,
                    cache_read_tokens: 3440,
                    cache_creation_tokens: 560,
                    estimated_cost_usd: 0.004,
                },
            },
        )
        .unwrap();
        TraceRecorder::finish_trace(&conn, "tr_1", "ok", false, &[], 0.004).unwrap();

        let xray = TraceRecorder::get_turn_xray(&conn, "tr_1")
            .unwrap()
            .unwrap();
        assert_eq!(xray.summary.cache_hit_pct, 86.0);
        assert_eq!(xray.spans.len(), 1);
    }
}
