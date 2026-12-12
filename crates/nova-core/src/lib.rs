pub mod compaction;
pub mod config;
pub mod error;
pub mod llm;
pub mod prompt;
pub mod telemetry;
pub mod types;

pub use config::{NovaConfig, NovaHome, ProviderConfig, ProviderKind, SecretString};
pub use error::{NovaError, Result};
pub use llm::{LlmProvider, LlmRequest, LlmResponse, ModelTier, StreamChunk, TieredModelRouter};
pub use prompt::{HotContext, assemble_turn_messages, build_static_system_prompt};
pub use telemetry::{SpanRecord, TokenAuditRecord, TraceRecorder, TraceSummary, TurnXRay};
pub use types::{
    ActionTier, AgUiEvent, Artifact, ArtifactKind, ChannelKind, ChatMessage, RecallSignalBreakdown,
    Role, TokenUsage, ToolCall, ToolDefinition,
};
