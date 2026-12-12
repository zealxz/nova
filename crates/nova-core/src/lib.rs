pub mod compaction;
pub mod config;
pub mod error;
pub mod llm;
pub mod prompt;
pub mod telemetry;
pub mod types;

pub use config::{
    ModelProfile, NovaConfig, NovaHome, ProviderConfig, ProviderKind, ProviderTemplate,
    SecretString, builtin_provider_templates, upsert_env_vars,
};
pub use error::{NovaError, Result};
pub use llm::{
    HttpLlmProvider, LlmProvider, LlmRequest, LlmResponse, ModelProfileStatus, ModelTier,
    ProviderTestResult, StreamChunk, TieredModelRouter,
};
pub use prompt::{HotContext, assemble_turn_messages, build_static_system_prompt};
pub use telemetry::{SpanRecord, TokenAuditRecord, TraceRecorder, TraceSummary, TurnXRay};
pub use types::{
    ActionTier, AgUiEvent, Artifact, ArtifactKind, Attachment, ChannelKind, ChatMessage,
    RecallSignalBreakdown, Role, TokenUsage, ToolCall, ToolDefinition,
};
