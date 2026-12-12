use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{NovaError, Result};

/// Wrapper around sensitive credential values whose Debug/Display output is always redacted.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct SecretString(String);

impl SecretString {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.trim().is_empty()
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<REDACTED>")
    }
}

impl fmt::Display for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<REDACTED>")
    }
}

/// Manages the air-gapped `NOVA_HOME` directory (default `~/.nova`) holding all private state.
#[derive(Debug, Clone)]
pub struct NovaHome {
    root: PathBuf,
}

impl NovaHome {
    pub fn resolve(override_path: Option<PathBuf>) -> Result<Self> {
        let root = if let Some(path) = override_path {
            path
        } else if let Ok(env_path) = std::env::var("NOVA_HOME") {
            let trimmed = env_path.trim();
            if trimmed.is_empty() {
                default_nova_home()?
            } else {
                PathBuf::from(trimmed)
            }
        } else {
            default_nova_home()?
        };
        Ok(Self { root })
    }

    pub fn from_path(path: impl Into<PathBuf>) -> Self {
        Self { root: path.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn config_path(&self) -> PathBuf {
        self.root.join("config.toml")
    }

    pub fn env_path(&self) -> PathBuf {
        self.root.join(".env")
    }

    pub fn soul_path(&self) -> PathBuf {
        self.root.join("SOUL.md")
    }

    pub fn user_path(&self) -> PathBuf {
        self.root.join("USER.md")
    }

    pub fn memory_md_path(&self) -> PathBuf {
        self.root.join("MEMORY.md")
    }

    pub fn db_path(&self, filename: &str) -> PathBuf {
        self.root.join(filename)
    }

    pub fn skills_dir(&self) -> PathBuf {
        self.root.join("skills")
    }

    pub fn artifacts_dir(&self) -> PathBuf {
        self.root.join("artifacts")
    }

    pub fn ensure_layout(&self) -> Result<()> {
        std::fs::create_dir_all(&self.root)?;
        std::fs::create_dir_all(self.skills_dir())?;
        std::fs::create_dir_all(self.artifacts_dir())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&self.root, std::fs::Permissions::from_mode(0o700));
        }
        Ok(())
    }
}

fn default_nova_home() -> Result<PathBuf> {
    let home = dirs::home_dir()
        .ok_or_else(|| NovaError::Config("unable to resolve home directory".to_string()))?;
    Ok(home.join(".nova"))
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    #[default]
    OpenaiChat,
    OpenaiResponses,
    AnthropicMessages,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    #[serde(default)]
    pub kind: ProviderKind,
    pub base_url: String,
    #[serde(default)]
    pub api_key_env: String,
    pub model: String,
    #[serde(default = "default_context_length")]
    pub context_length: usize,
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    #[serde(default)]
    pub preserve_reasoning_content: bool,
    #[serde(default)]
    pub allow_disable_thinking: bool,
    #[serde(default)]
    pub disable_thinking: bool,
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
}

fn default_context_length() -> usize {
    128_000
}

fn default_timeout_secs() -> u64 {
    180
}

fn default_max_tokens() -> u32 {
    4096
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddingConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_embedding_base_url")]
    pub base_url: String,
    #[serde(default)]
    pub api_key_env: String,
    #[serde(default = "default_embedding_model")]
    pub model: String,
    #[serde(default = "default_embedding_dims")]
    pub dimensions: usize,
    #[serde(default = "default_embed_timeout_secs")]
    pub timeout_secs: u64,
}

fn default_embedding_base_url() -> String {
    "https://open.bigmodel.cn/api/paas/v4".to_string()
}

fn default_embedding_model() -> String {
    "embedding-3".to_string()
}

fn default_embedding_dims() -> usize {
    1024
}

fn default_embed_timeout_secs() -> u64 {
    15
}

impl Default for EmbeddingConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: default_embedding_base_url(),
            api_key_env: "NOVA_EMBEDDING_API_KEY".to_string(),
            model: default_embedding_model(),
            dimensions: default_embedding_dims(),
            timeout_secs: default_embed_timeout_secs(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProvidersSection {
    pub primary: ProviderConfig,
    pub worker: ProviderConfig,
    pub fast: ProviderConfig,
    #[serde(default)]
    pub fallbacks: Vec<ProviderConfig>,
    #[serde(default)]
    pub embedding: EmbeddingConfig,
}

impl Default for ProvidersSection {
    fn default() -> Self {
        Self {
            primary: ProviderConfig {
                kind: ProviderKind::OpenaiChat,
                base_url: "https://open.bigmodel.cn/api/coding/paas/v4".to_string(),
                api_key_env: "NOVA_PRIMARY_API_KEY".to_string(),
                model: "glm-5.4".to_string(),
                context_length: 1_048_576,
                reasoning_effort: Some("high".to_string()),
                preserve_reasoning_content: true,
                allow_disable_thinking: false,
                disable_thinking: false,
                timeout_secs: 180,
                max_tokens: 8192,
            },
            worker: ProviderConfig {
                kind: ProviderKind::OpenaiChat,
                base_url: "https://open.bigmodel.cn/api/coding/paas/v4".to_string(),
                api_key_env: "NOVA_PRIMARY_API_KEY".to_string(),
                model: "glm-5.3".to_string(),
                context_length: 200_000,
                reasoning_effort: Some("medium".to_string()),
                preserve_reasoning_content: true,
                allow_disable_thinking: false,
                disable_thinking: false,
                timeout_secs: 180,
                max_tokens: 6144,
            },
            fast: ProviderConfig {
                kind: ProviderKind::OpenaiChat,
                base_url: "https://open.bigmodel.cn/api/coding/paas/v4".to_string(),
                api_key_env: "NOVA_PRIMARY_API_KEY".to_string(),
                model: "glm-4.5-air".to_string(),
                context_length: 128_000,
                reasoning_effort: None,
                preserve_reasoning_content: false,
                allow_disable_thinking: true,
                disable_thinking: true,
                timeout_secs: 45,
                max_tokens: 1024,
            },
            fallbacks: Vec::new(),
            embedding: EmbeddingConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdentityConfig {
    #[serde(default = "default_identity_name")]
    pub name: String,
    #[serde(default = "default_timezone")]
    pub timezone: String,
    #[serde(default = "default_language")]
    pub language: String,
}

fn default_identity_name() -> String {
    "Nova".to_string()
}

fn default_timezone() -> String {
    "Asia/Shanghai".to_string()
}

fn default_language() -> String {
    "zh".to_string()
}

impl Default for IdentityConfig {
    fn default() -> Self {
        Self {
            name: default_identity_name(),
            timezone: default_timezone(),
            language: default_language(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryConfig {
    #[serde(default = "default_db_filename")]
    pub db_filename: String,
    #[serde(default = "default_recall_budget")]
    pub recall_token_budget: usize,
    #[serde(default = "default_hot_soul_max")]
    pub hot_soul_max_chars: usize,
    #[serde(default = "default_hot_user_max")]
    pub hot_user_max_chars: usize,
    #[serde(default = "default_hot_memory_max")]
    pub hot_memory_max_chars: usize,
    #[serde(default = "default_idle_consolidate_minutes")]
    pub idle_consolidate_minutes: u64,
    #[serde(default = "default_episodic_retention_days")]
    pub episodic_retention_days: u32,
    #[serde(default = "default_w_fts")]
    pub rrf_weight_fts: f64,
    #[serde(default = "default_w_vec")]
    pub rrf_weight_vec: f64,
    #[serde(default = "default_w_graph")]
    pub rrf_weight_graph: f64,
    #[serde(default = "default_w_temp")]
    pub rrf_weight_temporal: f64,
    #[serde(default = "default_decay_half_life")]
    pub decay_half_life_days: f64,
    #[serde(default)]
    pub local_mcp_enabled: bool,
    #[serde(default = "default_local_mcp_bind")]
    pub local_mcp_bind: String,
}

fn default_db_filename() -> String {
    "nova_memory.sqlite".to_string()
}
fn default_recall_budget() -> usize {
    1200
}
fn default_hot_soul_max() -> usize {
    1500
}
fn default_hot_user_max() -> usize {
    2600
}
fn default_hot_memory_max() -> usize {
    4000
}
fn default_idle_consolidate_minutes() -> u64 {
    20
}
fn default_episodic_retention_days() -> u32 {
    45
}
fn default_w_fts() -> f64 {
    1.0
}
fn default_w_vec() -> f64 {
    1.2
}
fn default_w_graph() -> f64 {
    1.3
}
fn default_w_temp() -> f64 {
    0.9
}
fn default_decay_half_life() -> f64 {
    45.0
}
fn default_local_mcp_bind() -> String {
    "127.0.0.1:18785".to_string()
}

impl Default for MemoryConfig {
    fn default() -> Self {
        Self {
            db_filename: default_db_filename(),
            recall_token_budget: default_recall_budget(),
            hot_soul_max_chars: default_hot_soul_max(),
            hot_user_max_chars: default_hot_user_max(),
            hot_memory_max_chars: default_hot_memory_max(),
            idle_consolidate_minutes: default_idle_consolidate_minutes(),
            episodic_retention_days: default_episodic_retention_days(),
            rrf_weight_fts: default_w_fts(),
            rrf_weight_vec: default_w_vec(),
            rrf_weight_graph: default_w_graph(),
            rrf_weight_temporal: default_w_temp(),
            decay_half_life_days: default_decay_half_life(),
            local_mcp_enabled: false,
            local_mcp_bind: default_local_mcp_bind(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactionConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_high_water")]
    pub high_water_ratio: f64,
    #[serde(default = "default_protect_recent")]
    pub protect_recent_turns: usize,
    #[serde(default = "default_tool_inline_max")]
    pub tool_output_inline_max_chars: usize,
}

fn default_true() -> bool {
    true
}
fn default_high_water() -> f64 {
    0.65
}
fn default_protect_recent() -> usize {
    12
}
fn default_tool_inline_max() -> usize {
    4000
}

impl Default for CompactionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            high_water_ratio: default_high_water(),
            protect_recent_turns: default_protect_recent(),
            tool_output_inline_max_chars: default_tool_inline_max(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxConfig {
    #[serde(default = "default_sandbox_driver")]
    pub driver: String,
    #[serde(default)]
    pub readonly_zones: Vec<String>,
    #[serde(default = "default_denied_paths")]
    pub denied_paths: Vec<String>,
    #[serde(default = "default_true")]
    pub taint_escalation_enabled: bool,
    #[serde(default = "default_true")]
    pub require_approval_for_external: bool,
}

fn default_sandbox_driver() -> String {
    "auto".to_string()
}

fn default_denied_paths() -> Vec<String> {
    vec!["~/.ssh".to_string(), "~/.gnupg".to_string()]
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            driver: default_sandbox_driver(),
            readonly_zones: Vec::new(),
            denied_paths: default_denied_paths(),
            taint_escalation_enabled: true,
            require_approval_for_external: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebConfig {
    #[serde(default = "default_searxng_url")]
    pub searxng_url: String,
    #[serde(default)]
    pub exa_api_key_env: String,
    #[serde(default = "default_jina_prefix")]
    pub jina_reader_prefix: String,
    #[serde(default = "default_fetch_timeout")]
    pub fetch_timeout_secs: u64,
}

fn default_searxng_url() -> String {
    "http://127.0.0.1:8888".to_string()
}
fn default_jina_prefix() -> String {
    "https://r.jina.ai/".to_string()
}
fn default_fetch_timeout() -> u64 {
    25
}

impl Default for WebConfig {
    fn default() -> Self {
        Self {
            searxng_url: default_searxng_url(),
            exa_api_key_env: "NOVA_EXA_API_KEY".to_string(),
            jina_reader_prefix: default_jina_prefix(),
            fetch_timeout_secs: default_fetch_timeout(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebStudioConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_web_bind")]
    pub bind: String,
    #[serde(default = "default_base_path")]
    pub base_path: String,
    #[serde(default = "default_public_url")]
    pub public_url: String,
    #[serde(default)]
    pub password_hash_env: String,
    #[serde(default)]
    pub session_secret_env: String,
    #[serde(default = "default_sse_replay")]
    pub sse_replay_buffer_size: usize,
}

fn default_web_bind() -> String {
    "127.0.0.1:18780".to_string()
}
fn default_base_path() -> String {
    "/hub".to_string()
}
fn default_public_url() -> String {
    "http://127.0.0.1:18780/hub".to_string()
}
fn default_sse_replay() -> usize {
    512
}

impl Default for WebStudioConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            bind: default_web_bind(),
            base_path: default_base_path(),
            public_url: default_public_url(),
            password_hash_env: "NOVA_WEB_PASSWORD_HASH".to_string(),
            session_secret_env: "NOVA_WEB_SESSION_SECRET".to_string(),
            sse_replay_buffer_size: default_sse_replay(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TelegramConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub bot_token_env: String,
    #[serde(default)]
    pub allowed_chat_id_env: String,
    #[serde(default)]
    pub mini_app_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeixinConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub base_url_env: String,
    #[serde(default)]
    pub account_id_env: String,
    #[serde(default = "default_wx_chunk")]
    pub chunk_max_chars: usize,
    #[serde(default = "default_wx_long_threshold")]
    pub long_form_archive_threshold_chars: usize,
}

fn default_wx_chunk() -> usize {
    1400
}
fn default_wx_long_threshold() -> usize {
    1800
}

impl Default for WeixinConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url_env: "NOVA_WEIXIN_BASE_URL".to_string(),
            account_id_env: "NOVA_WEIXIN_ACCOUNT_ID".to_string(),
            chunk_max_chars: default_wx_chunk(),
            long_form_archive_threshold_chars: default_wx_long_threshold(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChannelsConfig {
    #[serde(default)]
    pub web_studio: WebStudioConfig,
    #[serde(default)]
    pub telegram: TelegramConfig,
    #[serde(default)]
    pub weixin: WeixinConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchedulerConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_two")]
    pub max_concurrent_cron: usize,
    #[serde(default = "default_two")]
    pub max_concurrent_subagents: usize,
    #[serde(default = "default_quiet_start")]
    pub quiet_hours_start: String,
    #[serde(default = "default_quiet_end")]
    pub quiet_hours_end: String,
    #[serde(default = "default_silent_sentinel")]
    pub silent_sentinel: String,
}

fn default_two() -> usize {
    2
}
fn default_quiet_start() -> String {
    "23:00".to_string()
}
fn default_quiet_end() -> String {
    "08:00".to_string()
}
fn default_silent_sentinel() -> String {
    "SILENT_OK".to_string()
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_concurrent_cron: 2,
            max_concurrent_subagents: 2,
            quiet_hours_start: default_quiet_start(),
            quiet_hours_end: default_quiet_end(),
            silent_sentinel: default_silent_sentinel(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObservabilityConfig {
    #[serde(default = "default_true")]
    pub sqlite_tracing_enabled: bool,
    #[serde(default = "default_trace_retention")]
    pub trace_retention_days: u32,
    #[serde(default)]
    pub otlp_endpoint: String,
}

fn default_trace_retention() -> u32 {
    30
}

impl Default for ObservabilityConfig {
    fn default() -> Self {
        Self {
            sqlite_tracing_enabled: true,
            trace_retention_days: default_trace_retention(),
            otlp_endpoint: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfig {
    #[serde(default = "default_mcp_transport")]
    pub transport: String, // "stdio" | "http"
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub env: HashMap<String, String>,
    #[serde(default = "default_mcp_idle_ttl")]
    pub idle_ttl_secs: u64,
    #[serde(default = "default_mcp_timeout")]
    pub timeout_secs: u64,
    #[serde(default = "default_mcp_tier")]
    pub tier: String,
    #[serde(default)]
    pub description: String,
}

fn default_mcp_transport() -> String {
    "stdio".to_string()
}
fn default_mcp_idle_ttl() -> u64 {
    900
}
fn default_mcp_timeout() -> u64 {
    120
}
fn default_mcp_tier() -> String {
    "local_write".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadonlyWidgetConfig {
    pub id: String,
    pub title: String,
    pub json_path: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NovaConfig {
    #[serde(default)]
    pub identity: IdentityConfig,
    #[serde(default)]
    pub providers: ProvidersSection,
    #[serde(default)]
    pub memory: MemoryConfig,
    #[serde(default)]
    pub compaction: CompactionConfig,
    #[serde(default)]
    pub sandbox: SandboxConfig,
    #[serde(default)]
    pub web: WebConfig,
    #[serde(default)]
    pub channels: ChannelsConfig,
    #[serde(default)]
    pub scheduler: SchedulerConfig,
    #[serde(default)]
    pub observability: ObservabilityConfig,
    #[serde(default)]
    pub mcp_servers: HashMap<String, McpServerConfig>,
    #[serde(default)]
    pub dashboard_widgets: Vec<ReadonlyWidgetConfig>,
}

impl NovaConfig {
    pub fn load_from_home(home: &NovaHome) -> Result<(Self, HashMap<String, SecretString>)> {
        let env_map = parse_env_file(&home.env_path())?;
        let cfg_path = home.config_path();
        let cfg = if cfg_path.exists() {
            let raw = std::fs::read_to_string(&cfg_path)?;
            toml::from_str::<NovaConfig>(&raw)?
        } else {
            NovaConfig::default()
        };
        Ok((cfg, env_map))
    }

    pub fn resolve_secret(
        env_key: &str,
        env_file_map: &HashMap<String, SecretString>,
    ) -> Option<SecretString> {
        let clean = env_key.trim();
        if clean.is_empty() {
            return None;
        }
        if let Ok(val) = std::env::var(clean)
            && !val.trim().is_empty()
        {
            return Some(SecretString::new(val));
        }
        env_file_map.get(clean).filter(|v| !v.is_empty()).cloned()
    }
}

pub fn parse_env_file(path: &Path) -> Result<HashMap<String, SecretString>> {
    let mut map = HashMap::new();
    if !path.exists() {
        return Ok(map);
    }
    let text = std::fs::read_to_string(path)?;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let mut val = v.trim();
            if val.len() >= 2
                && ((val.starts_with('"') && val.ends_with('"'))
                    || (val.starts_with('\'') && val.ends_with('\'')))
            {
                val = &val[1..val.len() - 1];
            }
            if !key.is_empty() {
                map.insert(key.to_string(), SecretString::new(val.to_string()));
            }
        }
    }
    Ok(map)
}

pub fn expand_tilde(raw: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\"))
        && let Some(home) = dirs::home_dir()
    {
        return home.join(rest);
    }
    if raw == "~"
        && let Some(home) = dirs::home_dir()
    {
        return home;
    }
    PathBuf::from(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_string_redacts_debug_and_display() {
        let s = SecretString::new("sk-super-secret-value");
        assert_eq!(format!("{s:?}"), "<REDACTED>");
        assert_eq!(format!("{s}"), "<REDACTED>");
        assert_eq!(s.expose(), "sk-super-secret-value");
    }

    #[test]
    fn parse_env_handles_quotes_and_comments() {
        let dir = tempfile::tempdir().unwrap();
        let env_path = dir.path().join(".env");
        std::fs::write(
            &env_path,
            "# comment\nNOVA_PRIMARY_API_KEY=\"abc123\"\nEMPTY=\nSINGLE='xyz'\n",
        )
        .unwrap();
        let parsed = parse_env_file(&env_path).unwrap();
        assert_eq!(parsed["NOVA_PRIMARY_API_KEY"].expose(), "abc123");
        assert_eq!(parsed["SINGLE"].expose(), "xyz");
        assert!(parsed["EMPTY"].is_empty());
    }
}
