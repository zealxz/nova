use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::{DefaultBodyLimit, OriginalUri, Path as AxumPath, Query, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use futures_util::stream::{self, Stream};
use hmac::{Hmac, Mac};
use nova_core::config::McpServerConfig;
use nova_core::{
    Attachment, ChannelKind, ChatMessage, HttpLlmProvider, LlmRequest, ModelProfile, ModelTier,
    NovaConfig, NovaHome, ProviderKind, Role, SecretString, TraceRecorder,
    builtin_provider_templates, upsert_env_vars,
};
use nova_memory::{
    AtomKind, ImportRequest, MemoryStore, NewAtomInput, RecallEngine, RecallQuery, Reflector,
    Visibility, apply_llm_extracted_atoms, detect_and_apply_live_mutation,
    detect_pushback_conflict, estimate_import, extract_turns_for_llm, import_history,
    parse_llm_extracted_atoms,
};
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
    model_profile_id: Option<String>,
    #[serde(default)]
    attachments: Vec<Attachment>,
}

#[derive(Debug, Deserialize)]
struct RegenerateRequest {
    reasoning_effort: Option<String>,
    model_profile_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct UpsertModelRequest {
    id: String,
    label: String,
    #[serde(default)]
    provider_preset: String,
    #[serde(default)]
    kind: ProviderKind,
    base_url: String,
    #[serde(default)]
    api_key_env: String,
    /// Optional raw API key stored strictly in `$NOVA_HOME/.env` (0600), never returned via API.
    #[serde(default)]
    api_key: Option<String>,
    model: String,
    #[serde(default)]
    context_length: Option<usize>,
    #[serde(default)]
    reasoning_effort: Option<String>,
    #[serde(default)]
    preserve_reasoning_content: bool,
    #[serde(default)]
    allow_disable_thinking: bool,
    #[serde(default)]
    disable_thinking: bool,
    #[serde(default)]
    supports_vision: bool,
}

#[derive(Debug, Deserialize)]
struct TestModelRequest {
    profile_id: Option<String>,
    kind: Option<ProviderKind>,
    base_url: Option<String>,
    model: Option<String>,
    api_key: Option<String>,
    api_key_env: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CreateAtomRequest {
    kind: String,
    subject: String,
    content: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    decay_exempt: bool,
    #[serde(default)]
    visibility: Option<String>,
}

#[derive(Debug, Deserialize)]
struct UpdateAtomRequest {
    subject: String,
    content: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    decay_exempt: bool,
    #[serde(default)]
    visibility: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SaveHotFileRequest {
    content: String,
}

#[derive(Debug, Deserialize)]
struct ToggleJobRequest {
    enabled: bool,
}

#[derive(Debug, Deserialize)]
struct UpsertMcpRequest {
    name: String,
    #[serde(default = "default_stdio_transport")]
    transport: String,
    #[serde(default)]
    command: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    url: String,
    #[serde(default)]
    tier: Option<String>,
    #[serde(default)]
    idle_ttl_secs: Option<u64>,
    #[serde(default)]
    description: String,
}

fn default_stdio_transport() -> String {
    "stdio".to_string()
}

#[derive(Debug, Deserialize)]
struct RecallTestRequest {
    query: String,
}

#[derive(Debug, Deserialize)]
struct LiveCheckRequest {
    message: String,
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
        .route(
            "/threads/{id}",
            patch(handle_rename_thread).delete(handle_delete_thread),
        )
        .route("/threads/{id}/messages", get(handle_thread_messages))
        .route("/threads/{id}/chat", post(handle_chat_submit))
        .route("/threads/{id}/cancel", post(handle_chat_cancel))
        .route("/threads/{id}/regenerate", post(handle_chat_regenerate))
        .route("/models", get(handle_list_models).post(handle_upsert_model))
        .route("/models/test", post(handle_test_model))
        .route("/models/{id}", delete(handle_delete_model))
        .route("/memory/stats", get(handle_memory_stats))
        .route("/memory/graph", get(handle_memory_graph))
        .route("/memory/recall", post(handle_memory_recall))
        .route("/memory/reflect", post(handle_memory_reflect))
        .route(
            "/memory/import",
            post(handle_memory_import).layer(DefaultBodyLimit::max(64 * 1024 * 1024)),
        )
        .route(
            "/memory/import/estimate",
            post(handle_memory_import_estimate).layer(DefaultBodyLimit::max(64 * 1024 * 1024)),
        )
        .route("/memory/purge-demo", post(handle_purge_demo))
        .route("/memory/live-check", post(handle_memory_live_check))
        .route(
            "/memory/atoms",
            get(handle_list_atoms).post(handle_create_atom),
        )
        .route(
            "/memory/atoms/{id}",
            patch(handle_update_atom).delete(handle_delete_atom),
        )
        .route("/memory/hot", get(handle_get_hot_files))
        .route("/memory/hot/{file}", put(handle_save_hot_file))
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
        .route("/scheduler/jobs/{id}/toggle", post(handle_toggle_job))
        .route("/scheduler/jobs/{id}/run", post(handle_run_job_now))
        .route("/skills", get(handle_list_skills))
        .route("/mcp", get(handle_list_mcp).post(handle_upsert_mcp))
        .route("/mcp/{name}", delete(handle_delete_mcp))
        .route("/mcp/{name}/inspect", post(handle_inspect_mcp))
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
    let root_router = if base.is_empty() {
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
            .with_state(state.clone())
            .nest(&base, inner)
    };
    root_router.layer(middleware::from_fn_with_state(state, enforce_allowed_host))
}

fn extract_host_only(raw: &str) -> String {
    let trimmed = raw.trim().to_ascii_lowercase();
    if let Some(rest) = trimmed.strip_prefix('[') {
        if let Some((ip6, _)) = rest.split_once(']') {
            return ip6.to_string();
        }
        return rest.to_string();
    }
    match trimmed.rsplit_once(':') {
        Some((host, port)) if !host.contains(':') && port.chars().all(|c| c.is_ascii_digit()) => {
            host.to_string()
        }
        _ => trimmed,
    }
}

fn is_allowed_host(host_only: &str, state: &WebStudioState) -> bool {
    if host_only.is_empty() {
        return false;
    }
    if matches!(host_only, "localhost" | "127.0.0.1" | "::1") {
        return true;
    }
    if let Ok(parsed) = url::Url::parse(&state.cfg.channels.web_studio.public_url)
        && let Some(pub_host) = parsed.host_str()
    {
        let clean = pub_host
            .trim_matches(|c| c == '[' || c == ']')
            .to_ascii_lowercase();
        if host_only == clean {
            return true;
        }
    }
    let bind_host = extract_host_only(&state.cfg.channels.web_studio.bind);
    if !bind_host.is_empty()
        && !matches!(bind_host.as_str(), "0.0.0.0" | "::")
        && host_only == bind_host
    {
        return true;
    }
    if let Ok(extra) = std::env::var("NOVA_ALLOWED_HOSTS") {
        for item in extra.split(',') {
            let candidate = extract_host_only(item);
            if !candidate.is_empty() && host_only == candidate {
                return true;
            }
        }
    }
    false
}

/// Blocks DNS rebinding attacks by validating HTTP `Host` (or HTTP/2 `:authority`) against
/// loopback addresses, configured `public_url` host, explicit non-wildcard bind host, or `NOVA_ALLOWED_HOSTS`.
async fn enforce_allowed_host(
    State(state): State<WebStudioState>,
    req: Request,
    next: Next,
) -> Response {
    let raw_host = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string)
        .or_else(|| req.uri().host().map(ToString::to_string))
        .unwrap_or_default();
    let host_only = extract_host_only(&raw_host);
    if !is_allowed_host(&host_only, &state) {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "forbidden host header" })),
        )
            .into_response();
    }
    next.run(req).await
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
    let primary_model = state
        .orchestrator
        .router()
        .model_for(nova_core::ModelTier::Primary)
        .await;
    Json(HealthResponse {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        uptime_secs: state.started_at.elapsed().as_secs(),
        sandbox: probe_sandbox_status(&state.cfg.sandbox.driver),
        mcp,
        auth_required: auth_required(&state),
        primary_model,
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
    if text.is_empty() && req.attachments.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "message or attachment required" })),
        ));
    }
    let orch = Arc::clone(&state.orchestrator);
    let tid = thread_id.clone();
    let effort = req.reasoning_effort.clone();
    let model_profile_id = req.model_profile_id.clone();
    let attachments = req.attachments;
    tokio::spawn(async move {
        let _ = orch
            .run_turn_with_options(
                &tid,
                &text,
                ChannelKind::WebStudio,
                effort,
                model_profile_id,
                attachments,
                true,
            )
            .await;
    });
    Ok(Json(
        json!({ "status": "accepted", "thread_id": thread_id }),
    ))
}

async fn handle_rename_thread(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<CreateThreadRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let ok = state
        .store
        .rename_thread(&id, &req.title)
        .map_err(internal_err)?;
    Ok(Json(
        json!({ "ok": ok, "id": id, "title": req.title.trim() }),
    ))
}

async fn handle_delete_thread(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let ok = state.store.delete_thread(&id).map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": e.to_string() })),
        )
    })?;
    Ok(Json(json!({ "ok": ok, "id": id })))
}

async fn handle_chat_cancel(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let cancelled = state.orchestrator.cancel_thread_run(&id).await;
    Ok(Json(json!({ "ok": true, "cancelled": cancelled })))
}

async fn handle_chat_regenerate(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(thread_id): AxumPath<String>,
    Json(req): Json<RegenerateRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let Some(last_user_text) = state
        .store
        .delete_last_assistant_message(&thread_id)
        .map_err(internal_err)?
    else {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "no user message to regenerate" })),
        ));
    };
    let orch = Arc::clone(&state.orchestrator);
    let tid = thread_id.clone();
    tokio::spawn(async move {
        let _ = orch
            .run_turn_with_options(
                &tid,
                &last_user_text,
                ChannelKind::WebStudio,
                req.reasoning_effort,
                req.model_profile_id,
                Vec::new(),
                false,
            )
            .await;
    });
    Ok(Json(
        json!({ "status": "accepted", "thread_id": thread_id }),
    ))
}

async fn handle_list_models(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let models = state.orchestrator.router().list_profile_statuses().await;
    let templates = builtin_provider_templates();
    Ok(Json(json!({ "models": models, "templates": templates })))
}

async fn handle_upsert_model(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    Json(req): Json<UpsertModelRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let clean_id = req.id.trim().to_string();
    if clean_id.is_empty() || req.model.trim().is_empty() || req.base_url.trim().is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "id, base_url, and model are required" })),
        ));
    }
    let env_key_name = if req.api_key_env.trim().is_empty() {
        if req.provider_preset == "ollama" {
            String::new()
        } else {
            format!(
                "NOVA_{}_API_KEY",
                clean_id
                    .to_ascii_uppercase()
                    .replace(|c: char| !c.is_ascii_alphanumeric(), "_")
            )
        }
    } else {
        req.api_key_env.trim().to_string()
    };

    if let Some(raw_key) = &req.api_key {
        let trimmed_key = raw_key.trim();
        if !trimmed_key.is_empty() && !env_key_name.is_empty() {
            upsert_env_vars(&state.home.env_path(), &[(&env_key_name, trimmed_key)])
                .map_err(internal_err)?;
        }
    }

    let profile = ModelProfile {
        id: clean_id.clone(),
        label: if req.label.trim().is_empty() {
            req.model.trim().to_string()
        } else {
            req.label.trim().to_string()
        },
        provider_preset: if req.provider_preset.trim().is_empty() {
            "custom".to_string()
        } else {
            req.provider_preset.trim().to_string()
        },
        kind: req.kind,
        base_url: req.base_url.trim().trim_end_matches('/').to_string(),
        api_key_env: env_key_name,
        model: req.model.trim().to_string(),
        context_length: req.context_length.unwrap_or(128_000),
        reasoning_effort: req.reasoning_effort,
        preserve_reasoning_content: req.preserve_reasoning_content,
        allow_disable_thinking: req.allow_disable_thinking,
        disable_thinking: req.disable_thinking,
        supports_vision: req.supports_vision,
        timeout_secs: 180,
        max_tokens: 4096,
    };

    let mut next_cfg = state.orchestrator.config_snapshot().await;
    match clean_id.as_str() {
        "primary" => next_cfg.providers.primary = profile.to_provider_config(),
        "worker" => next_cfg.providers.worker = profile.to_provider_config(),
        "fast" => next_cfg.providers.fast = profile.to_provider_config(),
        _ => {}
    }
    if let Some(existing) = next_cfg
        .providers
        .models
        .iter_mut()
        .find(|m| m.id == clean_id)
    {
        *existing = profile;
    } else {
        next_cfg.providers.models.push(profile);
    }

    state
        .orchestrator
        .update_config_and_reload(next_cfg, &state.home)
        .await
        .map_err(internal_err)?;

    let models = state.orchestrator.router().list_profile_statuses().await;
    Ok(Json(json!({ "ok": true, "models": models })))
}

async fn handle_delete_model(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    if matches!(id.as_str(), "primary" | "worker" | "fast") {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(
                json!({ "error": "built-in tiers (primary/worker/fast) cannot be deleted; edit them instead" }),
            ),
        ));
    }
    let mut next_cfg = state.orchestrator.config_snapshot().await;
    next_cfg.providers.models.retain(|m| m.id != id);
    state
        .orchestrator
        .update_config_and_reload(next_cfg, &state.home)
        .await
        .map_err(internal_err)?;
    let models = state.orchestrator.router().list_profile_statuses().await;
    Ok(Json(json!({ "ok": true, "models": models })))
}

async fn handle_test_model(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    Json(req): Json<TestModelRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let (_, env_map) = NovaConfig::load_from_home(&state.home).map_err(internal_err)?;
    let cfg_snap = state.orchestrator.config_snapshot().await;

    let (p_cfg, key_secret) = if let Some(pid) = req.profile_id.as_deref()
        && req.base_url.is_none()
    {
        let prof = cfg_snap
            .providers
            .effective_models()
            .into_iter()
            .find(|m| m.id == pid)
            .ok_or_else(|| {
                (
                    StatusCode::NOT_FOUND,
                    Json(json!({ "error": format!("model profile '{pid}' not found") })),
                )
            })?;
        let key = req
            .api_key
            .filter(|s| !s.trim().is_empty())
            .map(SecretString::new)
            .or_else(|| NovaConfig::resolve_secret(&prof.api_key_env, &env_map))
            .unwrap_or_default();
        (prof.to_provider_config(), key)
    } else {
        let base_url = req.base_url.unwrap_or_default();
        let model = req.model.unwrap_or_default();
        if base_url.trim().is_empty() || model.trim().is_empty() {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "base_url and model are required for connection test" })),
            ));
        }
        let env_name = req.api_key_env.unwrap_or_default();
        let key = req
            .api_key
            .filter(|s| !s.trim().is_empty())
            .map(SecretString::new)
            .or_else(|| NovaConfig::resolve_secret(&env_name, &env_map))
            .unwrap_or_default();
        let p_cfg = nova_core::ProviderConfig {
            kind: req.kind.unwrap_or(ProviderKind::OpenaiChat),
            base_url: base_url.trim().trim_end_matches('/').to_string(),
            api_key_env: env_name,
            model: model.trim().to_string(),
            context_length: 128_000,
            reasoning_effort: Some("low".to_string()),
            preserve_reasoning_content: false,
            allow_disable_thinking: true,
            disable_thinking: false,
            timeout_secs: 20,
            max_tokens: 16,
        };
        (p_cfg, key)
    };

    let probe_client = HttpLlmProvider::new("probe", p_cfg, key_secret).map_err(internal_err)?;
    let res = probe_client.probe_connection().await;
    Ok(Json(serde_json::to_value(res).unwrap_or(Value::Null)))
}

async fn handle_list_atoms(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let atoms = state
        .store
        .list_active_atoms(None, 200)
        .map_err(internal_err)?;
    Ok(Json(json!({ "atoms": atoms })))
}

async fn handle_create_atom(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    Json(req): Json<CreateAtomRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let parsed_kind = AtomKind::parse(&req.kind).map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": e.to_string() })),
        )
    })?;
    let vis = req
        .visibility
        .as_deref()
        .map(Visibility::parse)
        .unwrap_or(Visibility::Private);
    let out = state
        .store
        .retain_atom(NewAtomInput {
            id: None,
            kind: parsed_kind,
            subject: req.subject,
            content: req.content,
            tags: req.tags,
            confidence: 1.0,
            decay_exempt: req.decay_exempt || parsed_kind == AtomKind::Constraint,
            visibility: vis,
            valid_from: None,
            valid_to: None,
            supersedes_id: None,
            supersede_reason: None,
            provenance: json!({ "source": "web_studio" }),
        })
        .map_err(internal_err)?;
    Ok(Json(serde_json::to_value(out).unwrap_or(Value::Null)))
}

async fn handle_update_atom(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<UpdateAtomRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let vis = req.visibility.as_deref().map(Visibility::parse);
    let ok = state
        .store
        .update_atom(
            &id,
            &req.subject,
            &req.content,
            &req.tags,
            req.decay_exempt,
            vis,
        )
        .map_err(internal_err)?;
    Ok(Json(json!({ "ok": ok, "id": id })))
}

async fn handle_delete_atom(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let ok = state.store.delete_atom(&id).map_err(internal_err)?;
    Ok(Json(json!({ "ok": ok, "id": id })))
}

async fn handle_memory_import_estimate(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    Json(req): Json<ImportRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let est = tokio::task::spawn_blocking(move || estimate_import(&req))
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": format!("estimate task failed: {e}") })),
            )
        })?
        .map_err(|e| {
            (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": e.to_string() })),
            )
        })?;
    Ok(Json(serde_json::to_value(est).unwrap_or(Value::Null)))
}

async fn handle_purge_demo(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let store = state.store.clone();
    let rep = tokio::task::spawn_blocking(move || store.purge_demo_data())
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": format!("purge task failed: {e}") })),
            )
        })?
        .map_err(internal_err)?;
    Ok(Json(serde_json::to_value(rep).unwrap_or(Value::Null)))
}

async fn handle_memory_import(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    Json(req): Json<ImportRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let use_llm = req.use_llm;
    let store_bg = state.store.clone();
    let req_stage1 = req.clone();
    let mut report = tokio::task::spawn_blocking(move || import_history(&store_bg, &req_stage1))
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": format!("import task failed: {e}") })),
            )
        })?
        .map_err(|e| {
            (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": e.to_string() })),
            )
        })?;

    // Stage 2 opt-in: structured LLM / local Ollama extraction over recent user turns
    if use_llm {
        let router = state.orchestrator.router();
        if !router.has_key_for_profile(None).await {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "error": "Stage 2 LLM extraction requires a configured API key or local Ollama model in Settings -> Models (Stage 1 L0 archive already succeeded when use_llm=false)."
                })),
            ));
        }
        let req_turns = req.clone();
        let (fmt, recent_turns) =
            tokio::task::spawn_blocking(move || extract_turns_for_llm(&req_turns))
                .await
                .map_err(|e| {
                    (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(json!({ "error": format!("turn parse failed: {e}") })),
                    )
                })?
                .map_err(|e| {
                    (
                        StatusCode::BAD_REQUEST,
                        Json(json!({ "error": e.to_string() })),
                    )
                })?;

        let mut all_extracted = Vec::new();
        for chunk in recent_turns.chunks(20).take(8) {
            let mut transcript = String::new();
            for (idx, t) in chunk.iter().enumerate() {
                let date = t
                    .timestamp
                    .map(|dt| dt.format("%Y-%m-%d").to_string())
                    .unwrap_or_else(|| "unknown".to_string());
                let clipped: String = t.text.chars().take(600).collect();
                transcript.push_str(&format!(
                    "[{idx}] ({date}) {}: {clipped}\n",
                    t.conversation_title
                ));
            }
            let sys = ChatMessage {
                id: "imp-sys".to_string(),
                thread_id: "import".to_string(),
                role: Role::System,
                content: "Extract durable personal facts, preferences, constraints, or revisions from the user turns below. Return ONLY a JSON array of objects: [{\"kind\":\"fact|constraint|preference|experience|foresight\",\"subject\":\"short specific title\",\"content\":\"clear statement\",\"tags\":[\"tag1\"],\"decay_exempt\":false,\"supersedes_subject\":null,\"valid_from\":\"YYYY-MM-DDT00:00:00Z\"}]. Skip transient coding questions and small talk. Never merge unrelated allergies or constraints under one subject.".to_string(),
                reasoning_content: None,
                tool_calls: Vec::new(),
                tool_call_id: None,
                channel: None,
                attachments: Vec::new(),
                model: None,
                created_at: chrono::Utc::now(),
            };
            let user_m = ChatMessage::user("import", transcript, ChannelKind::WebStudio);
            let llm_req = LlmRequest {
                messages: vec![sys, user_m],
                tools: Vec::new(),
                temperature: Some(0.1),
                max_tokens: Some(1500),
                reasoning_effort_override: None,
                json_mode: false,
            };
            if let Ok(resp) = router.complete(ModelTier::Fast, llm_req).await {
                all_extracted.extend(parse_llm_extracted_atoms(&resp.content));
            }
        }
        let store_llm = state.store.clone();
        let src_label = fmt.as_str().to_string();
        let mut rep_for_llm = report;
        report = tokio::task::spawn_blocking(move || {
            apply_llm_extracted_atoms(&store_llm, &all_extracted, &src_label, &mut rep_for_llm)?;
            Ok::<_, nova_core::NovaError>(rep_for_llm)
        })
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": format!("apply llm atoms failed: {e}") })),
            )
        })?
        .map_err(internal_err)?;
    }

    Ok(Json(serde_json::to_value(report).unwrap_or(Value::Null)))
}

async fn handle_memory_live_check(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    Json(req): Json<LiveCheckRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let msg = req.message.trim();
    if msg.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "message is required" })),
        ));
    }
    let mutation = detect_and_apply_live_mutation(&state.store, msg).map_err(internal_err)?;
    let recall = state
        .recall
        .recall(&RecallQuery::new(msg))
        .await
        .map_err(internal_err)?;
    let recalled_uris: Vec<String> = recall.hits.iter().map(|h| h.target_uri.clone()).collect();
    let pushback =
        detect_pushback_conflict(&state.store, msg, &recalled_uris).map_err(internal_err)?;
    Ok(Json(json!({
        "mutation": mutation,
        "recall": recall,
        "pushback": pushback,
    })))
}

async fn handle_get_hot_files(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let cfg = state.orchestrator.config_snapshot().await;
    let soul = std::fs::read_to_string(state.home.soul_path()).unwrap_or_default();
    let user = std::fs::read_to_string(state.home.user_path()).unwrap_or_default();
    let memory = std::fs::read_to_string(state.home.memory_md_path()).unwrap_or_default();
    Ok(Json(json!({
        "files": [
            { "name": "SOUL.md", "content": soul, "max_chars": cfg.memory.hot_soul_max_chars },
            { "name": "USER.md", "content": user, "max_chars": cfg.memory.hot_user_max_chars },
            { "name": "MEMORY.md", "content": memory, "max_chars": cfg.memory.hot_memory_max_chars }
        ]
    })))
}

async fn handle_save_hot_file(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(file): AxumPath<String>,
    Json(req): Json<SaveHotFileRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let target = match file.as_str() {
        "SOUL.md" => state.home.soul_path(),
        "USER.md" => state.home.user_path(),
        "MEMORY.md" => state.home.memory_md_path(),
        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "only SOUL.md, USER.md, and MEMORY.md are editable" })),
            ));
        }
    };
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(internal_err)?;
    }
    std::fs::write(&target, &req.content).map_err(internal_err)?;
    state
        .orchestrator
        .reload_hot_context(&state.home)
        .await
        .map_err(internal_err)?;
    Ok(Json(json!({
        "ok": true,
        "file": file,
        "chars": req.content.chars().count()
    })))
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

async fn handle_toggle_job(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<ToggleJobRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let ok = state
        .scheduler
        .set_job_enabled(&id, req.enabled)
        .map_err(internal_err)?;
    Ok(Json(json!({ "ok": ok, "id": id, "enabled": req.enabled })))
}

async fn handle_run_job_now(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let cfg = state.orchestrator.config_snapshot().await;
    let res = state
        .scheduler
        .trigger_job_now(&id, cfg.memory.decay_half_life_days)
        .map_err(internal_err)?;
    Ok(Json(res))
}

async fn handle_list_skills(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let skills: Vec<Value> = state
        .orchestrator
        .tools()
        .skill_loader()
        .list()
        .iter()
        .map(|s| {
            json!({
                "name": s.name,
                "description": s.description,
                "path": s.path.display().to_string(),
            })
        })
        .collect();
    Ok(Json(json!({ "skills": skills })))
}

async fn handle_list_mcp(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let status = state.mcp_pool.status().await;
    let configs = state.mcp_pool.list_configs();
    Ok(Json(json!({ "status": status, "configs": configs })))
}

async fn handle_upsert_mcp(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    Json(req): Json<UpsertMcpRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let clean_name = req.name.trim().to_string();
    if clean_name.is_empty()
        || !clean_name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "invalid MCP server name (use letters, digits, _ or -)" })),
        ));
    }
    if req.transport == "stdio" && req.command.trim().is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "stdio MCP server requires a command" })),
        ));
    }
    let mut next_cfg = state.orchestrator.config_snapshot().await;
    next_cfg.mcp_servers.insert(
        clean_name.clone(),
        McpServerConfig {
            transport: req.transport,
            command: req.command.trim().to_string(),
            args: req.args,
            url: req.url.trim().to_string(),
            env: std::collections::HashMap::new(),
            idle_ttl_secs: req.idle_ttl_secs.unwrap_or(900),
            timeout_secs: 60,
            tier: req.tier.unwrap_or_else(|| "local_write".to_string()),
            description: req.description.trim().to_string(),
        },
    );
    state
        .orchestrator
        .update_config_and_reload(next_cfg, &state.home)
        .await
        .map_err(internal_err)?;
    let status = state.mcp_pool.status().await;
    Ok(Json(
        json!({ "ok": true, "name": clean_name, "status": status }),
    ))
}

async fn handle_delete_mcp(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(name): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    let mut next_cfg = state.orchestrator.config_snapshot().await;
    next_cfg.mcp_servers.remove(&name);
    state
        .orchestrator
        .update_config_and_reload(next_cfg, &state.home)
        .await
        .map_err(internal_err)?;
    let status = state.mcp_pool.status().await;
    Ok(Json(json!({ "ok": true, "status": status })))
}

async fn handle_inspect_mcp(
    State(state): State<WebStudioState>,
    headers: HeaderMap,
    AxumPath(name): AxumPath<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    require_auth(&state, &headers)?;
    match state.mcp_pool.inspect_namespace(&name).await {
        Ok(v) => Ok(Json(v)),
        Err(e) => Ok(Json(json!({
            "namespace": name,
            "ok": false,
            "error": e.to_string(),
            "tools": []
        }))),
    }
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
                subject: "Dietary Allergy Safeguard".to_string(),
                content: "Severe peanut and tree-nut allergy: avoid peanut oil, satay sauce, and crushed nut toppings; ask kitchen about cross-contamination."
                    .to_string(),
                tags: vec!["allergy".into(), "dining".into()],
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
                "nova://scenes/dining_safety",
                "Dining & Allergy Safeguard",
                "Restaurant and Thai dinner queries enforce severe peanut and tree-nut allergy constraints.",
                "Never recommend dishes using peanut oil or satay peanut sauce.",
                std::slice::from_ref(&atom_id),
                &["泰餐".into(), "Thai".into(), "dinner".into()],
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
            store: store.clone(),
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

        // Authenticated recall hits L1+L2 allergy constraint for Thai dinner
        let recall_resp = client
            .post(format!("{base}/hub/api/memory/recall"))
            .header(header::COOKIE, &cookie_hdr)
            .json(&json!({ "query": "今晚想约朋友吃顿泰餐，有什么推荐吗？" }))
            .send()
            .await
            .unwrap();
        assert_eq!(recall_resp.status(), StatusCode::OK);
        let recall_json: Value = recall_resp.json().await.unwrap();
        assert!(!recall_json["skipped"].as_bool().unwrap());
        let body_str = recall_json.to_string();
        assert!(body_str.contains("peanut"));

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

        // v0.2.0 Models hot-reload & provider templates API
        let models_resp = client
            .get(format!("{base}/hub/api/models"))
            .header(header::COOKIE, &cookie_hdr)
            .send()
            .await
            .unwrap();
        assert_eq!(models_resp.status(), StatusCode::OK);
        let models_json: Value = models_resp.json().await.unwrap();
        assert!(models_json["templates"].as_array().unwrap().len() >= 7);

        let upsert_model = client
            .post(format!("{base}/hub/api/models"))
            .header(header::COOKIE, &cookie_hdr)
            .json(&json!({
                "id": "local_ollama",
                "label": "Ollama Qwen3.8",
                "provider_preset": "ollama",
                "kind": "openai_chat",
                "base_url": "http://127.0.0.1:11434/v1",
                "model": "qwen3.8:27b",
                "allow_disable_thinking": true,
                "supports_vision": true
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(upsert_model.status(), StatusCode::OK);
        let upserted: Value = upsert_model.json().await.unwrap();
        assert!(upserted.to_string().contains("local_ollama"));

        // v0.2.0 Memory Atom CRUD + Hot file allowlist security guard
        let created_atom = client
            .post(format!("{base}/hub/api/memory/atoms"))
            .header(header::COOKIE, &cookie_hdr)
            .json(&json!({
                "kind": "constraint",
                "subject": "Peanut allergy",
                "content": "Strictly avoid peanut sauce",
                "tags": ["allergy", "peanut"],
                "decay_exempt": true
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(created_atom.status(), StatusCode::OK);
        let created_json: Value = created_atom.json().await.unwrap();
        let new_id = created_json["id"].as_str().unwrap().to_string();

        let patched = client
            .patch(format!("{base}/hub/api/memory/atoms/{new_id}"))
            .header(header::COOKIE, &cookie_hdr)
            .json(&json!({
                "subject": "Peanut & tree-nut allergy",
                "content": "Avoid peanut and satay sauce",
                "tags": ["allergy", "peanut", "satay"],
                "decay_exempt": true,
                "visibility": "shared"
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(patched.status(), StatusCode::OK);
        let updated_atom = store.get_atom(&new_id).unwrap().unwrap();
        assert_eq!(updated_atom.visibility, Visibility::Shared);

        let bad_hot = client
            .put(format!("{base}/hub/api/memory/hot/.env"))
            .header(header::COOKIE, &cookie_hdr)
            .json(&json!({ "content": "hacked" }))
            .send()
            .await
            .unwrap();
        assert_eq!(bad_hot.status(), StatusCode::BAD_REQUEST);

        let good_hot = client
            .put(format!("{base}/hub/api/memory/hot/SOUL.md"))
            .header(header::COOKIE, &cookie_hdr)
            .json(&json!({ "content": "# Nova\nDirect and thoughtful." }))
            .send()
            .await
            .unwrap();
        assert_eq!(good_hot.status(), StatusCode::OK);

        // v0.4.0 ChatGPT sample import + live self-correction + candid pushback endpoint check
        let imported = client
            .post(format!("{base}/hub/api/memory/import"))
            .header(header::COOKIE, &cookie_hdr)
            .json(&json!({ "use_sample": true, "locale": "en" }))
            .send()
            .await
            .unwrap();
        assert_eq!(imported.status(), StatusCode::OK);
        let imp_json: Value = imported.json().await.unwrap();
        assert_eq!(imp_json["detected_format"], "chatgpt_json");
        assert!(imp_json["supersessions_applied"].as_u64().unwrap() >= 2);

        let live_pb = client
            .post(format!("{base}/hub/api/memory/live-check"))
            .header(header::COOKIE, &cookie_hdr)
            .json(&json!({ "message": "I am thinking of pulling an all-nighter to rewrite the backend before launch." }))
            .send()
            .await
            .unwrap();
        assert_eq!(live_pb.status(), StatusCode::OK);
        let pb_json: Value = live_pb.json().await.unwrap();
        assert!(pb_json["pushback"].is_object());

        let live_mut = client
            .post(format!("{base}/hub/api/memory/live-check"))
            .header(header::COOKIE, &cookie_hdr)
            .json(&json!({ "message": "Actually scratch the afternoon decaf — I switched strictly to green tea after 1 PM." }))
            .send()
            .await
            .unwrap();
        assert_eq!(live_mut.status(), StatusCode::OK);
        let mut_json: Value = live_mut.json().await.unwrap();
        assert_eq!(mut_json["mutation"]["action"], "superseded");

        // Purge demo sample data cleanly via API while leaving user-created atoms intact
        let purged = client
            .post(format!("{base}/hub/api/memory/purge-demo"))
            .header(header::COOKIE, &cookie_hdr)
            .send()
            .await
            .unwrap();
        assert_eq!(purged.status(), StatusCode::OK);
        let purge_json: Value = purged.json().await.unwrap();
        assert!(purge_json["atoms_removed"].as_u64().unwrap() >= 1);
        assert!(store.get_atom(&new_id).unwrap().is_some());

        // DNS rebinding defense: forged Host header must be rejected with 403 Forbidden
        let rebind = client
            .get(format!("{base}/health"))
            .header(header::HOST, "evil.rebind.example:18780")
            .send()
            .await
            .unwrap();
        assert_eq!(rebind.status(), StatusCode::FORBIDDEN);
    }
}
