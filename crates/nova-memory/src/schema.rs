use std::path::Path;
use std::sync::Once;

use nova_core::{Result, TraceRecorder};
use rusqlite::{Connection, OpenFlags};

static REGISTER_SQLITE_VEC: Once = Once::new();

/// Registers the statically compiled `sqlite-vec` C extension once per process before opening SQLite connections.
pub fn ensure_sqlite_vec_registered() {
    REGISTER_SQLITE_VEC.call_once(|| unsafe {
        #[allow(clippy::missing_transmute_annotations)]
        rusqlite::ffi::sqlite3_auto_extension(Some(std::mem::transmute(
            sqlite_vec::sqlite3_vec_init as *const (),
        )));
    });
}

pub const MEMORY_SCHEMA_SQL: &str = r#"
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS schema_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

-- ============================================================================
-- L0: Lossless Episodic Storage (Threads, Raw Messages, LCM DAG Compaction)
-- ============================================================================
CREATE TABLE IF NOT EXISTS threads (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    is_canonical INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS messages (
    id TEXT PRIMARY KEY,
    thread_id TEXT NOT NULL,
    role TEXT NOT NULL,
    content TEXT NOT NULL,
    reasoning_content TEXT,
    tool_calls_json TEXT NOT NULL DEFAULT '[]',
    tool_call_id TEXT,
    channel TEXT,
    attachments_json TEXT NOT NULL DEFAULT '[]',
    model_name TEXT,
    created_at TEXT NOT NULL,
    FOREIGN KEY(thread_id) REFERENCES threads(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_messages_thread_time ON messages(thread_id, created_at ASC);

-- Lossless L0 archive for imported external AI chat logs (indexed into kb_fts without polluting live threads)
CREATE TABLE IF NOT EXISTS archived_turns (
    id TEXT PRIMARY KEY,
    source_format TEXT NOT NULL,
    conversation_title TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'user',
    content TEXT NOT NULL,
    content_hash TEXT NOT NULL UNIQUE,
    turn_timestamp TEXT,
    imported_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_archived_turns_time ON archived_turns(turn_timestamp DESC);
CREATE INDEX IF NOT EXISTS idx_archived_turns_source ON archived_turns(source_format);

CREATE TABLE IF NOT EXISTS context_dag_nodes (
    id TEXT PRIMARY KEY,
    thread_id TEXT NOT NULL,
    level INTEGER NOT NULL DEFAULT 1,
    parent_ids_json TEXT NOT NULL DEFAULT '[]',
    anchored_constraints_json TEXT NOT NULL DEFAULT '[]',
    summary_text TEXT NOT NULL,
    covered_message_ids_json TEXT NOT NULL DEFAULT '[]',
    token_estimate INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    FOREIGN KEY(thread_id) REFERENCES threads(id) ON DELETE CASCADE
);

-- ============================================================================
-- L1: Bi-Temporal Atomic Memory Layer
-- ============================================================================
CREATE TABLE IF NOT EXISTS memory_atoms (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('fact','constraint','preference','experience','foresight')),
    subject TEXT NOT NULL COLLATE NOCASE,
    content TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    tags_json TEXT NOT NULL DEFAULT '[]',
    confidence REAL NOT NULL DEFAULT 1.0 CHECK (confidence >= 0.0 AND confidence <= 1.0),
    salience REAL NOT NULL DEFAULT 1.0 CHECK (salience >= 0.0 AND salience <= 2.0),
    decay_exempt INTEGER NOT NULL DEFAULT 0,
    visibility TEXT NOT NULL DEFAULT 'private' CHECK (visibility IN ('private','shared')),
    valid_from TEXT NOT NULL,
    valid_to TEXT,
    recorded_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    last_referenced_at TEXT,
    superseded_by TEXT,
    provenance_json TEXT NOT NULL DEFAULT '{}',
    access_count INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_atoms_subject ON memory_atoms(subject);
CREATE INDEX IF NOT EXISTS idx_atoms_hash ON memory_atoms(content_hash);
CREATE INDEX IF NOT EXISTS idx_atoms_active ON memory_atoms(superseded_by, valid_to);
CREATE INDEX IF NOT EXISTS idx_atoms_kind ON memory_atoms(kind);

-- ============================================================================
-- L1 Structured Domain Tables (100% migration superset of Hermes life_index)
-- ============================================================================
CREATE TABLE IF NOT EXISTS media (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL CHECK (kind IN ('movie','book','anime','game','series','music','other')),
    canonical_title TEXT NOT NULL COLLATE NOCASE,
    title_aliases TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL DEFAULT 'unknown' CHECK (status IN ('seen','want','abandoned','unknown')),
    rating REAL CHECK (rating IS NULL OR (rating >= 0 AND rating <= 10)),
    user_notes TEXT,
    tags TEXT NOT NULL DEFAULT '[]',
    source TEXT NOT NULL DEFAULT 'user_said',
    confidence REAL NOT NULL DEFAULT 1.0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    last_referenced_at TEXT,
    valid_from TEXT,
    valid_to TEXT,
    superseded_by INTEGER,
    derived_from TEXT,
    provenance_type TEXT,
    UNIQUE(kind, canonical_title)
);

CREATE TABLE IF NOT EXISTS products (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    item TEXT NOT NULL COLLATE NOCASE,
    category TEXT NOT NULL DEFAULT 'general' COLLATE NOCASE,
    status TEXT NOT NULL DEFAULT 'considering' CHECK (status IN ('considering','bought','rejected','returned','unknown')),
    price_range TEXT,
    reason TEXT,
    link TEXT,
    notes TEXT,
    tags TEXT NOT NULL DEFAULT '[]',
    source TEXT NOT NULL DEFAULT 'user_said',
    confidence REAL NOT NULL DEFAULT 1.0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    last_referenced_at TEXT,
    valid_from TEXT,
    valid_to TEXT,
    superseded_by INTEGER,
    derived_from TEXT,
    provenance_type TEXT,
    UNIQUE(item, category)
);

CREATE TABLE IF NOT EXISTS places (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL COLLATE NOCASE,
    category TEXT NOT NULL DEFAULT 'general' COLLATE NOCASE,
    location TEXT NOT NULL DEFAULT '' COLLATE NOCASE,
    verdict TEXT,
    notes TEXT,
    tags TEXT NOT NULL DEFAULT '[]',
    source TEXT NOT NULL DEFAULT 'user_said',
    confidence REAL NOT NULL DEFAULT 1.0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    last_referenced_at TEXT,
    valid_from TEXT,
    valid_to TEXT,
    superseded_by INTEGER,
    derived_from TEXT,
    provenance_type TEXT,
    UNIQUE(name, location)
);

CREATE TABLE IF NOT EXISTS preferences (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    key TEXT NOT NULL UNIQUE COLLATE NOCASE,
    value TEXT NOT NULL,
    confidence REAL NOT NULL DEFAULT 1.0,
    evidence TEXT,
    tags TEXT NOT NULL DEFAULT '[]',
    source TEXT NOT NULL DEFAULT 'user_said',
    last_seen TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    last_referenced_at TEXT,
    valid_from TEXT,
    valid_to TEXT,
    superseded_by INTEGER,
    derived_from TEXT,
    provenance_type TEXT
);

CREATE TABLE IF NOT EXISTS projects (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','paused','archived','completed','idea')),
    summary TEXT NOT NULL,
    repo_or_path TEXT,
    notes TEXT,
    tags TEXT NOT NULL DEFAULT '[]',
    source TEXT NOT NULL DEFAULT 'user_said',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    last_referenced_at TEXT
);

CREATE TABLE IF NOT EXISTS decisions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    topic TEXT NOT NULL COLLATE NOCASE,
    choice TEXT NOT NULL,
    rationale TEXT,
    outcome TEXT,
    decided_at TEXT NOT NULL,
    tags TEXT NOT NULL DEFAULT '[]',
    source TEXT NOT NULL DEFAULT 'user_said',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    last_referenced_at TEXT,
    UNIQUE(topic, decided_at)
);

CREATE TABLE IF NOT EXISTS fables (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    date TEXT NOT NULL,
    concept TEXT NOT NULL COLLATE NOCASE,
    domain TEXT NOT NULL DEFAULT 'general',
    source_file TEXT,
    summary TEXT,
    tags TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(date, concept)
);

CREATE TABLE IF NOT EXISTS notes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    category TEXT NOT NULL DEFAULT 'knowledge' CHECK (category IN ('profile_detail','contact','knowledge','archive','other')),
    title TEXT NOT NULL COLLATE NOCASE,
    content TEXT NOT NULL,
    tags TEXT NOT NULL DEFAULT '[]',
    source TEXT NOT NULL DEFAULT 'user_said',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    last_referenced_at TEXT,
    UNIQUE(category, title)
);

-- Bi-temporal non-destructive audit trail
CREATE TABLE IF NOT EXISTS supersession_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    table_name TEXT NOT NULL,
    record_id TEXT NOT NULL,
    new_record_id TEXT,
    slot_key TEXT,
    snapshot_json TEXT NOT NULL,
    superseded_at TEXT NOT NULL,
    reason TEXT
);

-- ============================================================================
-- L2: Living MemScenes & Zettelkasten / Trigger Graph Edges
-- ============================================================================
CREATE TABLE IF NOT EXISTS memory_scenes (
    id TEXT PRIMARY KEY,
    uri TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    abstract_text TEXT NOT NULL,
    overview_text TEXT NOT NULL,
    atom_ids_json TEXT NOT NULL DEFAULT '[]',
    visibility TEXT NOT NULL DEFAULT 'private' CHECK (visibility IN ('private','shared')),
    updated_at TEXT NOT NULL,
    last_referenced_at TEXT
);

CREATE TABLE IF NOT EXISTS memory_edges (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source_key TEXT NOT NULL COLLATE NOCASE,
    target_type TEXT NOT NULL CHECK (target_type IN ('scene','atom','domain')),
    target_id TEXT NOT NULL,
    relation TEXT NOT NULL DEFAULT 'triggers',
    weight REAL NOT NULL DEFAULT 1.0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(source_key, target_type, target_id, relation)
);

CREATE INDEX IF NOT EXISTS idx_edges_source ON memory_edges(source_key);
CREATE INDEX IF NOT EXISTS idx_edges_target ON memory_edges(target_type, target_id);

-- ============================================================================
-- L3: Human-Reviewed Hot Memory Diff Proposals (never silently mutates SOUL/USER/MEMORY)
-- ============================================================================
CREATE TABLE IF NOT EXISTS l3_proposals (
    id TEXT PRIMARY KEY,
    target_file TEXT NOT NULL,
    diff_summary TEXT NOT NULL,
    proposed_content TEXT NOT NULL,
    rationale TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','approved','rejected')),
    created_at TEXT NOT NULL,
    resolved_at TEXT
);

-- ============================================================================
-- Unified CJK/English FTS5 Trigram Index
-- ============================================================================
CREATE VIRTUAL TABLE IF NOT EXISTS kb_fts USING fts5(
    entity_type UNINDEXED,
    entity_id UNINDEXED,
    title,
    body,
    tags,
    tokenize = 'trigram'
);

-- Vector embedding metadata registry mapping sqlite-vec rowids to memory entities
CREATE TABLE IF NOT EXISTS vec_registry (
    vec_rowid INTEGER PRIMARY KEY AUTOINCREMENT,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    model_name TEXT NOT NULL,
    dimensions INTEGER NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(entity_type, entity_id)
);
"#;

pub fn open_memory_db(path: &Path) -> Result<Connection> {
    ensure_sqlite_vec_registered();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
    )?;
    configure_connection(&conn)?;
    init_schema(&conn)?;
    Ok(conn)
}

pub fn open_in_memory_db() -> Result<Connection> {
    ensure_sqlite_vec_registered();
    let conn = Connection::open_in_memory()?;
    configure_connection(&conn)?;
    init_schema(&conn)?;
    Ok(conn)
}

fn configure_connection(conn: &Connection) -> Result<()> {
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "busy_timeout", 10_000)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    Ok(())
}

pub fn init_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(MEMORY_SCHEMA_SQL)?;
    TraceRecorder::init_schema(conn)?;
    // Additive migrations for existing SQLite databases created before v0.2.0
    let _ = conn.execute(
        "ALTER TABLE messages ADD COLUMN attachments_json TEXT NOT NULL DEFAULT '[]'",
        [],
    );
    let _ = conn.execute("ALTER TABLE messages ADD COLUMN model_name TEXT", []);
    conn.execute(
        "INSERT INTO schema_meta(key, value) VALUES ('nova_memory_version', '2')
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [],
    )?;
    Ok(())
}

/// Ensures the `sqlite-vec` `vec0` virtual table exists with the requested embedding dimension.
pub fn ensure_vec_table(conn: &Connection, dimensions: usize) -> Result<()> {
    let dims = dimensions.max(1);
    let existing: Option<String> = conn
        .query_row(
            "SELECT value FROM schema_meta WHERE key = 'vec_dimensions'",
            [],
            |r| r.get(0),
        )
        .ok();

    if existing.as_deref() == Some(&dims.to_string()) {
        return Ok(());
    }

    conn.execute_batch(&format!(
        "DROP TABLE IF EXISTS memory_vec;
         DELETE FROM vec_registry;
         CREATE VIRTUAL TABLE memory_vec USING vec0(embedding float[{dims}]);"
    ))?;
    conn.execute(
        "INSERT INTO schema_meta(key, value) VALUES ('vec_dimensions', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [dims.to_string()],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_vec_static_extension_loads_and_executes_knn() {
        let conn = open_in_memory_db().unwrap();
        let version: String = conn
            .query_row("SELECT vec_version()", [], |r| r.get(0))
            .unwrap();
        assert!(!version.is_empty());

        ensure_vec_table(&conn, 4).unwrap();
        let v1: [f32; 4] = [1.0, 0.0, 0.0, 0.0];
        let v2: [f32; 4] = [0.0, 1.0, 0.0, 0.0];
        let b1: &[u8] = unsafe {
            std::slice::from_raw_parts(v1.as_ptr().cast::<u8>(), std::mem::size_of_val(&v1))
        };
        let b2: &[u8] = unsafe {
            std::slice::from_raw_parts(v2.as_ptr().cast::<u8>(), std::mem::size_of_val(&v2))
        };
        conn.execute(
            "INSERT INTO memory_vec(rowid, embedding) VALUES (1, ?1), (2, ?2)",
            rusqlite::params![b1, b2],
        )
        .unwrap();

        let q: [f32; 4] = [0.95, 0.05, 0.0, 0.0];
        let qb: &[u8] = unsafe {
            std::slice::from_raw_parts(q.as_ptr().cast::<u8>(), std::mem::size_of_val(&q))
        };
        let (rowid, dist): (i64, f64) = conn
            .query_row(
                "SELECT rowid, distance FROM memory_vec WHERE embedding MATCH ?1 AND k = 1",
                rusqlite::params![qb],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(rowid, 1);
        assert!(dist < 0.2);
    }
}
