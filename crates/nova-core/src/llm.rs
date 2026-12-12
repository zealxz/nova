use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::{Mutex, mpsc};

use crate::config::{ProviderConfig, ProviderKind, ProvidersSection, SecretString};
use crate::error::{NovaError, Result};
use crate::types::{ChatMessage, Role, TokenUsage, ToolCall, ToolDefinition};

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
                    "content": m.content,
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
        if self.cfg.allow_disable_thinking && self.cfg.disable_thinking {
            payload["thinking"] = json!({ "type": "disabled" });
        } else {
            let effort = req
                .reasoning_effort_override
                .as_deref()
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
                    "content": m.content,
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
                let b = self.client.post(&url).bearer_auth(self.api_key.expose());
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
        let resp = self
            .client
            .post(&url)
            .bearer_auth(self.api_key.expose())
            .json(&payload)
            .send()
            .await?;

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

/// Routes requests across Primary / Worker / Fast tiers with circuit-breaker fallback protection.
pub struct TieredModelRouter {
    tiers: HashMap<ModelTier, Arc<dyn LlmProvider>>,
    fallbacks: Vec<Arc<dyn LlmProvider>>,
    breakers: Mutex<HashMap<String, BreakerState>>,
}

impl TieredModelRouter {
    pub fn from_config(
        section: &ProvidersSection,
        env_map: &HashMap<String, SecretString>,
    ) -> Result<Self> {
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

        Ok(Self {
            tiers,
            fallbacks,
            breakers: Mutex::new(HashMap::new()),
        })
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
            tiers,
            fallbacks,
            breakers: Mutex::new(HashMap::new()),
        }
    }

    pub fn model_for(&self, tier: ModelTier) -> &str {
        self.tiers
            .get(&tier)
            .map(|p| p.model_name())
            .unwrap_or("unconfigured")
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

    fn candidate_chain(&self, tier: ModelTier) -> Vec<Arc<dyn LlmProvider>> {
        let mut chain = Vec::new();
        if let Some(p) = self.tiers.get(&tier) {
            chain.push(Arc::clone(p));
        }
        if tier == ModelTier::Primary
            && let Some(w) = self.tiers.get(&ModelTier::Worker)
        {
            chain.push(Arc::clone(w));
        }
        for fb in &self.fallbacks {
            chain.push(Arc::clone(fb));
        }
        chain
    }

    pub async fn complete(&self, tier: ModelTier, req: LlmRequest) -> Result<LlmResponse> {
        let chain = self.candidate_chain(tier);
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
        let chain = self.candidate_chain(tier);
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
}
