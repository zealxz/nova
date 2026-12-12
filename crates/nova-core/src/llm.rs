use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::{Mutex, RwLock, mpsc};

use crate::config::{ModelProfile, ProviderConfig, ProviderKind, ProvidersSection, SecretString};
use crate::error::{NovaError, Result};
use crate::types::{Attachment, ChatMessage, Role, TokenUsage, ToolCall, ToolDefinition};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelTier {
    Primary,
    Worker,
    Fast,
}

#[derive(Debug, Clone)]
pub struct LlmRequest {
    pub messages: Vec<ChatMessage>,
    pub tools: Vec<ToolDefinition>,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
    pub reasoning_effort_override: Option<String>,
    pub json_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmResponse {
    pub model: String,
    pub content: String,
    pub reasoning_content: Option<String>,
    pub tool_calls: Vec<ToolCall>,
    pub usage: TokenUsage,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Clone)]
pub enum StreamChunk {
    ReasoningDelta(String),
    TextDelta(String),
}

#[async_trait]
pub trait LlmProvider: Send + Sync {
    fn model_name(&self) -> &str;
    fn provider_label(&self) -> &str;
    async fn complete(&self, req: LlmRequest) -> Result<LlmResponse>;
    async fn stream(&self, req: LlmRequest, tx: mpsc::Sender<StreamChunk>) -> Result<LlmResponse>;
}

/// Unified HTTP LLM client normalizing OpenAI Chat Completions (including Z.AI GLM-5.4 reasoning),
/// OpenAI Responses, and Anthropic Messages wire protocols.
pub struct HttpLlmProvider {
    label: String,
    cfg: ProviderConfig,
    api_key: SecretString,
    client: Client,
}

fn format_text_with_attachments(base_text: &str, attachments: &[Attachment]) -> String {
    let mut out = base_text.to_string();
    for att in attachments {
        if let Some(txt) = &att.text_content
            && !txt.is_empty()
        {
            out.push_str(&format!(
                "\n\n<attachment name=\"{}\" mime=\"{}\">\n{}\n</attachment>",
                att.name, att.mime_type, txt
            ));
        }
    }
    out
}

fn build_openai_content_value(msg: &ChatMessage) -> Value {
    let combined_text = format_text_with_attachments(&msg.content, &msg.attachments);
    let image_urls: Vec<&str> = msg
        .attachments
        .iter()
        .filter(|a| a.mime_type.starts_with("image/"))
        .filter_map(|a| a.data_url.as_deref())
        .collect();
    if image_urls.is_empty() {
        json!(combined_text)
    } else {
        let mut parts = Vec::with_capacity(image_urls.len() + 1);
        parts.push(json!({ "type": "text", "text": combined_text }));
        for url in image_urls {
            parts.push(json!({
                "type": "image_url",
                "image_url": { "url": url }
            }));
        }
        Value::Array(parts)
    }
}

fn build_anthropic_content_value(msg: &ChatMessage) -> Value {
    let combined_text = format_text_with_attachments(&msg.content, &msg.attachments);
    let images: Vec<(&str, &str)> = msg
        .attachments
        .iter()
        .filter(|a| a.mime_type.starts_with("image/"))
        .filter_map(|a| {
            let url = a.data_url.as_deref()?;
            let (_, b64) = url.split_once(";base64,")?;
            Some((a.mime_type.as_str(), b64))
        })
        .collect();
    if images.is_empty() {
        json!(combined_text)
    } else {
        let mut parts = Vec::with_capacity(images.len() + 1);
        for (mime, b64) in images {
            parts.push(json!({
                "type": "image",
                "source": {
                    "type": "base64",
                    "media_type": mime,
                    "data": b64,
                }
            }));
        }
        parts.push(json!({ "type": "text", "text": combined_text }));
        Value::Array(parts)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderTestResult {
    pub ok: bool,
    pub latency_ms: u64,
    pub status_code: u16,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelProfileStatus {
    pub id: String,
    pub label: String,
    pub provider_preset: String,
    pub kind: ProviderKind,
    pub base_url: String,
    pub api_key_env: String,
    pub model: String,
    pub context_length: usize,
    pub reasoning_effort: Option<String>,
    pub preserve_reasoning_content: bool,
    pub allow_disable_thinking: bool,
    pub disable_thinking: bool,
    pub supports_vision: bool,
    pub has_api_key: bool,
    pub requires_api_key: bool,
}

impl HttpLlmProvider {
    pub fn new(
        label: impl Into<String>,
        cfg: ProviderConfig,
        api_key: SecretString,
    ) -> Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(cfg.timeout_secs.max(10)))
            .build()?;
        Ok(Self {
            label: label.into(),
            cfg,
            api_key,
            client,
        })
    }

    pub async fn probe_connection(&self) -> ProviderTestResult {
        let started = Instant::now();
        let req = LlmRequest {
            messages: vec![ChatMessage::user(
                "probe",
                "Reply with OK",
                crate::types::ChannelKind::Cli,
            )],
            tools: Vec::new(),
            temperature: Some(0.0),
            max_tokens: Some(12),
            reasoning_effort_override: Some("low".to_string()),
            json_mode: false,
        };
        let url = self.endpoint_url();
        let payload = match self.cfg.kind {
            ProviderKind::AnthropicMessages => self.build_anthropic_payload(&req, false),
            ProviderKind::OpenaiChat | ProviderKind::OpenaiResponses => {
                self.build_openai_chat_payload(&req, false)
            }
        };
        let mut builder = self.client.post(&url).json(&payload);
        if !self.api_key.is_empty() {
            builder = match self.cfg.kind {
                ProviderKind::AnthropicMessages => builder
                    .header("x-api-key", self.api_key.expose())
                    .header("anthropic-version", "2023-06-01"),
                ProviderKind::OpenaiChat | ProviderKind::OpenaiResponses => {
                    builder.bearer_auth(self.api_key.expose())
                }
            };
        } else if self.cfg.kind == ProviderKind::AnthropicMessages {
            builder = builder.header("anthropic-version", "2023-06-01");
        }

        match builder.timeout(Duration::from_secs(20)).send().await {
            Ok(resp) => {
                let code = resp.status().as_u16();
                let ms = started.elapsed().as_millis() as u64;
                if resp.status().is_success() {
                    ProviderTestResult {
                        ok: true,
                        latency_ms: ms,
                        status_code: code,
                        detail: format!("Connected to {} ({} ms)", self.cfg.model, ms),
                    }
                } else {
                    let body = resp.text().await.unwrap_or_default();
                    let safe: String = body.chars().take(240).collect();
                    ProviderTestResult {
                        ok: false,
                        latency_ms: ms,
                        status_code: code,
                        detail: format!("HTTP {code}: {safe}"),
                    }
                }
            }
            Err(e) => ProviderTestResult {
                ok: false,
                latency_ms: started.elapsed().as_millis() as u64,
                status_code: 0,
                detail: e.to_string(),
            },
        }
    }

    pub fn build_openai_chat_payload(&self, req: &LlmRequest, stream: bool) -> Value {
        let messages: Vec<Value> = req
            .messages
            .iter()
            .map(|m| {
                let role = match m.role {
                    Role::System => "system",
                    Role::User => "user",
                    Role::Assistant => "assistant",
                    Role::Tool => "tool",
                };
                let mut obj = json!({
                    "role": role,
                    "content": build_openai_content_value(m),
                });
                if m.role == Role::Assistant
                    && self.cfg.preserve_reasoning_content
                    && let Some(rc) = &m.reasoning_content
                    && !rc.is_empty()
                {
                    obj["reasoning_content"] = json!(rc);
                }
                if !m.tool_calls.is_empty() {
                    obj["tool_calls"] = Value::Array(
                        m.tool_calls
                            .iter()
                            .map(|tc| {
                                json!({
                                    "id": tc.id,
                                    "type": "function",
                                    "function": {
                                        "name": tc.name,
                                        "arguments": tc.arguments.to_string(),
                                    }
                                })
                            })
                            .collect(),
                    );
                }
                if let Some(tcid) = &m.tool_call_id {
                    obj["tool_call_id"] = json!(tcid);
                }
                obj
            })
            .collect();

        let mut payload = json!({
            "model": self.cfg.model,
            "messages": messages,
            "max_tokens": req.max_tokens.unwrap_or(self.cfg.max_tokens),
            "stream": stream,
        });

        if stream {
            payload["stream_options"] = json!({ "include_usage": true });
        }

        if let Some(temp) = req.temperature {
            payload["temperature"] = json!(temp);
        }

        if req.json_mode {
            payload["response_format"] = json!({ "type": "json_object" });
        }

        // GLM-5.4 enforces thinking; never send thinking.type="disabled" unless allow_disable_thinking=true.
        let requested_off = req.reasoning_effort_override.as_deref() == Some("off");
        if self.cfg.allow_disable_thinking && (self.cfg.disable_thinking || requested_off) {
            payload["thinking"] = json!({ "type": "disabled" });
        } else {
            let effort = req
                .reasoning_effort_override
                .as_deref()
                .filter(|v| *v != "off")
                .or(self.cfg.reasoning_effort.as_deref());
            if let Some(eff) = effort
                && !eff.trim().is_empty()
                && eff != "default"
            {
                payload["reasoning_effort"] = json!(eff);
            }
            if self.cfg.preserve_reasoning_content {
                payload["thinking"] = json!({ "type": "enabled", "clear_thinking": false });
            }
        }

        if !req.tools.is_empty() {
            payload["tools"] = Value::Array(
                req.tools
                    .iter()
                    .map(|t| {
                        json!({
                            "type": "function",
                            "function": {
                                "name": t.name,
                                "description": t.description,
                                "parameters": t.parameters,
                            }
                        })
                    })
                    .collect(),
            );
        }

        payload
    }

    pub fn build_anthropic_payload(&self, req: &LlmRequest, stream: bool) -> Value {
        let system_text: String = req
            .messages
            .iter()
            .filter(|m| m.role == Role::System)
            .map(|m| m.content.as_str())
            .collect::<Vec<_>>()
            .join("\n\n");

        let messages: Vec<Value> = req
            .messages
            .iter()
            .filter(|m| m.role != Role::System)
            .map(|m| {
                let role = match m.role {
                    Role::Assistant => "assistant",
                    _ => "user",
                };
                json!({
                    "role": role,
                    "content": build_anthropic_content_value(m),
                })
            })
            .collect();

        let mut payload = json!({
            "model": self.cfg.model,
            "max_tokens": req.max_tokens.unwrap_or(self.cfg.max_tokens),
            "messages": messages,
            "stream": stream,
        });

        if !system_text.is_empty() {
            payload["system"] = json!([{
                "type": "text",
                "text": system_text,
                "cache_control": { "type": "ephemeral" }
            }]);
        }

        if !req.tools.is_empty() {
            payload["tools"] = Value::Array(
                req.tools
                    .iter()
                    .map(|t| {
                        json!({
                            "name": t.name,
                            "description": t.description,
                            "input_schema": t.parameters,
                        })
                    })
                    .collect(),
            );
        }

        payload
    }

    fn endpoint_url(&self) -> String {
        let base = self.cfg.base_url.trim_end_matches('/');
        match self.cfg.kind {
            ProviderKind::OpenaiChat => format!("{base}/chat/completions"),
            ProviderKind::OpenaiResponses => format!("{base}/responses"),
            ProviderKind::AnthropicMessages => format!("{base}/messages"),
        }
    }

    fn parse_openai_usage(v: &Value) -> TokenUsage {
        let prompt_tokens = v.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0);
        let completion_tokens = v
            .get("completion_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let cache_read_tokens = v
            .get("prompt_tokens_details")
            .and_then(|d| d.get("cached_tokens"))
            .and_then(Value::as_u64)
            .or_else(|| v.get("cache_read_tokens").and_then(Value::as_u64))
            .unwrap_or(0);
        let cache_creation_tokens = v
            .get("cache_creation_input_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        TokenUsage {
            prompt_tokens,
            completion_tokens,
            cache_read_tokens,
            cache_creation_tokens,
            estimated_cost_usd: 0.0,
        }
    }

    fn parse_openai_response(&self, body: Value) -> Result<LlmResponse> {
        let choice = body
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .ok_or_else(|| NovaError::Provider {
                provider: self.label.clone(),
                message: "missing choices[0] in OpenAI response".to_string(),
            })?;
        let msg = choice.get("message").unwrap_or(&Value::Null);
        let content = msg
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let reasoning_content = msg
            .get("reasoning_content")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let mut tool_calls = Vec::new();
        if let Some(arr) = msg.get("tool_calls").and_then(Value::as_array) {
            for item in arr {
                let id = item
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let func = item.get("function").unwrap_or(&Value::Null);
                let name = func
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let args_raw = func
                    .get("arguments")
                    .and_then(Value::as_str)
                    .unwrap_or("{}");
                let arguments = serde_json::from_str(args_raw).unwrap_or_else(|_| json!({}));
                if !name.is_empty() {
                    tool_calls.push(ToolCall {
                        id,
                        name,
                        arguments,
                    });
                }
            }
        }
        let usage = body
            .get("usage")
            .map(Self::parse_openai_usage)
            .unwrap_or_default();
        let finish_reason = choice
            .get("finish_reason")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        Ok(LlmResponse {
            model: body
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or(&self.cfg.model)
                .to_string(),
            content,
            reasoning_content,
            tool_calls,
            usage,
            finish_reason,
        })
    }

    fn parse_anthropic_response(&self, body: Value) -> Result<LlmResponse> {
        let mut content = String::new();
        let mut reasoning = String::new();
        let mut tool_calls = Vec::new();
        if let Some(blocks) = body.get("content").and_then(Value::as_array) {
            for b in blocks {
                match b.get("type").and_then(Value::as_str).unwrap_or("") {
                    "text" => {
                        if let Some(t) = b.get("text").and_then(Value::as_str) {
                            content.push_str(t);
                        }
                    }
                    "thinking" => {
                        if let Some(t) = b.get("thinking").and_then(Value::as_str) {
                            reasoning.push_str(t);
                        }
                    }
                    "tool_use" => {
                        let id = b
                            .get("id")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        let name = b
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        let arguments = b.get("input").cloned().unwrap_or_else(|| json!({}));
                        if !name.is_empty() {
                            tool_calls.push(ToolCall {
                                id,
                                name,
                                arguments,
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
        let usage_v = body.get("usage").unwrap_or(&Value::Null);
        let usage = TokenUsage {
            prompt_tokens: usage_v
                .get("input_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            completion_tokens: usage_v
                .get("output_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            cache_read_tokens: usage_v
                .get("cache_read_input_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            cache_creation_tokens: usage_v
                .get("cache_creation_input_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            estimated_cost_usd: 0.0,
        };
        Ok(LlmResponse {
            model: body
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or(&self.cfg.model)
                .to_string(),
            content,
            reasoning_content: if reasoning.is_empty() {
                None
            } else {
                Some(reasoning)
            },
            tool_calls,
            usage,
            finish_reason: body
                .get("stop_reason")
                .and_then(Value::as_str)
                .map(ToString::to_string),
        })
    }
}

#[async_trait]
impl LlmProvider for HttpLlmProvider {
    fn model_name(&self) -> &str {
        &self.cfg.model
    }

    fn provider_label(&self) -> &str {
        &self.label
    }

    async fn complete(&self, req: LlmRequest) -> Result<LlmResponse> {
        let url = self.endpoint_url();
        let (payload, req_builder) = match self.cfg.kind {
            ProviderKind::AnthropicMessages => {
                let p = self.build_anthropic_payload(&req, false);
                let b = self
                    .client
                    .post(&url)
                    .header("x-api-key", self.api_key.expose())
                    .header("anthropic-version", "2023-06-01");
                (p, b)
            }
            ProviderKind::OpenaiChat | ProviderKind::OpenaiResponses => {
                let p = self.build_openai_chat_payload(&req, false);
                let mut b = self.client.post(&url);
                if !self.api_key.is_empty() {
                    b = b.bearer_auth(self.api_key.expose());
                }
                (p, b)
            }
        };

        let resp = req_builder.json(&payload).send().await?;
        let status = resp.status();
        let text = resp.text().await?;
        if !status.is_success() {
            let safe_detail: String = text.chars().take(400).collect();
            return Err(NovaError::Provider {
                provider: self.label.clone(),
                message: format!("HTTP {status}: {safe_detail}"),
            });
        }
        let body: Value = serde_json::from_str(&text)?;
        match self.cfg.kind {
            ProviderKind::AnthropicMessages => self.parse_anthropic_response(body),
            ProviderKind::OpenaiChat | ProviderKind::OpenaiResponses => {
                self.parse_openai_response(body)
            }
        }
    }

    async fn stream(&self, req: LlmRequest, tx: mpsc::Sender<StreamChunk>) -> Result<LlmResponse> {
        if self.cfg.kind != ProviderKind::OpenaiChat {
            let full = self.complete(req).await?;
            if let Some(rc) = &full.reasoning_content {
                let _ = tx.send(StreamChunk::ReasoningDelta(rc.clone())).await;
            }
            if !full.content.is_empty() {
                let _ = tx.send(StreamChunk::TextDelta(full.content.clone())).await;
            }
            return Ok(full);
        }

        let url = self.endpoint_url();
        let payload = self.build_openai_chat_payload(&req, true);
        let mut builder = self.client.post(&url);
        if !self.api_key.is_empty() {
            builder = builder.bearer_auth(self.api_key.expose());
        }
        let resp = builder.json(&payload).send().await?;

        let status = resp.status();
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            let safe_detail: String = text.chars().take(400).collect();
            return Err(NovaError::Provider {
                provider: self.label.clone(),
                message: format!("HTTP {status}: {safe_detail}"),
            });
        }

        let mut content = String::new();
        let mut reasoning = String::new();
        let mut usage = TokenUsage::default();
        let mut finish_reason = None;
        let mut tool_acc: HashMap<usize, (String, String, String)> = HashMap::new();
        let mut buffer = String::new();

        let mut byte_stream = resp.bytes_stream();
        while let Some(chunk_res) = byte_stream.next().await {
            let chunk = chunk_res?;
            buffer.push_str(&String::from_utf8_lossy(&chunk));
            while let Some(nl_pos) = buffer.find('\n') {
                let line = buffer[..nl_pos].trim().to_string();
                buffer.drain(..=nl_pos);
                let Some(data) = line.strip_prefix("data:") else {
                    continue;
                };
                let data = data.trim();
                if data.is_empty() || data == "[DONE]" {
                    continue;
                }
                let Ok(v) = serde_json::from_str::<Value>(data) else {
                    continue;
                };
                if let Some(u) = v.get("usage")
                    && u.is_object()
                {
                    usage = Self::parse_openai_usage(u);
                }
                if let Some(choice) = v
                    .get("choices")
                    .and_then(Value::as_array)
                    .and_then(|a| a.first())
                {
                    if let Some(fr) = choice.get("finish_reason").and_then(Value::as_str) {
                        finish_reason = Some(fr.to_string());
                    }
                    let delta = choice.get("delta").unwrap_or(&Value::Null);
                    if let Some(rc) = delta.get("reasoning_content").and_then(Value::as_str)
                        && !rc.is_empty()
                    {
                        reasoning.push_str(rc);
                        let _ = tx.send(StreamChunk::ReasoningDelta(rc.to_string())).await;
                    }
                    if let Some(c) = delta.get("content").and_then(Value::as_str)
                        && !c.is_empty()
                    {
                        content.push_str(c);
                        let _ = tx.send(StreamChunk::TextDelta(c.to_string())).await;
                    }
                    if let Some(tcs) = delta.get("tool_calls").and_then(Value::as_array) {
                        for tc in tcs {
                            let idx = tc.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                            let entry = tool_acc.entry(idx).or_default();
                            if let Some(id) = tc.get("id").and_then(Value::as_str) {
                                entry.0.push_str(id);
                            }
                            if let Some(func) = tc.get("function") {
                                if let Some(name) = func.get("name").and_then(Value::as_str) {
                                    entry.1.push_str(name);
                                }
                                if let Some(args) = func.get("arguments").and_then(Value::as_str) {
                                    entry.2.push_str(args);
                                }
                            }
                        }
                    }
                }
            }
        }

        let mut indexed: Vec<(usize, (String, String, String))> = tool_acc.into_iter().collect();
        indexed.sort_by_key(|(i, _)| *i);
        let tool_calls = indexed
            .into_iter()
            .filter(|(_, (_, name, _))| !name.is_empty())
            .map(|(_, (id, name, raw_args))| ToolCall {
                id,
                name,
                arguments: serde_json::from_str(&raw_args).unwrap_or_else(|_| json!({})),
            })
            .collect();

        Ok(LlmResponse {
            model: self.cfg.model.clone(),
            content,
            reasoning_content: if reasoning.is_empty() {
                None
            } else {
                Some(reasoning)
            },
            tool_calls,
            usage,
            finish_reason,
        })
    }
}

#[derive(Debug, Default)]
struct BreakerState {
    consecutive_failures: u32,
    opened_until: Option<Instant>,
}

struct RouterState {
    tiers: HashMap<ModelTier, Arc<dyn LlmProvider>>,
    fallbacks: Vec<Arc<dyn LlmProvider>>,
    profiles: HashMap<String, Arc<dyn LlmProvider>>,
    profile_statuses: Vec<ModelProfileStatus>,
}

fn build_router_state(
    section: &ProvidersSection,
    env_map: &HashMap<String, SecretString>,
) -> Result<RouterState> {
    let mut tiers: HashMap<ModelTier, Arc<dyn LlmProvider>> = HashMap::new();
    for (tier, label, cfg) in [
        (ModelTier::Primary, "primary", &section.primary),
        (ModelTier::Worker, "worker", &section.worker),
        (ModelTier::Fast, "fast", &section.fast),
    ] {
        let key = crate::config::NovaConfig::resolve_secret(&cfg.api_key_env, env_map)
            .unwrap_or_default();
        tiers.insert(
            tier,
            Arc::new(HttpLlmProvider::new(label, cfg.clone(), key)?),
        );
    }

    let mut fallbacks: Vec<Arc<dyn LlmProvider>> = Vec::new();
    for (idx, cfg) in section.fallbacks.iter().enumerate() {
        let key = crate::config::NovaConfig::resolve_secret(&cfg.api_key_env, env_map)
            .unwrap_or_default();
        fallbacks.push(Arc::new(HttpLlmProvider::new(
            format!("fallback_{idx}"),
            cfg.clone(),
            key,
        )?));
    }

    let mut profiles: HashMap<String, Arc<dyn LlmProvider>> = HashMap::new();
    let mut profile_statuses = Vec::new();
    for prof in section.effective_models() {
        let key_opt = crate::config::NovaConfig::resolve_secret(&prof.api_key_env, env_map);
        let requires_api_key = profile_requires_key(&prof);
        let has_api_key = !requires_api_key || key_opt.is_some();
        let key = key_opt.unwrap_or_default();
        let provider: Arc<dyn LlmProvider> = Arc::new(HttpLlmProvider::new(
            prof.id.clone(),
            prof.to_provider_config(),
            key,
        )?);
        profiles.insert(prof.id.clone(), provider);
        profile_statuses.push(ModelProfileStatus {
            id: prof.id,
            label: prof.label,
            provider_preset: prof.provider_preset,
            kind: prof.kind,
            base_url: prof.base_url,
            api_key_env: prof.api_key_env,
            model: prof.model,
            context_length: prof.context_length,
            reasoning_effort: prof.reasoning_effort,
            preserve_reasoning_content: prof.preserve_reasoning_content,
            allow_disable_thinking: prof.allow_disable_thinking,
            disable_thinking: prof.disable_thinking,
            supports_vision: prof.supports_vision,
            has_api_key,
            requires_api_key,
        });
    }

    Ok(RouterState {
        tiers,
        fallbacks,
        profiles,
        profile_statuses,
    })
}

fn profile_requires_key(prof: &ModelProfile) -> bool {
    let lower_url = prof.base_url.to_lowercase();
    if prof.provider_preset == "ollama"
        || lower_url.starts_with("http://127.0.0.1")
        || lower_url.starts_with("http://localhost")
    {
        false
    } else {
        !prof.api_key_env.trim().is_empty()
    }
}

/// Routes requests across Primary / Worker / Fast tiers and hot-swappable named ModelProfiles
/// with circuit-breaker fallback protection.
pub struct TieredModelRouter {
    state: RwLock<RouterState>,
    breakers: Mutex<HashMap<String, BreakerState>>,
}

impl TieredModelRouter {
    pub fn from_config(
        section: &ProvidersSection,
        env_map: &HashMap<String, SecretString>,
    ) -> Result<Self> {
        let state = build_router_state(section, env_map)?;
        Ok(Self {
            state: RwLock::new(state),
            breakers: Mutex::new(HashMap::new()),
        })
    }

    pub async fn hot_reload(
        &self,
        section: &ProvidersSection,
        env_map: &HashMap<String, SecretString>,
    ) -> Result<()> {
        let next = build_router_state(section, env_map)?;
        *self.state.write().await = next;
        self.breakers.lock().await.clear();
        Ok(())
    }

    pub fn with_providers(
        primary: Arc<dyn LlmProvider>,
        worker: Arc<dyn LlmProvider>,
        fast: Arc<dyn LlmProvider>,
        fallbacks: Vec<Arc<dyn LlmProvider>>,
    ) -> Self {
        let mut tiers = HashMap::new();
        tiers.insert(ModelTier::Primary, primary);
        tiers.insert(ModelTier::Worker, worker);
        tiers.insert(ModelTier::Fast, fast);
        Self {
            state: RwLock::new(RouterState {
                tiers,
                fallbacks,
                profiles: HashMap::new(),
                profile_statuses: Vec::new(),
            }),
            breakers: Mutex::new(HashMap::new()),
        }
    }

    pub async fn list_profile_statuses(&self) -> Vec<ModelProfileStatus> {
        self.state.read().await.profile_statuses.clone()
    }

    pub async fn has_key_for_profile(&self, profile_id: Option<&str>) -> bool {
        let guard = self.state.read().await;
        let target = profile_id.unwrap_or("primary");
        if let Some(st) = guard.profile_statuses.iter().find(|p| p.id == target) {
            return st.has_api_key;
        }
        guard
            .profile_statuses
            .first()
            .map(|p| p.has_api_key)
            .unwrap_or(false)
    }

    pub async fn model_for(&self, tier: ModelTier) -> String {
        self.state
            .read()
            .await
            .tiers
            .get(&tier)
            .map(|p| p.model_name().to_string())
            .unwrap_or_else(|| "unconfigured".to_string())
    }

    pub async fn model_for_profile(&self, profile_id: Option<&str>) -> String {
        let guard = self.state.read().await;
        if let Some(pid) = profile_id
            && let Some(p) = guard.profiles.get(pid)
        {
            return p.model_name().to_string();
        }
        guard
            .tiers
            .get(&ModelTier::Primary)
            .map(|p| p.model_name().to_string())
            .unwrap_or_else(|| "unconfigured".to_string())
    }

    async fn is_circuit_open(&self, label: &str) -> bool {
        let guard = self.breakers.lock().await;
        if let Some(state) = guard.get(label)
            && let Some(until) = state.opened_until
        {
            return Instant::now() < until;
        }
        false
    }

    async fn record_success(&self, label: &str) {
        let mut guard = self.breakers.lock().await;
        if let Some(state) = guard.get_mut(label) {
            state.consecutive_failures = 0;
            state.opened_until = None;
        }
    }

    async fn record_failure(&self, label: &str) {
        let mut guard = self.breakers.lock().await;
        let state = guard.entry(label.to_string()).or_default();
        state.consecutive_failures += 1;
        if state.consecutive_failures >= 3 {
            state.opened_until = Some(Instant::now() + Duration::from_secs(60));
        }
    }

    async fn candidate_chain(
        &self,
        tier: ModelTier,
        profile_id: Option<&str>,
    ) -> Vec<Arc<dyn LlmProvider>> {
        let guard = self.state.read().await;
        let mut chain = Vec::new();
        if let Some(pid) = profile_id
            && let Some(p) = guard.profiles.get(pid)
        {
            chain.push(Arc::clone(p));
            return chain;
        }
        if let Some(p) = guard.tiers.get(&tier) {
            chain.push(Arc::clone(p));
        }
        if tier == ModelTier::Primary
            && let Some(w) = guard.tiers.get(&ModelTier::Worker)
        {
            chain.push(Arc::clone(w));
        }
        for fb in &guard.fallbacks {
            chain.push(Arc::clone(fb));
        }
        chain
    }

    pub async fn complete(&self, tier: ModelTier, req: LlmRequest) -> Result<LlmResponse> {
        let chain = self.candidate_chain(tier, None).await;
        let mut last_err = NovaError::Config("no providers configured".to_string());
        for provider in chain {
            let label = provider.provider_label().to_string();
            if self.is_circuit_open(&label).await {
                continue;
            }
            match provider.complete(req.clone()).await {
                Ok(resp) => {
                    self.record_success(&label).await;
                    return Ok(resp);
                }
                Err(err) => {
                    self.record_failure(&label).await;
                    last_err = err;
                }
            }
        }
        Err(last_err)
    }

    pub async fn stream(
        &self,
        tier: ModelTier,
        req: LlmRequest,
        tx: mpsc::Sender<StreamChunk>,
    ) -> Result<LlmResponse> {
        self.stream_profile(None, tier, req, tx).await
    }

    pub async fn stream_profile(
        &self,
        profile_id: Option<&str>,
        fallback_tier: ModelTier,
        req: LlmRequest,
        tx: mpsc::Sender<StreamChunk>,
    ) -> Result<LlmResponse> {
        let chain = self.candidate_chain(fallback_tier, profile_id).await;
        let mut last_err = NovaError::Config("no providers configured".to_string());
        for provider in chain {
            let label = provider.provider_label().to_string();
            if self.is_circuit_open(&label).await {
                continue;
            }
            match provider.stream(req.clone(), tx.clone()).await {
                Ok(resp) => {
                    self.record_success(&label).await;
                    return Ok(resp);
                }
                Err(err) => {
                    self.record_failure(&label).await;
                    last_err = err;
                }
            }
        }
        Err(last_err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ChannelKind;

    #[test]
    fn glm54_payload_preserves_reasoning_and_never_disables_thinking() {
        let cfg = ProviderConfig {
            kind: ProviderKind::OpenaiChat,
            base_url: "https://example.invalid/v4".to_string(),
            api_key_env: "KEY".to_string(),
            model: "glm-5.4".to_string(),
            context_length: 1_048_576,
            reasoning_effort: Some("high".to_string()),
            preserve_reasoning_content: true,
            allow_disable_thinking: false,
            disable_thinking: true, // must be ignored when allow_disable_thinking=false
            timeout_secs: 60,
            max_tokens: 4096,
        };
        let p = HttpLlmProvider::new("primary", cfg, SecretString::new("test-key")).unwrap();
        let req = LlmRequest {
            messages: vec![
                ChatMessage::user("t1", "你好", ChannelKind::Cli),
                ChatMessage::assistant("t1", "在呢。", Some("保留思考链".to_string())),
            ],
            tools: Vec::new(),
            temperature: None,
            max_tokens: None,
            reasoning_effort_override: None,
            json_mode: false,
        };
        let payload = p.build_openai_chat_payload(&req, false);
        assert_eq!(payload["reasoning_effort"], "high");
        assert_eq!(payload["thinking"]["type"], "enabled");
        assert_eq!(payload["thinking"]["clear_thinking"], false);
        assert_eq!(payload["messages"][1]["reasoning_content"], "保留思考链");
    }

    #[test]
    fn fast_tier_disables_thinking_when_allowed() {
        let cfg = ProviderConfig {
            kind: ProviderKind::OpenaiChat,
            base_url: "https://example.invalid/v4".to_string(),
            api_key_env: "KEY".to_string(),
            model: "glm-4.5-air".to_string(),
            context_length: 128_000,
            reasoning_effort: None,
            preserve_reasoning_content: false,
            allow_disable_thinking: true,
            disable_thinking: true,
            timeout_secs: 30,
            max_tokens: 512,
        };
        let p = HttpLlmProvider::new("fast", cfg, SecretString::new("test-key")).unwrap();
        let req = LlmRequest {
            messages: vec![ChatMessage::user("t1", "route", ChannelKind::Cli)],
            tools: Vec::new(),
            temperature: Some(0.0),
            max_tokens: Some(128),
            reasoning_effort_override: None,
            json_mode: true,
        };
        let payload = p.build_openai_chat_payload(&req, false);
        assert_eq!(payload["thinking"]["type"], "disabled");
        assert_eq!(payload["response_format"]["type"], "json_object");
    }

    #[tokio::test]
    async fn local_loopback_streaming_and_usage_parsing_works() {
        use axum::{Router, routing::post};

        let app = Router::new().route(
            "/chat/completions",
            post(|| async {
                let sse = concat!(
                    "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"think1\"}}]}\n\n",
                    "data: {\"choices\":[{\"delta\":{\"content\":\"Hello \"}}]}\n\n",
                    "data: {\"choices\":[{\"delta\":{\"content\":\"Nova\"},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":1000,\"completion_tokens\":20,\"prompt_tokens_details\":{\"cached_tokens\":850}}}\n\n",
                    "data: [DONE]\n\n"
                );
                (
                    [(axum::http::header::CONTENT_TYPE, "text/event-stream")],
                    sse,
                )
            }),
        );

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let cfg = ProviderConfig {
            kind: ProviderKind::OpenaiChat,
            base_url: format!("http://{addr}"),
            api_key_env: "KEY".to_string(),
            model: "glm-5.4".to_string(),
            context_length: 128_000,
            reasoning_effort: Some("low".to_string()),
            preserve_reasoning_content: true,
            allow_disable_thinking: false,
            disable_thinking: false,
            timeout_secs: 15,
            max_tokens: 256,
        };
        let provider = HttpLlmProvider::new("local-fixture", cfg, SecretString::new("k")).unwrap();
        let (tx, mut rx) = mpsc::channel(16);
        let resp = provider
            .stream(
                LlmRequest {
                    messages: vec![ChatMessage::user("t", "hi", ChannelKind::Cli)],
                    tools: vec![],
                    temperature: None,
                    max_tokens: None,
                    reasoning_effort_override: None,
                    json_mode: false,
                },
                tx,
            )
            .await
            .unwrap();

        let mut chunks = Vec::new();
        while let Some(c) = rx.recv().await {
            chunks.push(c);
        }
        assert_eq!(resp.content, "Hello Nova");
        assert_eq!(resp.reasoning_content.as_deref(), Some("think1"));
        assert_eq!(resp.usage.prompt_tokens, 1000);
        assert_eq!(resp.usage.cache_read_tokens, 850);
        assert!((resp.usage.cache_hit_ratio() - 0.85).abs() < 1e-6);
        assert_eq!(chunks.len(), 3);
    }

    #[test]
    fn multimodal_attachments_serialize_for_openai_and_anthropic() {
        let cfg = ProviderConfig {
            kind: ProviderKind::OpenaiChat,
            base_url: "https://example.invalid/v1".to_string(),
            api_key_env: "KEY".to_string(),
            model: "gpt-4.1".to_string(),
            context_length: 128_000,
            reasoning_effort: None,
            preserve_reasoning_content: false,
            allow_disable_thinking: true,
            disable_thinking: false,
            timeout_secs: 60,
            max_tokens: 1024,
        };
        let p = HttpLlmProvider::new("vision", cfg, SecretString::new("k")).unwrap();
        let msg = ChatMessage::user_with_attachments(
            "t1",
            "Inspect this image",
            ChannelKind::WebStudio,
            vec![
                Attachment {
                    name: "shot.png".into(),
                    mime_type: "image/png".into(),
                    data_url: Some("data:image/png;base64,iVBORw0KGgo=".into()),
                    text_content: None,
                },
                Attachment {
                    name: "notes.txt".into(),
                    mime_type: "text/plain".into(),
                    data_url: None,
                    text_content: Some("hello attachment".into()),
                },
            ],
        );
        let req = LlmRequest {
            messages: vec![msg],
            tools: vec![],
            temperature: None,
            max_tokens: None,
            reasoning_effort_override: None,
            json_mode: false,
        };
        let oa = p.build_openai_chat_payload(&req, false);
        let parts = oa["messages"][0]["content"].as_array().unwrap();
        assert_eq!(parts.len(), 2);
        assert!(
            parts[0]["text"]
                .as_str()
                .unwrap()
                .contains("hello attachment")
        );
        assert_eq!(parts[1]["type"], "image_url");

        let ant = p.build_anthropic_payload(&req, false);
        let ant_parts = ant["messages"][0]["content"].as_array().unwrap();
        assert_eq!(ant_parts[0]["type"], "image");
        assert_eq!(ant_parts[0]["source"]["media_type"], "image/png");
        assert_eq!(ant_parts[0]["source"]["data"], "iVBORw0KGgo=");
    }
}
