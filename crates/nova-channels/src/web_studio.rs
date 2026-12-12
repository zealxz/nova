use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::{OriginalUri, Path as AxumPath, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::stream::{self, Stream};
use hmac::{Hmac, Mac};
use nova_core::{ChannelKind, NovaConfig, NovaHome, TraceRecorder};
use nova_memory::{MemoryStore, RecallEngine, RecallQuery, Reflector};
use nova_sandbox::probe_sandbox_status;
use nova_scheduler::NovaScheduler;
use nova_tools::LazyMcpPool;
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;

use crate::delivery::{DeliveryPayload, DeliveryRouter};
use crate::orchestrator::AgentOrchestrator;
use crate::telegram::verify_telegram_mini_app_init_data;

type HmacSha256 = Hmac<Sha256>;

#[derive(RustEmbed)]
#[folder = "../../web/dist"]
struct StudioAssets;

#[derive(Clone)]
pub struct WebStudioState {
    pub cfg: NovaConfig,
    pub home: NovaHome,
    pub store: MemoryStore,
    pub recall: Arc<RecallEngine>,
    pub orchestrator: Arc<AgentOrchestrator>,
    pub delivery: DeliveryRouter,
    pub scheduler: Arc<NovaScheduler>,
    pub mcp_pool: LazyMcpPool,
    pub password_hash: String,
    pub session_secret: String,
    pub telegram_bot_token: String,
    pub started_at: Instant,
}

#[derive(Debug, Deserialize)]
struct LoginRequest {
    password: String,
}

#[derive(Debug, Deserialize)]
struct TmaAuthRequest {
    init_data: String,
}

#[derive(Debug, Deserialize)]
struct CreateThreadRequest {
    title: String,
}

#[derive(Debug, Deserialize)]
struct ChatSubmitRequest {
    message: String,
    reasoning_effort: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RecallTestRequest {
    query: String,
}

#[derive(Debug, Deserialize)]
struct DecisionRequest {
    approved: bool,
}

#[derive(Debug, Deserialize)]
struct EventsQuery {
    last_event_id: Option<u64>,
}

#[derive(Debug, Serialize)]
struct HealthResponse {
    status: &'static str,
    version: &'static str,
    uptime_secs: u64,
    sandbox: nova_sandbox::SandboxDoctorStatus,
    mcp: nova_tools::McpPoolStatus,
    auth_required: bool,
    primary_model: String,
}

pub fn build_router(state: WebStudioState) -> Router {
    let api = Router::new()
        .route("/health", get(handle_health))
        .route("/auth/status", get(handle_auth_status))
        .route("/auth/login", post(handle_login))
        .route("/auth/tma", post(handle_tma_auth))
        .route("/auth/logout", post(handle_logout))
        .route("/events", get(handle_sse_events))
        .route(
            "/threads",
            get(handle_list_threads).post(handle_create_thread),
        )
        .route("/threads/{id}/messages", get(handle_thread_messages))
        .route("/threads/{id}/chat", post(handle_chat_submit))
        .route("/memory/stats", get(handle_memory_stats))
        .route("/memory/graph", get(handle_memory_graph))
        .route("/memory/recall", post(handle_memory_recall))
        .route("/memory/reflect", post(handle_memory_reflect))
        .route("/memory/supersessions", get(handle_supersessions))
        .route("/memory/proposals", get(handle_list_proposals))
        .route(
            "/memory/proposals/{id}/resolve",
            post(handle_resolve_proposal),
        )
        .route("/traces", get(handle_list_traces))
        .route("/traces/{id}", get(handle_get_trace))
        .route("/articles", get(handle_list_articles))
        .route("/articles/{id}", get(handle_get_article))
        .route("/approvals", get(handle_list_approvals))
        .route("/approvals/{id}/decide", post(handle_decide_approval))
        .route("/delivery/status", get(handle_delivery_status))
        .route("/scheduler/jobs", get(handle_list_jobs))
        .route("/widgets", get(handle_readonly_widgets))
        .route("/internal/notify", post(handle_internal_notify))
        .fallback(|| async {
            (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": "api endpoint not found" })),
            )
        });

    let inner = Router::new()
        .nest("/api", api)
        .fallback(serve_spa_fallback)
        .with_state(state.clone());

    let base = normalize_base_path(&state.cfg.channels.web_studio.base_path);
    if base.is_empty() {
        inner
    } else {
        let redirect_target = format!("{base}/");
        let slash_base = format!("{base}/");
        Router::new()
            .route(
                "/",
                get(move || async move { axum::response::Redirect::temporary(&redirect_target) }),
            )
            .route(&slash_base, get(serve_index))
            .route("/health", get(handle_health))
            .with_state(state)
            .nest(&base, inner)
    }
}

fn normalize_base_path(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "/" {
        return String::new();
    }
    let prefixed = if trimmed.starts_with('/') {
        trimmed.to_string()
    } else {
        format!("/{trimmed}")
    };
    prefixed.trim_end_matches('/').to_string()
}

fn auth_required(state: &WebStudioState) -> bool {
    !state.password_hash.trim().is_empty() && state.session_secret.len() >= 16
}

fn is_authenticated(state: &WebStudioState, headers: &HeaderMap) -> bool {
    if !auth_required(state) {
        return true;
    }
    let Some(cookie_hdr) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    for part in cookie_hdr.split(';') {
        if let Some((k, v)) = part.trim().split_once('=')
            && k == "nova_session"
        {
            return verify_session_token(v, &state.session_secret);
        }
    }
    false
}

fn sign_session_token(secret: &str) -> String {
    let ts = chrono::Utc::now().timestamp();
    let payload = format!("nova:{ts}");
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC key");
    mac.update(payload.as_bytes());
    let sig = hex::encode(mac.finalize().into_bytes());
    format!("{payload}.{sig}")
}

fn constant_time_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn verify_session_token(token: &str, secret: &str) -> bool {
    let Some((payload, sig_hex)) = token.split_once('.') else {
        return false;
    };
    let Some(ts_str) = payload.strip_prefix("nova:") else {
        return false;
    };
    let Ok(ts) = ts_str.parse::<i64>() else {
        return false;
    };
    let now = chrono::Utc::now().timestamp();
    if ts > now + 300 || now - ts > 604_800 {
        return false;
    }
    let Ok(sig_bytes) = hex::decode(sig_hex) else {
        return false;
    };
    let Ok(mut mac) = HmacSha256::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(payload.as_bytes());
    mac.verify_slice(&sig_bytes).is_ok()
}

pub fn hash_password_sha256(password: &str, salt: &str) -> String {
    let mut h = Sha256::new();
    h.update(salt.as_bytes());
    h.update(b":");
    h.update(password.as_bytes());
    format!("sha256${salt}${}", hex::encode(h.finalize()))
}

fn verify_password(password: &str, stored_hash: &str) -> bool {
    let parts: Vec<&str> = stored_hash.split('$').collect();
    if parts.len() == 3 && parts[0] == "sha256" {
        let computed = hash_password_sha256(password, parts[1]);
        constant_time_eq_bytes(
            computed.to_ascii_lowercase().as_bytes(),
            stored_hash.to_ascii_lowercase().as_bytes(),
        )
    } else {
        false
    }
}

fn require_auth(
    state: &WebStudioState,
    headers: &HeaderMap,
) -> Result<(), (StatusCode, Json<Value>)> {
    if is_authenticated(state, headers) {
        Ok(())
    } else {
        Err((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "authentication required" })),
        ))
    }
}

async fn handle_health(State(state): State<WebStudioState>) -> Json<HealthResponse> {
    let mcp = state.mcp_pool.status().await;
    Json(HealthResponse {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        uptime_secs: state.started_at.elapsed().as_secs(),
        sandbox: probe_sandbox_status(&state.cfg.sandbox.driver),
        mcp,
        auth_required: auth_required(&state),
        primary_model: state.cfg.providers.primary.model.clone(),
    })
}

async fn handle_auth_status(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Json<Value> {
    Json(json!({
        "auth_required": auth_required(&state),
        "authenticated": is_authenticated(&state, &headers),
    }))
}

async fn handle_login(
    State(state): State<WebStudioState>,
    Json(req): Json<LoginRequest>,
) -> Response {
    if !auth_required(&state) {
        return Json(json!({ "ok": true })).into_response();
    }
    if !verify_password(&req.password, &state.password_hash) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "invalid password" })),
        )
            .into_response();
    }
    let token = sign_session_token(&state.session_secret);
    let cookie = format!("nova_session={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age=604800");
    ([(header::SET_COOKIE, cookie)], Json(json!({ "ok": true }))).into_response()
}

async fn handle_tma_auth(
    State(state): State<WebStudioState>,
    Json(req): Json<TmaAuthRequest>,
) -> Response {
    if state.telegram_bot_token.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Telegram bot token not configured" })),
        )
            .into_response();
    }
    match verify_telegram_mini_app_init_data(&req.init_data, &state.telegram_bot_token) {
        Ok(fields) => {
            let token = sign_session_token(&state.session_secret);
            let cookie = format!(
                "nova_session={token}; Path=/; HttpOnly; SameSite=None; Secure; Max-Age=86400"
            );
            (
                [(header::SET_COOKIE, cookie)],
                Json(json!({ "ok": true, "tma_user": fields.get("user") })),
            )
                .into_response()
        }
        Err(e) => (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn handle_logout() -> Response {
    let cookie = "nova_session=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0".to_string();
    ([(header::SET_COOKIE, cookie)], Json(json!({ "ok": true }))).into_response()
}

/// AG-UI Resumable SSE endpoint supporting `Last-Event-ID` header or query parameter replay.
async fn handle_sse_events(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    Query(q): Query<EventsQuery>,
) -> Result<
    Sse<impl Stream<Item = std::result::Result<Event, Infallible>>>,
    (StatusCode, Json<Value>),
> {
    require_auth(&state, &headers)?;
    let last_id = q
        .last_event_id
        .or_else(|| {
            headers
                .get("last-event-id")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok())
        })
        .unwrap_or(0);

    let replayed = if last_id > 0 {
        state.orchestrator.events().replay_since(last_id).await
    } else {
        Vec::new()
    };
    let rx = state.orchestrator.events().subscribe();

    let replay_stream = stream::iter(replayed.into_iter().map(|seq| {
        let data = serde_json::to_string(&seq.event).unwrap_or_else(|_| "{}".to_string());
        Ok::<Event, Infallible>(Event::default().id(seq.id.to_string()).data(data))
    }));

    let live_stream = BroadcastStream::new(rx).filter_map(move |item| match item {
        Ok(seq) if seq.id > last_id => {
            let data = serde_json::to_string(&seq.event).unwrap_or_else(|_| "{}".to_string());
            Some(Ok::<Event, Infallible>(
                Event::default().id(seq.id.to_string()).data(data),
            ))
        }
        _ => None,
    });

    Ok(Sse::new(replay_stream.chain(live_stream)).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keepalive"),
    ))
}

async fn handle_list_threads(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let threads = state.store.list_threads().map_err(internal_err)?;
    Ok(Json(json!({ "threads": threads })))
}

async fn handle_create_thread(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    Json(req): Json<CreateThreadRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let title = if req.title.trim().is_empty() {
        "New Branch Thread"
    } else {
        req.title.trim()
    };
    let id = state
        .store
        .create_branch_thread(title)
        .map_err(internal_err)?;
    Ok(Json(json!({ "id": id, "title": title })))
}

async fn handle_thread_messages(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let messages = state
        .store
        .load_thread_messages(&id, 100)
        .map_err(internal_err)?;
    Ok(Json(json!({ "thread_id": id, "messages": messages })))
}

async fn handle_chat_submit(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(thread_id): AxumPath<String>,
    Json(req): Json<ChatSubmitRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let text = req.message.trim().to_string();
    if text.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "message cannot be empty" })),
        ));
    }
    let orch = Arc::clone(&state.orchestrator);
    let tid = thread_id.clone();
    let effort = req.reasoning_effort.clone();
    tokio::spawn(async move {
        let _ = orch
            .run_turn(&tid, &text, ChannelKind::WebStudio, effort)
            .await;
    });
    Ok(Json(
        json!({ "status": "accepted", "thread_id": thread_id }),
    ))
}

async fn handle_memory_stats(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let stats = state.store.stats().map_err(internal_err)?;
    Ok(Json(serde_json::to_value(stats).unwrap_or(Value::Null)))
}

async fn handle_memory_graph(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let snap = state.store.graph_snapshot(120).map_err(internal_err)?;
    Ok(Json(serde_json::to_value(snap).unwrap_or(Value::Null)))
}

async fn handle_memory_recall(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    Json(req): Json<RecallTestRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let res = state
        .recall
        .recall(&RecallQuery::new(req.query))
        .await
        .map_err(internal_err)?;
    Ok(Json(serde_json::to_value(res).unwrap_or(Value::Null)))
}

async fn handle_memory_reflect(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let reflector = Reflector::new(state.store.clone(), state.cfg.memory.decay_half_life_days);
    let report = reflector
        .run_sleep_cycle(chrono::Utc::now())
        .map_err(internal_err)?;
    Ok(Json(serde_json::to_value(report).unwrap_or(Value::Null)))
}

async fn handle_supersessions(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let entries = state.store.list_supersessions(50).map_err(internal_err)?;
    Ok(Json(json!({ "entries": entries })))
}

async fn handle_list_proposals(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let proposals = state.store.list_l3_proposals(false).map_err(internal_err)?;
    Ok(Json(json!({ "proposals": proposals })))
}

async fn handle_resolve_proposal(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<DecisionRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let resolved = state
        .store
        .resolve_l3_proposal(&id, req.approved)
        .map_err(internal_err)?;
    if let Some(prop) = &resolved
        && req.approved
    {
        let target = match prop.target_file.as_str() {
            "USER.md" => state.home.user_path(),
            "MEMORY.md" => state.home.memory_md_path(),
            _ => state.home.memory_md_path(),
        };
        let mut existing = std::fs::read_to_string(&target).unwrap_or_default();
        if !existing.ends_with('\n') && !existing.is_empty() {
            existing.push('\n');
        }
        existing.push_str(&prop.proposed_content);
        existing.push('\n');
        let _ = std::fs::write(&target, existing);
    }
    Ok(Json(json!({ "resolved": resolved })))
}

async fn handle_list_traces(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let traces = state
        .store
        .with_conn(|conn| TraceRecorder::list_recent_traces(conn, 40))
        .map_err(internal_err)?;
    Ok(Json(json!({ "traces": traces })))
}

async fn handle_get_trace(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let xray = state
        .store
        .with_conn(|conn| TraceRecorder::get_turn_xray(conn, &id))
        .map_err(internal_err)?;
    Ok(Json(json!({ "xray": xray })))
}

async fn handle_list_articles(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let articles = state.delivery.list_articles(60).map_err(internal_err)?;
    Ok(Json(json!({ "articles": articles })))
}

async fn handle_get_article(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let article = state.delivery.get_article(&id).map_err(internal_err)?;
    Ok(Json(json!({ "article": article })))
}

async fn handle_list_approvals(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let pending = state.orchestrator.approvals().list_pending().await;
    Ok(Json(json!({ "approvals": pending })))
}

async fn handle_decide_approval(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<DecisionRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let ok = state
        .orchestrator
        .approvals()
        .decide(&id, req.approved)
        .await;
    Ok(Json(json!({ "ok": ok, "approved": req.approved })))
}

async fn handle_delivery_status(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let snap = state.delivery.status_snapshot().map_err(internal_err)?;
    Ok(Json(serde_json::to_value(snap).unwrap_or(Value::Null)))
}

async fn handle_list_jobs(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let jobs = state.scheduler.list_jobs().map_err(internal_err)?;
    Ok(Json(json!({ "jobs": jobs })))
}

/// Exposes optional read-only JSON status widgets configured strictly inside personal `NOVA_HOME`.
async fn handle_readonly_widgets(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let mut cards = Vec::new();
    for w in &state.cfg.dashboard_widgets {
        let p = PathBuf::from(&w.json_path);
        let data = std::fs::read_to_string(&p)
            .ok()
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .unwrap_or_else(|| json!({ "status": "unavailable" }));
        cards.push(json!({
            "id": w.id,
            "title": w.title,
            "data": data,
        }));
    }
    Ok(Json(json!({ "widgets": cards })))
}

async fn handle_internal_notify(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    Json(payload): Json<DeliveryPayload>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let outcome = state
        .delivery
        .deliver(&payload)
        .await
        .map_err(internal_err)?;
    Ok(Json(serde_json::to_value(outcome).unwrap_or(Value::Null)))
}

async fn serve_index() -> Response {
    serve_embedded("index.html")
}

async fn serve_spa_fallback(
    State(state): State<WebStudioState>,
    OriginalUri(original_uri): OriginalUri,
    uri: axum::http::Uri,
) -> Response {
    let base = normalize_base_path(&state.cfg.channels.web_studio.base_path);
    if !base.is_empty() && original_uri.path() == base {
        return axum::response::Redirect::permanent(&format!("{base}/")).into_response();
    }
    let clean = uri.path().trim_start_matches('/');
    if clean.is_empty() || clean.contains("..") {
        return serve_embedded("index.html");
    }
    if StudioAssets::get(clean).is_some() {
        serve_embedded(clean)
    } else {
        serve_embedded("index.html")
    }
}

fn serve_embedded(path: &str) -> Response {
    match StudioAssets::get(path) {
        Some(content) => {
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            (
                [(header::CONTENT_TYPE, mime.as_ref().to_string())],
                content.data.into_owned(),
            )
                .into_response()
        }
        None => (
            StatusCode::NOT_FOUND,
            "Nova Studio frontend bundle not built; run `npm run build` in web/",
        )
            .into_response(),
    }
}

fn internal_err<E: std::fmt::Display>(err: E) -> (StatusCode, Json<Value>) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "error": err.to_string() })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    use crate::orchestrator::{ApprovalHub, EventStreamHub};
    use nova_core::{HotContext, NovaConfig, NovaHome, TieredModelRouter};
    use nova_memory::{
        AtomKind, MemoryStore, NewAtomInput, NoopEmbeddingProvider, RecallEngine, RetainOutcome,
        Visibility,
    };
    use nova_sandbox::{PolicyEngine, build_default_driver};
    use nova_tools::{LazyMcpPool, SkillLoader, ToolRegistry, WebCascade};
    use tempfile::tempdir;

    #[tokio::test]
    async fn web_studio_auth_guard_and_memory_api_roundtrip() {
        let dir = tempdir().unwrap();
        let home = NovaHome::from_path(dir.path());
        home.ensure_layout().unwrap();
        let cfg = NovaConfig::default();
        let store = MemoryStore::open(&home.db_path(&cfg.memory.db_filename)).unwrap();
        let RetainOutcome::Inserted { id: atom_id } = store
            .retain_atom(NewAtomInput {
                id: None,
                kind: AtomKind::Constraint,
                subject: "健康/运动禁忌".to_string(),
                content: "胆碱能性荨麻疹：中高强度运动前需提前服用氯雷他定，严格避免突然升温出汗"
                    .to_string(),
                tags: vec!["health".into(), "exercise".into()],
                confidence: 1.0,
                decay_exempt: true,
                visibility: Visibility::Private,
                valid_from: None,
                valid_to: None,
                supersedes_id: None,
                supersede_reason: None,
                provenance: json!({"source": "test"}),
            })
            .unwrap()
        else {
            panic!("expected Inserted outcome");
        };
        store
            .upsert_scene(
                "nova://scenes/health_exercise",
                "健康与运动执行场景",
                "跑步、健身等运动类问题强制关联胆碱能性荨麻疹防护约束。",
                "运动前提前服用氯雷他定。",
                std::slice::from_ref(&atom_id),
                &["跑步".into(), "5公里".into(), "操场".into()],
                Visibility::Private,
            )
            .unwrap();

        let recall = Arc::new(RecallEngine::new(
            store.clone(),
            Arc::new(NoopEmbeddingProvider),
            cfg.memory.clone(),
        ));
        let router =
            Arc::new(TieredModelRouter::from_config(&cfg.providers, &HashMap::new()).unwrap());
        let mcp_pool = LazyMcpPool::new(HashMap::new());
        let policy = PolicyEngine::from_config(&cfg.sandbox);
        let sandbox = build_default_driver(&cfg.sandbox.driver);
        let skills = SkillLoader::scan_dir(&home.skills_dir()).unwrap();
        let web_cascade = WebCascade::new(cfg.web.clone(), None).unwrap();
        let tools = Arc::new(ToolRegistry::new(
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
        let hot_context = HotContext::load(&home, &cfg.memory).unwrap();
        let events = EventStreamHub::new(64);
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
            false,
        ));
        let delivery = DeliveryRouter::new(
            store.clone(),
            "http://127.0.0.1",
            1200,
            1800,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let scheduler = Arc::new(NovaScheduler::new(store.clone(), cfg.scheduler.clone()).unwrap());
        let state = WebStudioState {
            cfg,
            home,
            store,
            recall,
            orchestrator,
            delivery,
            scheduler,
            mcp_pool,
            password_hash: hash_password_sha256("nova-secret", "salt123"),
            session_secret: "unit-test-hmac-secret".to_string(),
            telegram_bot_token: String::new(),
            started_at: Instant::now(),
        };

        let app = build_router(state);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let base = format!("http://{addr}");

        // Root `/` and bare `/hub` redirect cleanly to `/hub/`
        let root_redir = client.get(format!("{base}/")).send().await.unwrap();
        assert_eq!(root_redir.status(), StatusCode::TEMPORARY_REDIRECT);
        assert_eq!(root_redir.headers().get(header::LOCATION).unwrap(), "/hub/");
        let bare_hub_redir = client.get(format!("{base}/hub")).send().await.unwrap();
        assert_eq!(bare_hub_redir.status(), StatusCode::PERMANENT_REDIRECT);
        assert_eq!(
            bare_hub_redir.headers().get(header::LOCATION).unwrap(),
            "/hub/"
        );

        // Root health probe responds 200
        let health = client.get(format!("{base}/health")).send().await.unwrap();
        assert_eq!(health.status(), StatusCode::OK);

        // Unauthenticated protected endpoint must return 401
        let denied = client
            .get(format!("{base}/hub/api/memory/graph"))
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);

        // Wrong password must return 401
        let bad_login = client
            .post(format!("{base}/hub/api/auth/login"))
            .json(&json!({ "password": "wrong" }))
            .send()
            .await
            .unwrap();
        assert_eq!(bad_login.status(), StatusCode::UNAUTHORIZED);

        // Valid login issues HttpOnly session cookie
        let ok_login = client
            .post(format!("{base}/hub/api/auth/login"))
            .json(&json!({ "password": "nova-secret" }))
            .send()
            .await
            .unwrap();
        assert_eq!(ok_login.status(), StatusCode::OK);
        let cookie_hdr = ok_login
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string();

        // Authenticated recall hits L1+L2 medical constraint for running
        let recall_resp = client
            .post(format!("{base}/hub/api/memory/recall"))
            .header(header::COOKIE, &cookie_hdr)
            .json(&json!({ "query": "今晚想去操场跑个5公里" }))
            .send()
            .await
            .unwrap();
        assert_eq!(recall_resp.status(), StatusCode::OK);
        let recall_json: Value = recall_resp.json().await.unwrap();
        assert!(!recall_json["skipped"].as_bool().unwrap());
        let body_str = recall_json.to_string();
        assert!(body_str.contains("胆碱能性荨麻疹"));

        // Embedded SPA index serves cleanly at /hub/ and static assets serve with 200
        let resp = client.get(format!("{base}/hub/")).send().await.unwrap();
        let status = resp.status();
        let html = resp.text().await.unwrap();
        assert_eq!(status, StatusCode::OK, "unexpected /hub/ response: {html}");
        assert!(
            html.contains("Nova Studio"),
            "unexpected /hub/ html: {html}"
        );
        let manifest = client
            .get(format!("{base}/hub/manifest.webmanifest"))
            .send()
            .await
            .unwrap();
        assert_eq!(manifest.status(), StatusCode::OK);
        let missing_api = client
            .get(format!("{base}/hub/api/nonexistent"))
            .send()
            .await
            .unwrap();
        assert_eq!(missing_api.status(), StatusCode::NOT_FOUND);
    }
}
