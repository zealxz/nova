use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelKind {
    WeChat,
    Telegram,
    WebStudio,
    Cli,
    Scheduler,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attachment {
    pub name: String,
    pub mime_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_content: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub thread_id: String,
    pub role: Role,
    pub content: String,
    /// Preserved verbatim across turns for mandatory thinking models (e.g. GLM-5.4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_content: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolCall>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<ChannelKind>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<Attachment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl ChatMessage {
    pub fn system(thread_id: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            thread_id: thread_id.into(),
            role: Role::System,
            content: content.into(),
            reasoning_content: None,
            tool_calls: Vec::new(),
            tool_call_id: None,
            channel: None,
            attachments: Vec::new(),
            model: None,
            created_at: Utc::now(),
        }
    }

    pub fn user(
        thread_id: impl Into<String>,
        content: impl Into<String>,
        channel: ChannelKind,
    ) -> Self {
        Self::user_with_attachments(thread_id, content, channel, Vec::new())
    }

    pub fn user_with_attachments(
        thread_id: impl Into<String>,
        content: impl Into<String>,
        channel: ChannelKind,
        attachments: Vec<Attachment>,
    ) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            thread_id: thread_id.into(),
            role: Role::User,
            content: content.into(),
            reasoning_content: None,
            tool_calls: Vec::new(),
            tool_call_id: None,
            channel: Some(channel),
            attachments,
            model: None,
            created_at: Utc::now(),
        }
    }

    pub fn assistant(
        thread_id: impl Into<String>,
        content: impl Into<String>,
        reasoning_content: Option<String>,
    ) -> Self {
        Self::assistant_with_model(thread_id, content, reasoning_content, None)
    }

    pub fn assistant_with_model(
        thread_id: impl Into<String>,
        content: impl Into<String>,
        reasoning_content: Option<String>,
        model: Option<String>,
    ) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            thread_id: thread_id.into(),
            role: Role::Assistant,
            content: content.into(),
            reasoning_content,
            tool_calls: Vec::new(),
            tool_call_id: None,
            channel: None,
            attachments: Vec::new(),
            model,
            created_at: Utc::now(),
        }
    }

    pub fn tool_result(
        thread_id: impl Into<String>,
        tool_call_id: impl Into<String>,
        content: impl Into<String>,
    ) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            thread_id: thread_id.into(),
            role: Role::Tool,
            content: content.into(),
            reasoning_content: None,
            tool_calls: Vec::new(),
            tool_call_id: Some(tool_call_id.into()),
            channel: None,
            attachments: Vec::new(),
            model: None,
            created_at: Utc::now(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionTier {
    /// Read-only memory/file/search operations.
    ReadOnly,
    /// Mutations inside allowed non-readonly paths.
    LocalWrite,
    /// External side effects (sending email, git push, public publish, critical service restart).
    ExternalSideEffect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub name: String,
    pub namespace: String,
    pub description: String,
    pub parameters: Value,
    pub tier: ActionTier,
    /// Marks whether output from this tool originates from an untrusted external boundary.
    #[serde(default)]
    pub untrusted_output: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TokenUsage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_creation_tokens: u64,
    pub estimated_cost_usd: f64,
}

impl TokenUsage {
    pub fn cache_hit_ratio(&self) -> f64 {
        if self.prompt_tokens == 0 {
            0.0
        } else {
            (self.cache_read_tokens as f64 / self.prompt_tokens as f64).clamp(0.0, 1.0)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecallSignalBreakdown {
    pub target_uri: String,
    pub title: String,
    pub layer: String,
    pub fts_score: f64,
    pub vec_score: f64,
    pub graph_score: f64,
    pub temporal_score: f64,
    pub salience: f64,
    pub final_score: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactKind {
    Markdown,
    Mermaid,
    DrawioXml,
    Html,
    Code,
    Diff,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Artifact {
    pub id: String,
    pub kind: ArtifactKind,
    pub title: String,
    pub content: String,
    pub source_thread_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// AG-UI inspired typed event stream for Nova Studio Resumable SSE (`Last-Event-ID`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AgUiEvent {
    RunStarted {
        run_id: String,
        thread_id: String,
        model: String,
    },
    RecallCompleted {
        run_id: String,
        skipped: bool,
        reason: String,
        latency_ms: u64,
        token_budget_used: usize,
        hits: Vec<RecallSignalBreakdown>,
    },
    MemoryMutated {
        run_id: String,
        action: String,
        kind: String,
        new_id: String,
        new_subject: String,
        new_content: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        old_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        old_subject: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        old_content: Option<String>,
    },
    PushbackDetected {
        run_id: String,
        atom_id: String,
        subject: String,
        content: String,
        recorded_date: String,
        trigger_summary: String,
    },
    ReasoningDelta {
        run_id: String,
        delta: String,
    },
    ToolCallStart {
        run_id: String,
        tool_call_id: String,
        tool_name: String,
        tier: ActionTier,
        tainted: bool,
    },
    ToolCallEnd {
        run_id: String,
        tool_call_id: String,
        tool_name: String,
        ok: bool,
        preview: String,
        duration_ms: u64,
    },
    ApprovalRequired {
        run_id: String,
        approval_id: String,
        tool_name: String,
        reason: String,
        tainted: bool,
        arguments_preview: String,
    },
    TextDelta {
        run_id: String,
        delta: String,
    },
    ArtifactCreated {
        run_id: String,
        artifact: Artifact,
    },
    RunFinished {
        run_id: String,
        thread_id: String,
        usage: TokenUsage,
        elapsed_ms: u64,
    },
    RunCancelled {
        run_id: String,
        thread_id: String,
    },
    RunError {
        run_id: String,
        message: String,
    },
}
