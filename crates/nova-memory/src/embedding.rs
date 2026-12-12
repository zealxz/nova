use std::time::Duration;

use async_trait::async_trait;
use nova_core::{NovaError, Result, SecretString};
use reqwest::Client;
use serde_json::{Value, json};

#[async_trait]
pub trait EmbeddingProvider: Send + Sync {
    fn is_enabled(&self) -> bool;
    fn model_name(&self) -> &str;
    fn dimensions(&self) -> usize;
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>>;
}

/// Graceful zero-vector fallback when external Embedding API is disabled or offline.
pub struct NoopEmbeddingProvider;

#[async_trait]
impl EmbeddingProvider for NoopEmbeddingProvider {
    fn is_enabled(&self) -> bool {
        false
    }

    fn model_name(&self) -> &str {
        "none"
    }

    fn dimensions(&self) -> usize {
        0
    }

    async fn embed(&self, _texts: &[String]) -> Result<Vec<Vec<f32>>> {
        Ok(Vec::new())
    }
}

/// OpenAI-compatible HTTP Embedding client (works with Z.AI `embedding-3`, OpenAI, SiliconFlow, Ollama `/v1/embeddings`).
pub struct OpenAiEmbeddingProvider {
    base_url: String,
    model: String,
    dimensions: usize,
    api_key: SecretString,
    client: Client,
}

impl OpenAiEmbeddingProvider {
    pub fn new(
        base_url: impl Into<String>,
        model: impl Into<String>,
        dimensions: usize,
        api_key: SecretString,
        timeout_secs: u64,
    ) -> Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(timeout_secs.max(5)))
            .build()?;
        Ok(Self {
            base_url: base_url.into(),
            model: model.into(),
            dimensions,
            api_key,
            client,
        })
    }
}

#[async_trait]
impl EmbeddingProvider for OpenAiEmbeddingProvider {
    fn is_enabled(&self) -> bool {
        !self.api_key.is_empty() && !self.base_url.trim().is_empty()
    }

    fn model_name(&self) -> &str {
        &self.model
    }

    fn dimensions(&self) -> usize {
        self.dimensions
    }

    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        if texts.is_empty() || !self.is_enabled() {
            return Ok(Vec::new());
        }
        let url = format!("{}/embeddings", self.base_url.trim_end_matches('/'));
        let mut payload = json!({
            "model": self.model,
            "input": texts,
        });
        if self.dimensions > 0 {
            payload["dimensions"] = json!(self.dimensions);
        }
        let resp = self
            .client
            .post(&url)
            .bearer_auth(self.api_key.expose())
            .json(&payload)
            .send()
            .await?;
        let status = resp.status();
        let body_text = resp.text().await?;
        if !status.is_success() {
            let snippet: String = body_text.chars().take(300).collect();
            return Err(NovaError::Provider {
                provider: "embedding".to_string(),
                message: format!("HTTP {status}: {snippet}"),
            });
        }
        let v: Value = serde_json::from_str(&body_text)?;
        let arr = v
            .get("data")
            .and_then(Value::as_array)
            .ok_or_else(|| NovaError::Provider {
                provider: "embedding".to_string(),
                message: "missing data array in embeddings response".to_string(),
            })?;
        let mut out = Vec::with_capacity(arr.len());
        for item in arr {
            let emb = item
                .get("embedding")
                .and_then(Value::as_array)
                .ok_or_else(|| NovaError::Provider {
                    provider: "embedding".to_string(),
                    message: "missing embedding vector".to_string(),
                })?;
            let vec: Vec<f32> = emb
                .iter()
                .map(|x| x.as_f64().unwrap_or(0.0) as f32)
                .collect();
            out.push(vec);
        }
        Ok(out)
    }
}

pub fn f32_slice_to_le_bytes(vec: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(std::mem::size_of_val(vec));
    for v in vec {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    bytes
}
