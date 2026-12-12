use std::str::FromStr;
use std::sync::Arc;

use chrono::{DateTime, NaiveTime, Timelike, Utc};
use cron::Schedule;
use nova_core::config::SchedulerConfig;
use nova_core::{NovaError, Result};
use nova_memory::MemoryStore;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;

pub const SCHEDULER_SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS scheduler_jobs (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    cron_expr TEXT NOT NULL,
    lane TEXT NOT NULL DEFAULT 'cron' CHECK (lane IN ('interactive','cron','sleep')),
    mode TEXT NOT NULL DEFAULT 'agent' CHECK (mode IN ('agent','script','reflect','health')),
    payload TEXT NOT NULL,
    urgency TEXT NOT NULL DEFAULT 'normal' CHECK (urgency IN ('low','normal','high')),
    enabled INTEGER NOT NULL DEFAULT 1,
    last_run_at TEXT,
    last_status TEXT,
    next_run_at TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS scheduler_runs (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL,
    dedup_key TEXT NOT NULL UNIQUE,
    lane TEXT NOT NULL,
    status TEXT NOT NULL,
    output_preview TEXT,
    deferred_quiet INTEGER NOT NULL DEFAULT 0,
    started_at TEXT NOT NULL,
    finished_at TEXT,
    FOREIGN KEY(job_id) REFERENCES scheduler_jobs(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS foresight_wakeups (
    id TEXT PRIMARY KEY,
    atom_id TEXT NOT NULL,
    trigger_at TEXT NOT NULL,
    summary TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','fired','cancelled')),
    created_at TEXT NOT NULL
);
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionLane {
    Interactive,
    Cron,
    Sleep,
}

impl ExecutionLane {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Interactive => "interactive",
            Self::Cron => "cron",
            Self::Sleep => "sleep",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledJob {
    pub id: String,
    pub name: String,
    pub cron_expr: String,
    pub lane: String,
    pub mode: String,
    pub payload: String,
    pub urgency: String,
    pub enabled: bool,
    pub last_run_at: Option<String>,
    pub last_status: Option<String>,
    pub next_run_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum DispatchVerdict {
    Deliver { text: String },
    SilentDropped,
    DeferredQuietHours,
    DuplicateSkipped,
}

/// SQLite-backed durable scheduler with three isolated execution lanes,
/// `SILENT_OK` drop discipline, `quiet_hours` deferral, and memory `foresight` one-shot wakeups.
pub struct NovaScheduler {
    store: MemoryStore,
    cfg: SchedulerConfig,
    cron_lane: Arc<Semaphore>,
    sleep_lane: Arc<Semaphore>,
}

impl NovaScheduler {
    pub fn new(store: MemoryStore, cfg: SchedulerConfig) -> Result<Self> {
        store.with_conn(init_scheduler_schema)?;
        let cron_permits = cfg.max_concurrent_cron.max(1);
        Ok(Self {
            store,
            cfg,
            cron_lane: Arc::new(Semaphore::new(cron_permits)),
            sleep_lane: Arc::new(Semaphore::new(1)),
        })
    }

    pub fn upsert_job(&self, job: &ScheduledJob) -> Result<()> {
        let next_run = compute_next_run(&job.cron_expr, Utc::now())?;
        let now = Utc::now().to_rfc3339();
        self.store.with_conn(|conn| {
            conn.execute(
                "INSERT INTO scheduler_jobs(id, name, cron_expr, lane, mode, payload, urgency, enabled, next_run_at, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    cron_expr = excluded.cron_expr,
                    lane = excluded.lane,
                    mode = excluded.mode,
                    payload = excluded.payload,
                    urgency = excluded.urgency,
                    enabled = excluded.enabled,
                    next_run_at = excluded.next_run_at",
                params![
                    job.id,
                    job.name,
                    job.cron_expr,
                    job.lane,
                    job.mode,
                    job.payload,
                    job.urgency,
                    if job.enabled { 1 } else { 0 },
                    next_run.to_rfc3339(),
                    now,
                ],
            )?;
            Ok(())
        })
    }

    pub fn seed_default_nova_jobs(&self) -> Result<()> {
        let defaults = vec![
            ScheduledJob {
                id: "nova_daily_fable".to_string(),
                name: "每日寓言（防重复）".to_string(),
                cron_expr: "0 55 8 * * Mon,Wed,Fri".to_string(),
                lane: "cron".to_string(),
                mode: "agent".to_string(),
                payload: "创作一篇跨领域、有画面感的原创短寓言；先调用 memory_fables_check 查重近期概念，完成后写入 fables 表并归档至 Nova Studio。".to_string(),
                urgency: "normal".to_string(),
                enabled: true,
                last_run_at: None,
                last_status: None,
                next_run_at: None,
            },
            ScheduledJob {
                id: "nova_macro_weekly".to_string(),
                name: "大周期宏观指标周报".to_string(),
                cron_expr: "0 10 8 * * Mon".to_string(),
                lane: "cron".to_string(),
                mode: "agent".to_string(),
                payload: "结合一手数据生成大周期宏观指标周报，完整版归档 Nova Studio，推送高信噪比摘要与直链。".to_string(),
                urgency: "normal".to_string(),
                enabled: true,
                last_run_at: None,
                last_status: None,
                next_run_at: None,
            },
            ScheduledJob {
                id: "nova_dalio_tracker".to_string(),
                name: "Dalio 新内容追踪".to_string(),
                cron_expr: "0 15 10 * * Mon,Thu".to_string(),
                lane: "cron".to_string(),
                mode: "agent".to_string(),
                payload: "检索 Ray Dalio 最新访谈、文章与长视频，有实质更新则生成中文高信噪比摘要；若无新内容仅返回 SILENT_OK。".to_string(),
                urgency: "normal".to_string(),
                enabled: true,
                last_run_at: None,
                last_status: None,
                next_run_at: None,
            },
            ScheduledJob {
                id: "nova_weekly_health".to_string(),
                name: "Nova 每周健康与记忆巡检（只读）".to_string(),
                cron_expr: "0 0 20 * * Sun".to_string(),
                lane: "cron".to_string(),
                mode: "health".to_string(),
                payload: "deterministic_readonly_health_check".to_string(),
                urgency: "high".to_string(),
                enabled: true,
                last_run_at: None,
                last_status: None,
                next_run_at: None,
            },
            ScheduledJob {
                id: "nova_sleep_reflect".to_string(),
                name: "睡眠期记忆巩固与衰减（Reflect）".to_string(),
                cron_expr: "0 30 3 * * *".to_string(),
                lane: "sleep".to_string(),
                mode: "reflect".to_string(),
                payload: "sleep_time_reflect_cycle".to_string(),
                urgency: "low".to_string(),
                enabled: true,
                last_run_at: None,
                last_status: None,
                next_run_at: None,
            },
        ];

        for job in &defaults {
            let exists: bool = self.store.with_conn(|conn| {
                Ok(conn.query_row(
                    "SELECT COUNT(*) FROM scheduler_jobs WHERE id = ?1",
                    params![job.id],
                    |r| r.get::<_, i64>(0),
                )? > 0)
            })?;
            if !exists {
                self.upsert_job(job)?;
            }
        }
        Ok(())
    }

    pub fn list_jobs(&self) -> Result<Vec<ScheduledJob>> {
        self.store.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, cron_expr, lane, mode, payload, urgency, enabled, last_run_at, last_status, next_run_at
                 FROM scheduler_jobs ORDER BY id ASC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(ScheduledJob {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    cron_expr: r.get(2)?,
                    lane: r.get(3)?,
                    mode: r.get(4)?,
                    payload: r.get(5)?,
                    urgency: r.get(6)?,
                    enabled: r.get::<_, i64>(7)? != 0,
                    last_run_at: r.get(8)?,
                    last_status: r.get(9)?,
                    next_run_at: r.get(10)?,
                })
            })?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })
    }

    pub fn set_job_enabled(&self, job_id: &str, enabled: bool) -> Result<bool> {
        self.store.with_conn(|conn| {
            let n = conn.execute(
                "UPDATE scheduler_jobs SET enabled = ?1 WHERE id = ?2",
                params![i32::from(enabled), job_id],
            )?;
            Ok(n > 0)
        })
    }

    pub fn trigger_job_now(
        &self,
        job_id: &str,
        decay_half_life_days: f64,
    ) -> Result<serde_json::Value> {
        let job = self
            .list_jobs()?
            .into_iter()
            .find(|j| j.id == job_id)
            .ok_or_else(|| NovaError::Validation(format!("scheduled job '{job_id}' not found")))?;
        let now = Utc::now();
        let (status, summary) = match job.mode.as_str() {
            "reflect" => {
                let reflector =
                    nova_memory::Reflector::new(self.store.clone(), decay_half_life_days);
                let rep = reflector.run_sleep_cycle(now)?;
                (
                    "ok_manual",
                    serde_json::to_value(rep).unwrap_or(serde_json::Value::Null),
                )
            }
            "health" => {
                let stats = self.store.stats()?;
                (
                    "ok_manual",
                    serde_json::json!({
                        "mode": "deterministic_readonly_health_check",
                        "atoms_active": stats.atoms_active,
                        "scenes": stats.scenes,
                        "fts_rows": stats.fts_rows,
                        "supersessions": stats.supersessions,
                    }),
                )
            }
            _ => (
                "queued_manual",
                serde_json::json!({
                    "mode": job.mode,
                    "lane": job.lane,
                    "detail": "Manual trigger recorded; next runner tick will dispatch payload.",
                }),
            ),
        };
        let now_iso = now.to_rfc3339();
        self.store.with_conn(|conn| {
            conn.execute(
                "UPDATE scheduler_jobs SET last_run_at = ?1, last_status = ?2 WHERE id = ?3",
                params![now_iso, status, job_id],
            )?;
            Ok(())
        })?;
        Ok(serde_json::json!({
            "job_id": job.id,
            "name": job.name,
            "status": status,
            "ran_at": now_iso,
            "summary": summary,
        }))
    }

    /// Evaluates whether output should be delivered, silently dropped (`SILENT_OK`), deferred for quiet hours, or skipped as duplicate.
    pub fn evaluate_dispatch(
        &self,
        job_id: &str,
        dedup_key: &str,
        urgency: &str,
        raw_output: &str,
        local_time: NaiveTime,
    ) -> Result<DispatchVerdict> {
        let already_ran: bool = self.store.with_conn(|conn| {
            Ok(conn.query_row(
                "SELECT COUNT(*) FROM scheduler_runs WHERE dedup_key = ?1",
                params![dedup_key],
                |r| r.get::<_, i64>(0),
            )? > 0)
        })?;
        if already_ran {
            return Ok(DispatchVerdict::DuplicateSkipped);
        }

        let trimmed = raw_output.trim();
        if trimmed.is_empty() || trimmed == self.cfg.silent_sentinel {
            self.record_run(job_id, dedup_key, "cron", "silent_ok", None, false)?;
            return Ok(DispatchVerdict::SilentDropped);
        }

        if urgency != "high"
            && is_in_quiet_hours(
                local_time,
                &self.cfg.quiet_hours_start,
                &self.cfg.quiet_hours_end,
            )
        {
            self.record_run(
                job_id,
                dedup_key,
                "cron",
                "deferred_quiet",
                Some(&trimmed.chars().take(180).collect::<String>()),
                true,
            )?;
            return Ok(DispatchVerdict::DeferredQuietHours);
        }

        self.record_run(
            job_id,
            dedup_key,
            "cron",
            "delivered",
            Some(&trimmed.chars().take(180).collect::<String>()),
            false,
        )?;
        Ok(DispatchVerdict::Deliver {
            text: trimmed.to_string(),
        })
    }

    fn record_run(
        &self,
        job_id: &str,
        dedup_key: &str,
        lane: &str,
        status: &str,
        preview: Option<&str>,
        deferred_quiet: bool,
    ) -> Result<()> {
        let run_id = format!("run_{}", &uuid::Uuid::new_v4().simple().to_string()[..12]);
        let now = Utc::now().to_rfc3339();
        self.store.with_conn(|conn| {
            conn.execute(
                "INSERT INTO scheduler_runs(id, job_id, dedup_key, lane, status, output_preview, deferred_quiet, started_at, finished_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
                params![
                    run_id,
                    job_id,
                    dedup_key,
                    lane,
                    status,
                    preview,
                    if deferred_quiet { 1 } else { 0 },
                    now
                ],
            )?;
            conn.execute(
                "UPDATE scheduler_jobs SET last_run_at = ?1, last_status = ?2 WHERE id = ?3",
                params![now, status, job_id],
            )?;
            Ok(())
        })
    }

    pub fn schedule_foresight_wakeup(
        &self,
        atom_id: &str,
        trigger_at: DateTime<Utc>,
        summary: &str,
    ) -> Result<String> {
        let id = format!("fw_{}", &uuid::Uuid::new_v4().simple().to_string()[..10]);
        let now = Utc::now().to_rfc3339();
        self.store.with_conn(|conn| {
            conn.execute(
                "INSERT INTO foresight_wakeups(id, atom_id, trigger_at, summary, status, created_at)
                 VALUES (?1, ?2, ?3, ?4, 'pending', ?5)",
                params![id, atom_id, trigger_at.to_rfc3339(), summary, now],
            )?;
            Ok(())
        })?;
        Ok(id)
    }

    pub fn claim_due_foresights(&self, now: DateTime<Utc>) -> Result<Vec<(String, String)>> {
        let now_iso = now.to_rfc3339();
        self.store.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, summary FROM foresight_wakeups
                 WHERE status = 'pending' AND trigger_at <= ?1
                 ORDER BY trigger_at ASC",
            )?;
            let due: Vec<(String, String)> = stmt
                .query_map(params![now_iso], |r| Ok((r.get(0)?, r.get(1)?)))?
                .flatten()
                .collect();
            for (id, _) in &due {
                conn.execute(
                    "UPDATE foresight_wakeups SET status = 'fired' WHERE id = ?1",
                    params![id],
                )?;
            }
            Ok(due)
        })
    }

    /// Deterministic 0-token read-only health & memory hygiene check (never mutates config).
    pub fn run_deterministic_health_report(&self) -> Result<String> {
        let stats = self.store.stats()?;
        let integrity: String = self.store.with_conn(|conn| {
            conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))
                .optional()
                .map(|o| o.unwrap_or_else(|| "unknown".to_string()))
                .map_err(Into::into)
        })?;
        Ok(format!(
            "Nova 每周只读健康与记忆巡检\n- SQLite integrity_check: {integrity}\n- 活跃 L1 原子: {}（历史取代 {} 条，审计日志 {} 条）\n- L2 场景卡: {} | 图谱边: {} | 待审 L3 提案: {}\n- L0 情节消息: {} | FTS5 索引行: {}",
            stats.atoms_active,
            stats.atoms_superseded,
            stats.supersessions,
            stats.scenes,
            stats.edges,
            stats.l3_pending_proposals,
            stats.messages_l0,
            stats.fts_rows,
        ))
    }

    pub fn lane_semaphore(&self, lane: ExecutionLane) -> Arc<Semaphore> {
        match lane {
            ExecutionLane::Sleep => Arc::clone(&self.sleep_lane),
            ExecutionLane::Cron | ExecutionLane::Interactive => Arc::clone(&self.cron_lane),
        }
    }
}

pub fn init_scheduler_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(SCHEDULER_SCHEMA_SQL)?;
    Ok(())
}

pub fn compute_next_run(expr: &str, after: DateTime<Utc>) -> Result<DateTime<Utc>> {
    // Support both 5-field standard cron and 6-field cron (with leading seconds)
    let normalized = if expr.split_whitespace().count() == 5 {
        format!("0 {expr}")
    } else {
        expr.to_string()
    };
    let schedule = Schedule::from_str(&normalized)
        .map_err(|e| NovaError::Validation(format!("invalid cron expression '{expr}': {e}")))?;
    schedule
        .after(&after)
        .next()
        .ok_or_else(|| NovaError::Validation(format!("cron '{expr}' has no upcoming occurrence")))
}

pub fn is_in_quiet_hours(now: NaiveTime, start_hhmm: &str, end_hhmm: &str) -> bool {
    let Ok(start) = NaiveTime::parse_from_str(start_hhmm.trim(), "%H:%M") else {
        return false;
    };
    let Ok(end) = NaiveTime::parse_from_str(end_hhmm.trim(), "%H:%M") else {
        return false;
    };
    let cur_min = now.hour() * 60 + now.minute();
    let s_min = start.hour() * 60 + start.minute();
    let e_min = end.hour() * 60 + end.minute();
    if s_min <= e_min {
        cur_min >= s_min && cur_min < e_min
    } else {
        // Overnight window e.g. 23:00 -> 08:00
        cur_min >= s_min || cur_min < e_min
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_silent_ok_quiet_hours_and_idempotent_dedup() {
        let store = MemoryStore::open_in_memory().unwrap();
        let sched = NovaScheduler::new(store, SchedulerConfig::default()).unwrap();
        sched.seed_default_nova_jobs().unwrap();
        assert_eq!(sched.list_jobs().unwrap().len(), 5);

        let daytime = NaiveTime::from_hms_opt(10, 0, 0).unwrap();
        let late_night = NaiveTime::from_hms_opt(23, 30, 0).unwrap();

        // SILENT_OK drops cleanly
        assert_eq!(
            sched
                .evaluate_dispatch(
                    "nova_dalio_tracker",
                    "slot_1",
                    "normal",
                    "SILENT_OK",
                    daytime
                )
                .unwrap(),
            DispatchVerdict::SilentDropped
        );
        // Same slot is idempotently deduplicated
        assert_eq!(
            sched
                .evaluate_dispatch(
                    "nova_dalio_tracker",
                    "slot_1",
                    "normal",
                    "new content",
                    daytime
                )
                .unwrap(),
            DispatchVerdict::DuplicateSkipped
        );
        // Normal urgency at 23:30 is deferred during quiet hours
        assert_eq!(
            sched
                .evaluate_dispatch(
                    "nova_daily_fable",
                    "slot_2",
                    "normal",
                    "今天的新寓言",
                    late_night
                )
                .unwrap(),
            DispatchVerdict::DeferredQuietHours
        );
        // High urgency pierces quiet hours
        assert!(matches!(
            sched
                .evaluate_dispatch(
                    "nova_weekly_health",
                    "slot_3",
                    "high",
                    "磁盘 92% 告警",
                    late_night
                )
                .unwrap(),
            DispatchVerdict::Deliver { .. }
        ));
    }

    #[test]
    fn foresight_wakeup_claims_only_due_items() {
        let store = MemoryStore::open_in_memory().unwrap();
        let sched = NovaScheduler::new(store, SchedulerConfig::default()).unwrap();
        let now = Utc::now();
        sched
            .schedule_foresight_wakeup("atom_1", now - chrono::Duration::minutes(5), "复查体检报告")
            .unwrap();
        sched
            .schedule_foresight_wakeup("atom_2", now + chrono::Duration::hours(5), "未来事项")
            .unwrap();

        let due = sched.claim_due_foresights(now).unwrap();
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].1, "复查体检报告");
        assert!(sched.claim_due_foresights(now).unwrap().is_empty());
    }

    #[test]
    fn manual_trigger_and_toggle_update_scheduler_state() {
        let store = MemoryStore::open_in_memory().unwrap();
        let sched = NovaScheduler::new(store, SchedulerConfig::default()).unwrap();
        sched.seed_default_nova_jobs().unwrap();
        assert!(sched.set_job_enabled("nova_sleep_reflect", false).unwrap());
        let jobs = sched.list_jobs().unwrap();
        assert!(
            !jobs
                .iter()
                .find(|j| j.id == "nova_sleep_reflect")
                .unwrap()
                .enabled
        );

        let res = sched.trigger_job_now("nova_sleep_reflect", 45.0).unwrap();
        assert_eq!(res["status"], "ok_manual");
        let jobs_after = sched.list_jobs().unwrap();
        assert_eq!(
            jobs_after
                .iter()
                .find(|j| j.id == "nova_sleep_reflect")
                .unwrap()
                .last_status
                .as_deref(),
            Some("ok_manual")
        );
    }
}
