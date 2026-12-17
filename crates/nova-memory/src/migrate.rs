use std::path::Path;

use nova_core::{NovaError, NovaHome, Result};
use rusqlite::{Connection, OpenFlags, params};
use serde::{Deserialize, Serialize};

use crate::store::{DOMAIN_TABLES, MemoryStore, sync_fts};

/// Strictly excluded trading-bot skills (read-only forbidden zone boundary).
const EXCLUDED_SKILLS: &[&str] = &["crypto-trading-bot", "crypto-bot-backtest"];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MigrationReport {
    pub dry_run: bool,
    pub hot_files_copied: Vec<String>,
    pub skills_copied: Vec<String>,
    pub skills_skipped: Vec<String>,
    pub life_index_rows_imported: usize,
    pub fts_rows_indexed: usize,
}

/// Strictly READ-ONLY migration from an existing `~/.hermes` directory into `NOVA_HOME`.
/// Never opens any source file or SQLite DB in write mode and skips trading-bot exclusive skills.
/// When `dry_run` is `true`, scans all source assets and returns the projected `MigrationReport`
/// without creating or modifying any directory, file, or SQLite database inside `NOVA_HOME`.
pub fn migrate_from_hermes_readonly(
    hermes_home: &Path,
    nova_home: &NovaHome,
    store: Option<&MemoryStore>,
    dry_run: bool,
) -> Result<MigrationReport> {
    if !hermes_home.exists() {
        return Err(NovaError::Config(format!(
            "source Hermes directory does not exist: {}",
            hermes_home.display()
        )));
    }
    if !dry_run {
        if store.is_none() {
            return Err(NovaError::Config(
                "destination memory store is required when dry_run is false".into(),
            ));
        }
        nova_home.ensure_layout()?;
    }
    let mut report = MigrationReport {
        dry_run,
        ..Default::default()
    };

    // 1. Copy (or dry-run scan) Hot Markdown assets (SOUL.md, USER.md, MEMORY.md)
    let hot_pairs = [
        (
            hermes_home.join("SOUL.md"),
            nova_home.soul_path(),
            "SOUL.md",
        ),
        (
            hermes_home.join("memories").join("USER.md"),
            nova_home.user_path(),
            "USER.md",
        ),
        (
            hermes_home.join("memories").join("MEMORY.md"),
            nova_home.memory_md_path(),
            "MEMORY.md",
        ),
    ];
    for (src, dst, label) in hot_pairs {
        if src.is_file() {
            let content = std::fs::read_to_string(&src)?;
            if !dry_run {
                std::fs::write(&dst, content)?;
            }
            report.hot_files_copied.push(label.to_string());
        }
    }

    // 2. Copy (or dry-run scan) decoupled Markdown skills, strictly excluding trading-bot skills
    let skills_src = hermes_home.join("skills");
    if skills_src.is_dir() {
        for entry in std::fs::read_dir(&skills_src)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if EXCLUDED_SKILLS.contains(&name.as_str()) {
                report.skills_skipped.push(name);
                continue;
            }
            let skill_md = path.join("SKILL.md");
            if skill_md.is_file() {
                if !dry_run {
                    let target_dir = nova_home.skills_dir().join(&name);
                    std::fs::create_dir_all(&target_dir)?;
                    std::fs::copy(&skill_md, target_dir.join("SKILL.md"))?;
                }
                report.skills_copied.push(name);
            }
        }
    }

    // 3. Import (or dry-run count) life_index.sqlite in strict SQLITE_OPEN_READ_ONLY mode
    let life_db = hermes_home.join("life_index").join("life_index.sqlite");
    if life_db.is_file() {
        let src_conn = Connection::open_with_flags(
            &life_db,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        let (imported, fts) = if dry_run {
            count_life_index_rows(&src_conn)?
        } else {
            let dst_store = store
                .ok_or_else(|| NovaError::Config("destination memory store is required".into()))?;
            import_life_index_tables(&src_conn, dst_store)?
        };
        report.life_index_rows_imported = imported;
        report.fts_rows_indexed = fts;
    }

    Ok(report)
}

fn count_life_index_rows(src: &Connection) -> Result<(usize, usize)> {
    let mut total = 0usize;
    for &table in DOMAIN_TABLES {
        let exists: bool = src
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                params![table],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
            > 0;
        if !exists {
            continue;
        }
        let sql = format!("SELECT COUNT(*) FROM \"{table}\"");
        let count: i64 = src.query_row(&sql, [], |r| r.get(0))?;
        total += usize::try_from(count).unwrap_or(0);
    }
    Ok((total, total))
}

fn import_life_index_tables(src: &Connection, dst_store: &MemoryStore) -> Result<(usize, usize)> {
    let mut imported = 0usize;
    let mut fts_indexed = 0usize;

    for &table in DOMAIN_TABLES {
        let exists: bool = src
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                params![table],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
            > 0;
        if !exists {
            continue;
        }

        match table {
            "fables" => {
                let mut stmt = src.prepare(
                    "SELECT date, concept, domain, source_file, summary, tags, created_at, updated_at FROM fables",
                )?;
                let rows = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, String>(7)?,
                    ))
                })?;
                for row in rows.flatten() {
                    dst_store.with_conn(|dst| {
                        dst.execute(
                            "INSERT INTO fables(date, concept, domain, source_file, summary, tags, created_at, updated_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                             ON CONFLICT(date, concept) DO UPDATE SET
                                domain=excluded.domain, summary=COALESCE(excluded.summary, fables.summary),
                                tags=excluded.tags, updated_at=excluded.updated_at",
                            params![row.0, row.1, row.2, row.3, row.4, row.5, row.6, row.7],
                        )?;
                        let id: i64 = dst.query_row(
                            "SELECT id FROM fables WHERE date=?1 AND concept=?2",
                            params![row.0, row.1],
                            |r| r.get(0),
                        )?;
                        sync_fts(
                            dst,
                            "fables",
                            &id.to_string(),
                            &row.1,
                            &format!("{} {}", row.2, row.4.as_deref().unwrap_or("")),
                            &row.5,
                        )?;
                        Ok(())
                    })?;
                    imported += 1;
                    fts_indexed += 1;
                }
            }
            "preferences" => {
                let mut stmt = src.prepare(
                    "SELECT key, value, confidence, evidence, tags, source, last_seen, created_at, updated_at FROM preferences",
                )?;
                let rows = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, f64>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, String>(7)?,
                        r.get::<_, String>(8)?,
                    ))
                })?;
                for row in rows.flatten() {
                    dst_store.with_conn(|dst| {
                        dst.execute(
                            "INSERT INTO preferences(key, value, confidence, evidence, tags, source, last_seen, created_at, updated_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                             ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
                            params![row.0, row.1, row.2, row.3, row.4, row.5, row.6, row.7, row.8],
                        )?;
                        let id: i64 = dst.query_row(
                            "SELECT id FROM preferences WHERE key=?1",
                            params![row.0],
                            |r| r.get(0),
                        )?;
                        sync_fts(dst, "preferences", &id.to_string(), &row.0, &row.1, &row.4)?;
                        Ok(())
                    })?;
                    imported += 1;
                    fts_indexed += 1;
                }
            }
            "notes" => {
                let mut stmt = src.prepare(
                    "SELECT category, title, content, tags, source, created_at, updated_at FROM notes",
                )?;
                let rows = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                    ))
                })?;
                for row in rows.flatten() {
                    dst_store.with_conn(|dst| {
                        dst.execute(
                            "INSERT INTO notes(category, title, content, tags, source, created_at, updated_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                             ON CONFLICT(category, title) DO UPDATE SET content=excluded.content, updated_at=excluded.updated_at",
                            params![row.0, row.1, row.2, row.3, row.4, row.5, row.6],
                        )?;
                        let id: i64 = dst.query_row(
                            "SELECT id FROM notes WHERE category=?1 AND title=?2",
                            params![row.0, row.1],
                            |r| r.get(0),
                        )?;
                        sync_fts(dst, "notes", &id.to_string(), &row.1, &row.2, &row.3)?;
                        Ok(())
                    })?;
                    imported += 1;
                    fts_indexed += 1;
                }
            }
            "projects" => {
                let mut stmt = src.prepare(
                    "SELECT name, status, summary, repo_or_path, notes, tags, source, created_at, updated_at FROM projects",
                )?;
                let rows = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, String>(7)?,
                        r.get::<_, String>(8)?,
                    ))
                })?;
                for row in rows.flatten() {
                    dst_store.with_conn(|dst| {
                        dst.execute(
                            "INSERT INTO projects(name, status, summary, repo_or_path, notes, tags, source, created_at, updated_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                             ON CONFLICT(name) DO UPDATE SET status=excluded.status, summary=excluded.summary, updated_at=excluded.updated_at",
                            params![row.0, row.1, row.2, row.3, row.4, row.5, row.6, row.7, row.8],
                        )?;
                        let id: i64 = dst.query_row(
                            "SELECT id FROM projects WHERE name=?1",
                            params![row.0],
                            |r| r.get(0),
                        )?;
                        sync_fts(dst, "projects", &id.to_string(), &row.0, &row.2, &row.5)?;
                        Ok(())
                    })?;
                    imported += 1;
                    fts_indexed += 1;
                }
            }
            "products" => {
                let mut stmt = src.prepare(
                    "SELECT item, category, status, price_range, reason, link, notes, tags, source, confidence, created_at, updated_at FROM products",
                )?;
                let rows = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, Option<String>>(5)?,
                        r.get::<_, Option<String>>(6)?,
                        r.get::<_, String>(7)?,
                        r.get::<_, String>(8)?,
                        r.get::<_, f64>(9)?,
                        r.get::<_, String>(10)?,
                        r.get::<_, String>(11)?,
                    ))
                })?;
                for row in rows.flatten() {
                    dst_store.with_conn(|dst| {
                        dst.execute(
                            "INSERT INTO products(item, category, status, price_range, reason, link, notes, tags, source, confidence, created_at, updated_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                             ON CONFLICT(item, category) DO UPDATE SET status=excluded.status, updated_at=excluded.updated_at",
                            params![row.0, row.1, row.2, row.3, row.4, row.5, row.6, row.7, row.8, row.9, row.10, row.11],
                        )?;
                        let id: i64 = dst.query_row(
                            "SELECT id FROM products WHERE item=?1 AND category=?2",
                            params![row.0, row.1],
                            |r| r.get(0),
                        )?;
                        sync_fts(
                            dst,
                            "products",
                            &id.to_string(),
                            &row.0,
                            &format!("{} {} {}", row.1, row.2, row.4.as_deref().unwrap_or("")),
                            &row.7,
                        )?;
                        Ok(())
                    })?;
                    imported += 1;
                    fts_indexed += 1;
                }
            }
            "decisions" => {
                let mut stmt = src.prepare(
                    "SELECT topic, choice, rationale, outcome, decided_at, tags, source, created_at, updated_at FROM decisions",
                )?;
                let rows = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, String>(7)?,
                        r.get::<_, String>(8)?,
                    ))
                })?;
                for row in rows.flatten() {
                    dst_store.with_conn(|dst| {
                        dst.execute(
                            "INSERT INTO decisions(topic, choice, rationale, outcome, decided_at, tags, source, created_at, updated_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                             ON CONFLICT(topic, decided_at) DO UPDATE SET choice=excluded.choice, updated_at=excluded.updated_at",
                            params![row.0, row.1, row.2, row.3, row.4, row.5, row.6, row.7, row.8],
                        )?;
                        let id: i64 = dst.query_row(
                            "SELECT id FROM decisions WHERE topic=?1 AND decided_at=?2",
                            params![row.0, row.4],
                            |r| r.get(0),
                        )?;
                        sync_fts(dst, "decisions", &id.to_string(), &row.0, &row.1, &row.5)?;
                        Ok(())
                    })?;
                    imported += 1;
                    fts_indexed += 1;
                }
            }
            "media" => {
                let mut stmt = src.prepare(
                    "SELECT kind, canonical_title, title_aliases, status, rating, user_notes, tags, source, confidence, created_at, updated_at FROM media",
                )?;
                let rows = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, Option<f64>>(4)?,
                        r.get::<_, Option<String>>(5)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, String>(7)?,
                        r.get::<_, f64>(8)?,
                        r.get::<_, String>(9)?,
                        r.get::<_, String>(10)?,
                    ))
                })?;
                for row in rows.flatten() {
                    dst_store.with_conn(|dst| {
                        dst.execute(
                            "INSERT INTO media(kind, canonical_title, title_aliases, status, rating, user_notes, tags, source, confidence, created_at, updated_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                             ON CONFLICT(kind, canonical_title) DO UPDATE SET status=excluded.status, updated_at=excluded.updated_at",
                            params![row.0, row.1, row.2, row.3, row.4, row.5, row.6, row.7, row.8, row.9, row.10],
                        )?;
                        let id: i64 = dst.query_row(
                            "SELECT id FROM media WHERE kind=?1 AND canonical_title=?2",
                            params![row.0, row.1],
                            |r| r.get(0),
                        )?;
                        sync_fts(
                            dst,
                            "media",
                            &id.to_string(),
                            &row.1,
                            &format!("{} {} {}", row.0, row.3, row.5.as_deref().unwrap_or("")),
                            &row.6,
                        )?;
                        Ok(())
                    })?;
                    imported += 1;
                    fts_indexed += 1;
                }
            }
            "places" => {
                let mut stmt = src.prepare(
                    "SELECT name, category, location, verdict, notes, tags, source, confidence, created_at, updated_at FROM places",
                )?;
                let rows = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, f64>(7)?,
                        r.get::<_, String>(8)?,
                        r.get::<_, String>(9)?,
                    ))
                })?;
                for row in rows.flatten() {
                    dst_store.with_conn(|dst| {
                        dst.execute(
                            "INSERT INTO places(name, category, location, verdict, notes, tags, source, confidence, created_at, updated_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                             ON CONFLICT(name, location) DO UPDATE SET verdict=excluded.verdict, updated_at=excluded.updated_at",
                            params![row.0, row.1, row.2, row.3, row.4, row.5, row.6, row.7, row.8, row.9],
                        )?;
                        let id: i64 = dst.query_row(
                            "SELECT id FROM places WHERE name=?1 AND location=?2",
                            params![row.0, row.2],
                            |r| r.get(0),
                        )?;
                        sync_fts(
                            dst,
                            "places",
                            &id.to_string(),
                            &row.0,
                            &format!("{} {}", row.2, row.3.as_deref().unwrap_or("")),
                            &row.5,
                        )?;
                        Ok(())
                    })?;
                    imported += 1;
                    fts_indexed += 1;
                }
            }
            _ => {}
        }
    }

    Ok((imported, fts_indexed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_assets_and_strictly_skips_trading_bot_skills() {
        let tmp = tempfile::tempdir().unwrap();
        let src_hermes = tmp.path().join("hermes_fixture");
        std::fs::create_dir_all(src_hermes.join("memories")).unwrap();
        std::fs::create_dir_all(src_hermes.join("skills/personal-kb")).unwrap();
        std::fs::create_dir_all(src_hermes.join("skills/crypto-trading-bot")).unwrap();
        std::fs::create_dir_all(src_hermes.join("skills/crypto-bot-backtest")).unwrap();
        std::fs::write(src_hermes.join("SOUL.md"), "# Nova").unwrap();
        std::fs::write(src_hermes.join("memories/USER.md"), "# User").unwrap();
        std::fs::write(src_hermes.join("memories/MEMORY.md"), "# Map").unwrap();
        std::fs::write(src_hermes.join("skills/personal-kb/SKILL.md"), "kb").unwrap();
        std::fs::write(src_hermes.join("skills/crypto-trading-bot/SKILL.md"), "bot").unwrap();
        std::fs::write(src_hermes.join("skills/crypto-bot-backtest/SKILL.md"), "bt").unwrap();

        let nova_home = NovaHome::from_path(tmp.path().join("nova_home"));
        let store = MemoryStore::open_in_memory().unwrap();
        let rep =
            migrate_from_hermes_readonly(&src_hermes, &nova_home, Some(&store), false).unwrap();

        assert!(!rep.dry_run);
        assert_eq!(rep.hot_files_copied.len(), 3);
        assert_eq!(rep.skills_copied, vec!["personal-kb"]);
        assert_eq!(rep.skills_skipped.len(), 2);
        assert!(!nova_home.skills_dir().join("crypto-trading-bot").exists());
    }

    #[test]
    fn dry_run_scans_and_reports_without_writing_any_files() {
        let tmp = tempfile::tempdir().unwrap();
        let src_hermes = tmp.path().join("hermes_fixture");
        std::fs::create_dir_all(src_hermes.join("memories")).unwrap();
        std::fs::create_dir_all(src_hermes.join("skills/personal-kb")).unwrap();
        std::fs::create_dir_all(src_hermes.join("skills/crypto-trading-bot")).unwrap();
        std::fs::create_dir_all(src_hermes.join("life_index")).unwrap();
        std::fs::write(src_hermes.join("SOUL.md"), "# Nova").unwrap();
        std::fs::write(src_hermes.join("memories/USER.md"), "# User").unwrap();
        std::fs::write(src_hermes.join("skills/personal-kb/SKILL.md"), "kb").unwrap();
        std::fs::write(src_hermes.join("skills/crypto-trading-bot/SKILL.md"), "bot").unwrap();

        // Create a real read-only source life_index.sqlite with sample rows
        let life_db = src_hermes.join("life_index/life_index.sqlite");
        {
            let conn = Connection::open(&life_db).unwrap();
            conn.execute_batch(
                "CREATE TABLE notes (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    category TEXT NOT NULL,
                    title TEXT NOT NULL,
                    content TEXT NOT NULL,
                    tags TEXT NOT NULL,
                    source TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );
                INSERT INTO notes(category, title, content, tags, source, created_at, updated_at)
                VALUES ('eng', 'Rust', 'Single binary', 'rust', 'hermes', '2026-01-01', '2026-01-01');
                INSERT INTO notes(category, title, content, tags, source, created_at, updated_at)
                VALUES ('life', 'Tea', 'Green tea after 2pm', 'tea', 'hermes', '2026-01-02', '2026-01-02');",
            )
            .unwrap();
        }

        let nova_home = NovaHome::from_path(tmp.path().join("nova_home_dry_run"));
        let rep = migrate_from_hermes_readonly(&src_hermes, &nova_home, None, true).unwrap();

        assert!(rep.dry_run);
        assert_eq!(rep.hot_files_copied, vec!["SOUL.md", "USER.md"]);
        assert_eq!(rep.skills_copied, vec!["personal-kb"]);
        assert_eq!(rep.skills_skipped, vec!["crypto-trading-bot"]);
        assert_eq!(rep.life_index_rows_imported, 2);
        assert_eq!(rep.fts_rows_indexed, 2);
        // Zero directories or files written in NOVA_HOME
        assert!(
            !nova_home.root().exists(),
            "dry-run must not create NOVA_HOME or write any files"
        );
    }
}
