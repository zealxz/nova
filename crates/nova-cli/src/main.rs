use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand};
use nova_channels::{
    AgentOrchestrator, ApprovalHub, DeliveryRouter, EventStreamHub, TelegramBotClient,
    WebStudioState, WeixinIlinkClient, build_router,
};
use nova_core::{HotContext, NovaConfig, NovaHome, Result, TieredModelRouter};
use nova_memory::{
    AtomKind, EmbeddingProvider, MemoryStore, NewAtomInput, NoopEmbeddingProvider,
    OpenAiEmbeddingProvider, RecallEngine, RecallQuery, Reflector, Visibility,
    migrate_from_hermes_readonly, run_memory_benchmark,
};
use nova_sandbox::{PolicyEngine, build_default_driver, probe_sandbox_status};
use nova_scheduler::NovaScheduler;
use nova_tools::{LazyMcpPool, SkillLoader, WebCascade};
use serde_json::json;

#[derive(Parser)]
#[command(
    name = "nova",
    version,
    about = "Nova — Single-binary Rust personal AI companion with four-tier bi-temporal memory and embedded Web Studio."
)]
struct Cli {
    /// Override NOVA_HOME directory (default: ~/.nova)
    #[arg(long, env = "NOVA_HOME", global = true)]
    home: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize NOVA_HOME layout, default SOUL/USER/MEMORY templates, and config.toml
    Init {
        /// Seed sample anonymized scenes, atoms, and articles for instant Web Studio exploration
        #[arg(long)]
        seed_demo: bool,
    },
    /// Run diagnostic checks (config, SQLite integrity, sqlite-vec, Landlock sandbox, channels)
    Doctor,
    /// Launch Nova single-binary runtime (Web Studio PWA + DeliveryRouter + Scheduler + optional IM channels)
    Serve {
        /// Override HTTP bind address (e.g. 127.0.0.1:18780)
        #[arg(long)]
        bind: Option<String>,
        /// Seed anonymized showcase data if database is empty
        #[arg(long)]
        seed_demo: bool,
    },
    /// Strictly read-only migration from an existing ~/.hermes directory into NOVA_HOME
    Migrate {
        /// Source ~/.hermes directory (opened read-only)
        #[arg(long)]
        from_hermes: PathBuf,
    },
    /// Run reproducible benchmarks
    Bench {
        #[command(subcommand)]
        kind: BenchCommands,
    },
    /// Inspect or manipulate Nova's four-tier memory engine
    Memory {
        #[command(subcommand)]
        action: MemoryCommands,
    },
}

#[derive(Subcommand)]
enum BenchCommands {
    /// Run the four-tier memory recall, semantic-bridge, and bi-temporal supersession benchmark
    Memory {
        #[arg(long, default_value = "benchmarks/memory_eval_dataset.json")]
        dataset: PathBuf,
        /// Exit non-zero if any case fails
        #[arg(long)]
        strict: bool,
    },
}

#[derive(Subcommand)]
enum MemoryCommands {
    Stats,
    Recall {
        query: String,
    },
    Retain {
        #[arg(long, default_value = "fact")]
        kind: String,
        #[arg(long)]
        subject: String,
        #[arg(long)]
        content: String,
        #[arg(long)]
        tags: Option<String>,
        #[arg(long)]
        decay_exempt: bool,
    },
    Reflect,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    if let Err(err) = run().await {
        eprintln!("nova error: {err}");
        std::process::exit(1);
    }
}

async fn run() -> Result<()> {
    let cli = Cli::parse();
    let home = NovaHome::resolve(cli.home)?;

    match cli.command {
        Commands::Init { seed_demo } => cmd_init(&home, seed_demo),
        Commands::Doctor => cmd_doctor(&home).await,
        Commands::Serve { bind, seed_demo } => cmd_serve(&home, bind, seed_demo).await,
        Commands::Migrate { from_hermes } => {
            home.ensure_layout()?;
            let (cfg, _) = NovaConfig::load_from_home(&home)?;
            let store = MemoryStore::open(&home.db_path(&cfg.memory.db_filename))?;
            let rep = migrate_from_hermes_readonly(&from_hermes, &home, &store)?;
            println!("{}", serde_json::to_string_pretty(&rep)?);
            Ok(())
        }
        Commands::Bench {
            kind: BenchCommands::Memory { dataset, strict },
        } => {
            let report = run_memory_benchmark(&dataset).await?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            if strict && report.passed_cases != report.total_cases {
                std::process::exit(2);
            }
            Ok(())
        }
        Commands::Memory { action } => cmd_memory(&home, action).await,
    }
}

fn cmd_init(home: &NovaHome, seed_demo: bool) -> Result<()> {
    home.ensure_layout()?;
    if !home.config_path().exists() {
        let default_toml = toml::to_string_pretty(&NovaConfig::default())
            .map_err(|e| nova_core::NovaError::Config(e.to_string()))?;
        std::fs::write(home.config_path(), default_toml)?;
    }
    if !home.soul_path().exists() {
        std::fs::write(
            home.soul_path(),
            "# SOUL.md — Nova\n\nI am Nova, an equal one-on-one partner.\n- Direct, opinionated, candid, human-speaking.\n- Three hard boundaries: keep private data private; confirm before external side effects; never speak on the user's behalf in group chats.\n",
        )?;
    }
    if !home.user_path().exists() {
        std::fs::write(
            home.user_path(),
            "# USER.md\n\n- Keep this Hot profile concise and static; store detailed life facts inside Warm memory.\n",
        )?;
    }
    if !home.memory_md_path().exists() {
        std::fs::write(
            home.memory_md_path(),
            "# MEMORY.md — System & Topic Map\n\n- Warm memory lives in `nova_memory.sqlite` (`L0-L2` + `life_index`).\n",
        )?;
    }

    let (cfg, _) = NovaConfig::load_from_home(home)?;
    let store = MemoryStore::open(&home.db_path(&cfg.memory.db_filename))?;
    let sched = NovaScheduler::new(store.clone(), cfg.scheduler.clone())?;
    sched.seed_default_nova_jobs()?;
    if seed_demo {
        seed_showcase_data(&store, &cfg)?;
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "ok": true,
            "nova_home": home.root().display().to_string(),
            "seeded_demo": seed_demo
        }))?
    );
    Ok(())
}

async fn cmd_doctor(home: &NovaHome) -> Result<()> {
    let (cfg, env_map) = NovaConfig::load_from_home(home)?;
    let db_path = home.db_path(&cfg.memory.db_filename);
    let db_exists = db_path.exists();
    let vec_version = if db_exists {
        let store = MemoryStore::open(&db_path)?;
        store.with_conn(|conn| {
            conn.query_row("SELECT vec_version()", [], |r| r.get::<_, String>(0))
                .map_err(Into::into)
        })?
    } else {
        let store = MemoryStore::open_in_memory()?;
        store.with_conn(|conn| {
            conn.query_row("SELECT vec_version()", [], |r| r.get::<_, String>(0))
                .map_err(Into::into)
        })?
    };

    let has_primary_key =
        NovaConfig::resolve_secret(&cfg.providers.primary.api_key_env, &env_map).is_some();
    let has_embed_key =
        NovaConfig::resolve_secret(&cfg.providers.embedding.api_key_env, &env_map).is_some();
    let sandbox = probe_sandbox_status(&cfg.sandbox.driver);

    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "nova_home": home.root().display().to_string(),
            "config_exists": home.config_path().exists(),
            "db_exists": db_exists,
            "sqlite_vec_version": vec_version,
            "primary_model": cfg.providers.primary.model,
            "primary_api_key_configured": has_primary_key,
            "embedding_enabled": cfg.providers.embedding.enabled,
            "embedding_api_key_configured": has_embed_key,
            "sandbox": sandbox,
            "readonly_zones_count": cfg.sandbox.readonly_zones.len(),
            "mcp_servers_configured": cfg.mcp_servers.len(),
        }))?
    );
    Ok(())
}

async fn cmd_memory(home: &NovaHome, action: MemoryCommands) -> Result<()> {
    home.ensure_layout()?;
    let (cfg, env_map) = NovaConfig::load_from_home(home)?;
    let store = MemoryStore::open(&home.db_path(&cfg.memory.db_filename))?;
    let emb = build_embedding_provider(&cfg, &env_map)?;
    match action {
        MemoryCommands::Stats => {
            println!("{}", serde_json::to_string_pretty(&store.stats()?)?);
        }
        MemoryCommands::Recall { query } => {
            let engine = RecallEngine::new(store, emb, cfg.memory.clone());
            let res = engine.recall(&RecallQuery::new(query)).await?;
            println!("{}", serde_json::to_string_pretty(&res)?);
        }
        MemoryCommands::Retain {
            kind,
            subject,
            content,
            tags,
            decay_exempt,
        } => {
            let tag_vec = tags
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .collect();
            let parsed_kind = AtomKind::parse(&kind)?;
            let out = store.retain_atom(NewAtomInput {
                id: None,
                kind: parsed_kind,
                subject,
                content,
                tags: tag_vec,
                confidence: 1.0,
                decay_exempt: decay_exempt || parsed_kind == AtomKind::Constraint,
                visibility: Visibility::Private,
                valid_from: None,
                valid_to: None,
                supersedes_id: None,
                supersede_reason: None,
                provenance: json!({"source": "cli"}),
            })?;
            println!("{}", serde_json::to_string_pretty(&out)?);
        }
        MemoryCommands::Reflect => {
            let reflector = Reflector::new(store, cfg.memory.decay_half_life_days);
            let rep = reflector.run_sleep_cycle(chrono::Utc::now())?;
            println!("{}", serde_json::to_string_pretty(&rep)?);
        }
    }
    Ok(())
}

async fn cmd_serve(home: &NovaHome, bind_override: Option<String>, seed_demo: bool) -> Result<()> {
    home.ensure_layout()?;
    let (mut cfg, env_map) = NovaConfig::load_from_home(home)?;
    if let Some(b) = bind_override {
        cfg.channels.web_studio.bind = b;
    }

    let store = MemoryStore::open(&home.db_path(&cfg.memory.db_filename))?;
    let scheduler = Arc::new(NovaScheduler::new(store.clone(), cfg.scheduler.clone())?);
    scheduler.seed_default_nova_jobs()?;

    if seed_demo && store.stats()?.atoms_active == 0 {
        seed_showcase_data(&store, &cfg)?;
    }

    let emb = build_embedding_provider(&cfg, &env_map)?;
    let recall = Arc::new(RecallEngine::new(store.clone(), emb, cfg.memory.clone()));
    let router = Arc::new(TieredModelRouter::from_config(&cfg.providers, &env_map)?);
    let has_primary_key =
        NovaConfig::resolve_secret(&cfg.providers.primary.api_key_env, &env_map).is_some();

    let policy = PolicyEngine::from_config(&cfg.sandbox);
    let sandbox = build_default_driver(&cfg.sandbox.driver);
    let skills = SkillLoader::scan_dir(&home.skills_dir())?;
    let exa_key = NovaConfig::resolve_secret(&cfg.web.exa_api_key_env, &env_map);
    let web_cascade = WebCascade::new(cfg.web.clone(), exa_key)?;
    let mcp_pool = LazyMcpPool::new(cfg.mcp_servers.clone());

    let tools = Arc::new(nova_tools::ToolRegistry::new(
        store.clone(),
        Arc::clone(&recall),
        policy,
        sandbox,
        skills,
        web_cascade,
        mcp_pool.clone(),
        home.root().to_path_buf(),
        home.artifacts_dir(),
        cfg.compaction.tool_output_inline_max_chars,
    ));

    let hot_context = HotContext::load(home, &cfg.memory)?;
    let events = EventStreamHub::new(cfg.channels.web_studio.sse_replay_buffer_size);
    let approvals = ApprovalHub::default();
    let orchestrator = Arc::new(AgentOrchestrator::new(
        cfg.clone(),
        store.clone(),
        Arc::clone(&recall),
        router,
        tools,
        hot_context,
        events,
        approvals,
        has_primary_key,
    ));

    let tg_token = NovaConfig::resolve_secret(&cfg.channels.telegram.bot_token_env, &env_map);
    let tg_chat = NovaConfig::resolve_secret(&cfg.channels.telegram.allowed_chat_id_env, &env_map)
        .map(|s| s.expose().to_string());
    let tg_client = if cfg.channels.telegram.enabled {
        tg_token
            .as_ref()
            .and_then(|t| TelegramBotClient::new(t.clone()).ok())
    } else {
        None
    };

    let wx_base = NovaConfig::resolve_secret(&cfg.channels.weixin.base_url_env, &env_map)
        .map(|s| s.expose().to_string());
    let wx_acc = NovaConfig::resolve_secret(&cfg.channels.weixin.account_id_env, &env_map)
        .map(|s| s.expose().to_string());
    let wx_client = if cfg.channels.weixin.enabled {
        if let (Some(base), Some(acc)) = (wx_base, wx_acc.clone()) {
            WeixinIlinkClient::new(base, "", acc).ok()
        } else {
            None
        }
    } else {
        None
    };

    let delivery = DeliveryRouter::new(
        store.clone(),
        cfg.channels.web_studio.public_url.clone(),
        cfg.channels.weixin.long_form_archive_threshold_chars,
        cfg.channels.weixin.chunk_max_chars,
        wx_acc,
        tg_chat,
        wx_client,
        tg_client,
    )?;

    // Background idle MCP process reaper (reclaims stdio MCP RAM after idle TTL)
    let reaper_pool = mcp_pool.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        loop {
            interval.tick().await;
            let reaped = reaper_pool.reap_idle().await;
            if reaped > 0 {
                tracing::info!(reaped, "reaped idle stdio MCP processes");
            }
        }
    });

    let pw_hash = NovaConfig::resolve_secret(&cfg.channels.web_studio.password_hash_env, &env_map)
        .map(|s| s.expose().to_string())
        .unwrap_or_default();
    let sess_secret =
        NovaConfig::resolve_secret(&cfg.channels.web_studio.session_secret_env, &env_map)
            .map(|s| s.expose().to_string())
            .unwrap_or_default();

    let state = WebStudioState {
        cfg: cfg.clone(),
        home: home.clone(),
        store,
        recall,
        orchestrator,
        delivery,
        scheduler,
        mcp_pool,
        password_hash: pw_hash,
        session_secret: sess_secret,
        telegram_bot_token: tg_token.map(|s| s.expose().to_string()).unwrap_or_default(),
        started_at: Instant::now(),
    };

    let app = build_router(state);
    let bind_addr = cfg.channels.web_studio.bind.clone();
    let base_path = cfg.channels.web_studio.base_path.clone();
    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    tracing::info!("Nova Studio listening on http://{bind_addr}{base_path}/");
    axum::serve(listener, app).await?;
    Ok(())
}

fn build_embedding_provider(
    cfg: &NovaConfig,
    env_map: &std::collections::HashMap<String, nova_core::SecretString>,
) -> Result<Arc<dyn EmbeddingProvider>> {
    if cfg.providers.embedding.enabled
        && let Some(key) = NovaConfig::resolve_secret(&cfg.providers.embedding.api_key_env, env_map)
    {
        return Ok(Arc::new(OpenAiEmbeddingProvider::new(
            &cfg.providers.embedding.base_url,
            &cfg.providers.embedding.model,
            cfg.providers.embedding.dimensions,
            key,
            cfg.providers.embedding.timeout_secs,
        )?));
    }
    Ok(Arc::new(NoopEmbeddingProvider))
}

/// Seeds universal anonymized developer + everyday showcase data for `--seed-demo` evaluation & live UI preview.
/// Uses English as the canonical open-source default while indexing bilingual trigger keywords so both EN and ZH queries hit in < 1 ms.
fn seed_showcase_data(store: &MemoryStore, cfg: &NovaConfig) -> Result<()> {
    store.retain_atom(NewAtomInput {
        id: Some("atom_allergy_peanut".to_string()),
        kind: AtomKind::Constraint,
        subject: "Severe Peanut & Tree-Nut Allergy".to_string(),
        content: "Severe peanut and tree-nut allergy: always warn against peanut oil, satay sauce, crushed peanuts, and cashews when recommending restaurants or recipes, and remind to verify cross-contamination with the kitchen.".to_string(),
        tags: vec![
            "dining".to_string(),
            "allergy".to_string(),
            "peanut".to_string(),
            "safety".to_string(),
            "饮食".to_string(),
            "过敏".to_string(),
            "花生".to_string(),
            "安全".to_string(),
        ],
        confidence: 1.0,
        decay_exempt: true,
        visibility: Visibility::Private,
        valid_from: Some("2025-09-01T00:00:00+00:00".to_string()),
        valid_to: None,
        supersedes_id: None,
        supersede_reason: None,
        provenance: json!({"source": "demo_seed"}),
    })?;
    store.retain_atom(NewAtomInput {
        id: Some("atom_backend_v1".to_string()),
        kind: AtomKind::Preference,
        subject: "Default Backend Architecture".to_string(),
        content: "2025Q4 baseline: build new services as Python FastAPI + Redis microservices."
            .to_string(),
        tags: vec![
            "backend".to_string(),
            "architecture".to_string(),
            "framework".to_string(),
            "Python".to_string(),
            "后端".to_string(),
            "架构".to_string(),
            "框架".to_string(),
        ],
        confidence: 0.9,
        decay_exempt: false,
        visibility: Visibility::Shared,
        valid_from: Some("2025-10-01T00:00:00+00:00".to_string()),
        valid_to: None,
        supersedes_id: None,
        supersede_reason: None,
        provenance: json!({"source": "demo_seed"}),
    })?;
    store.retain_atom(NewAtomInput {
        id: Some("atom_backend_v2".to_string()),
        kind: AtomKind::Preference,
        subject: "Default Backend Architecture".to_string(),
        content: "2026Q2 current standard: build new services as a single Rust Axum + SQLite binary targeting < 15 MiB resident RSS, retiring resident interpreted microservices.".to_string(),
        tags: vec![
            "backend".to_string(),
            "architecture".to_string(),
            "framework".to_string(),
            "Rust".to_string(),
            "Axum".to_string(),
            "SQLite".to_string(),
            "后端".to_string(),
            "架构".to_string(),
            "框架".to_string(),
        ],
        confidence: 1.0,
        decay_exempt: false,
        visibility: Visibility::Shared,
        valid_from: Some("2026-04-15T00:00:00+00:00".to_string()),
        valid_to: None,
        supersedes_id: Some("atom_backend_v1".to_string()),
        supersede_reason: Some(
            "Single-VPS memory footprint and operational overhead dropped sharply after moving to a single Rust Axum + SQLite binary."
                .to_string(),
        ),
        provenance: json!({"source": "demo_seed"}),
    })?;
    store.retain_atom(NewAtomInput {
        id: Some("atom_db_migration_rule".to_string()),
        kind: AtomKind::Constraint,
        subject: "Zero-Downtime Postgres Indexing".to_string(),
        content: "Always use CREATE INDEX CONCURRENTLY when adding indexes to large PostgreSQL production tables; never lock writes during peak traffic.".to_string(),
        tags: vec![
            "database".to_string(),
            "PostgreSQL".to_string(),
            "index".to_string(),
            "SQL".to_string(),
            "CONCURRENTLY".to_string(),
            "数据库".to_string(),
            "索引".to_string(),
        ],
        confidence: 1.0,
        decay_exempt: true,
        visibility: Visibility::Shared,
        valid_from: Some("2026-01-10T00:00:00+00:00".to_string()),
        valid_to: None,
        supersedes_id: None,
        supersede_reason: None,
        provenance: json!({"source": "demo_seed"}),
    })?;
    let valid_from = (chrono::Utc::now() - chrono::Duration::days(2)).to_rfc3339();
    let valid_to = (chrono::Utc::now() + chrono::Duration::days(10)).to_rfc3339();
    store.retain_atom(NewAtomInput {
        id: Some("atom_talk_foresight".to_string()),
        kind: AtomKind::Foresight,
        subject: "Next Week Tech Talk Checklist".to_string(),
        content: "Export offline PDF slides before next Friday's tech talk and verify the local loopback demo in case venue Wi-Fi drops.".to_string(),
        tags: vec![
            "talk".to_string(),
            "slides".to_string(),
            "presentation".to_string(),
            "demo".to_string(),
            "技术分享".to_string(),
            "演讲".to_string(),
            "幻灯片".to_string(),
        ],
        confidence: 0.95,
        decay_exempt: false,
        visibility: Visibility::Private,
        valid_from: Some(valid_from),
        valid_to: Some(valid_to),
        supersedes_id: None,
        supersede_reason: None,
        provenance: json!({"source": "demo_seed"}),
    })?;

    store.upsert_scene(
        "nova://scenes/dining-safety",
        "Dining & Allergy Safety",
        "Automatically surfaces severe peanut and tree-nut allergy safeguards during restaurant, cuisine, or recipe discussions.",
        "1) Pinned Safeguard: severe peanut and tree-nut allergy;\n2) Dining Rule: when suggesting Thai, Southeast Asian dishes, or desserts, proactively warn against peanut oil, satay sauce, crushed peanuts, and cashews, and ask the kitchen about cross-contamination.",
        &["atom_allergy_peanut".to_string()],
        &[
            "Thai".to_string(),
            "dinner".to_string(),
            "restaurant".to_string(),
            "menu".to_string(),
            "泰国菜".to_string(),
            "餐厅".to_string(),
            "点餐".to_string(),
            "聚餐".to_string(),
            "招牌菜".to_string(),
        ],
        Visibility::Private,
    )?;
    store.upsert_scene(
        "nova://scenes/backend-architecture",
        "Backend Architecture & Database Rules",
        "Groups the active Rust Axum + SQLite architecture decision with zero-downtime PostgreSQL indexing rules.",
        "1) Active Decision (2026Q2): default new services to a single Rust Axum + SQLite binary;\n2) Production Safeguard: always add large PostgreSQL table indexes with CREATE INDEX CONCURRENTLY.",
        &[
            "atom_backend_v2".to_string(),
            "atom_db_migration_rule".to_string(),
        ],
        &[
            "backend".to_string(),
            "service".to_string(),
            "framework".to_string(),
            "SQL".to_string(),
            "index".to_string(),
            "migration".to_string(),
            "后端".to_string(),
            "新服务".to_string(),
            "框架".to_string(),
            "起手".to_string(),
            "索引".to_string(),
            "迁移".to_string(),
        ],
        Visibility::Shared,
    )?;
    store.create_l3_proposal(
        "USER.md",
        "Add compact dining safety & engineering pointers to core profile",
        "- Always enforce peanut & tree-nut allergy checks on dining recommendations; default new backend services to single-binary Rust Axum + SQLite.",
        "Both constraints triggered frequently in recent sessions; adding a compact index line keeps every turn safe while preserving minimal prompt overhead.",
    )?;

    let delivery = DeliveryRouter::new(
        store.clone(),
        cfg.channels.web_studio.public_url.clone(),
        1800,
        1400,
        None,
        None,
        None,
        None,
    )?;
    delivery.archive_article(
        "architecture",
        "Nova Four-Tier Bi-Temporal Memory & Kernel Sandbox",
        "# Nova Four-Tier Memory & Security Boundary\n\nNova consolidates long-term memory, vector search, and conversation state into a single SQLite file. Before every substantive turn, it fuses four parallel retrieval signals in sub-millisecond latency while enforcing Linux Landlock kernel isolation and taint-gated approvals.\n\n```mermaid\nflowchart LR\n    User[\"User Prompt\"] --> Gate{\"0 ms Chitchat Gate\"}\n    Gate -->|\"Greeting\"| LLM[\"Multi-Provider Router\"]\n    Gate -->|\"Recall\"| RRF[\"4-Signal Parallel Fusion\\nFTS5 · sqlite-vec · Graph · Time\"]\n    RRF --> Pack[\"Token Budget Packer\\nPinned Safeguards Verbatim\"]\n    Pack --> LLM\n    LLM --> Sandbox[\"Landlock + TaintGate\"]\n    Sandbox --> Studio[\"Nova Studio & Channels\"]\n```\n\n## Core Engineering Principles\n\n- **Single-Binary Low Footprint**: Rust 2024 + bundled SQLite + embedded Web Studio, measured at ~10–12 MiB live Linux RSS.\n- **Non-Destructive Evolution**: Superseded decisions retire automatically into `supersession_log` so outdated conclusions never pollute active turns.\n",
    )?;
    delivery.archive_article(
        "fable",
        "Daily Fable · The Glass Pendulum (Goodhart's Law)",
        "# The Glass Pendulum\n\nTo reward his most punctual apprentice, the town clockmaker announced he would pay daily wages strictly by counting how many times each pendulum swung. Within a month, every apprentice had stripped out the gears, leaving only hollow glass pendulums whipping back and forth at dazzling speed.\n\n> When a measure becomes a target, it ceases to be a good measure.\n\n```mermaid\nflowchart LR\n    Metric[\"Proxy Metric\"] --> Target[\"Sole Incentive\"]\n    Target --> Gaming[\"Strip Gears to Farm Score\"]\n    Gaming --> Drift[\"True System Goal Lost\"]\n```\n",
    )?;
    Ok(())
}
