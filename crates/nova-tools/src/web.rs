use std::time::Duration;

use dom_smoothie::Readability;
use nova_core::config::{SecretString, WebConfig};
use nova_core::{NovaError, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use url::Url;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub title: String,
    pub url: String,
    pub snippet: String,
    pub engine: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebPageExtract {
    pub url: String,
    pub title: String,
    pub markdown: String,
    pub extractor: String,
}

/// Pure-Rust web search & extraction cascade:
/// - Search: configured Exa API -> self-hosted local SearXNG (`127.0.0.1:8888`)
/// - Fetch: native `reqwest` + `dom_smoothie` (Mozilla Readability) + `htmd` -> `r.jina.ai` fallback
pub struct WebCascade {
    cfg: WebConfig,
    exa_key: Option<SecretString>,
    client: Client,
}

impl WebCascade {
    pub fn new(cfg: WebConfig, exa_key: Option<SecretString>) -> Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(cfg.fetch_timeout_secs.max(5)))
            .user_agent("NovaAgent/0.1 (+https://github.com/zealxz/nova)")
            .build()?;
        Ok(Self {
            cfg,
            exa_key,
            client,
        })
    }

    pub async fn search(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>> {
        let q = query.trim();
        if q.is_empty() {
            return Err(NovaError::Validation(
                "search query cannot be empty".to_string(),
            ));
        }
        let cap = limit.clamp(1, 15);

        // Tier 1: Exa API if key is configured
        if let Some(key) = &self.exa_key
            && !key.is_empty()
            && let Ok(hits) = self.search_exa(q, cap, key).await
            && !hits.is_empty()
        {
            return Ok(hits);
        }

        // Tier 2: Local self-hosted SearXNG JSON API
        if !self.cfg.searxng_url.trim().is_empty() {
            return self.search_searxng(q, cap).await;
        }

        Err(NovaError::Tool {
            tool: "web_search".to_string(),
            message: "no search backend available (configure Exa key or local SearXNG)".to_string(),
        })
    }

    async fn search_exa(
        &self,
        query: &str,
        limit: usize,
        key: &SecretString,
    ) -> Result<Vec<SearchHit>> {
        let resp = self
            .client
            .post("https://api.exa.ai/search")
            .header("x-api-key", key.expose())
            .json(&json!({
                "query": query,
                "numResults": limit,
                "contents": { "highlights": { "numSentences": 2 } }
            }))
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(NovaError::Tool {
                tool: "web_search".to_string(),
                message: format!("Exa HTTP {}", resp.status()),
            });
        }
        let body: Value = resp.json().await?;
        let mut hits = Vec::new();
        if let Some(arr) = body.get("results").and_then(Value::as_array) {
            for r in arr.iter().take(limit) {
                let title = r
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let url = r
                    .get("url")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let snippet = r
                    .get("highlights")
                    .and_then(Value::as_array)
                    .and_then(|h| h.first())
                    .and_then(Value::as_str)
                    .or_else(|| r.get("text").and_then(Value::as_str))
                    .unwrap_or("")
                    .chars()
                    .take(280)
                    .collect();
                if !url.is_empty() {
                    hits.push(SearchHit {
                        title,
                        url,
                        snippet,
                        engine: "exa".to_string(),
                    });
                }
            }
        }
        Ok(hits)
    }

    async fn search_searxng(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>> {
        let mut url = Url::parse(&format!(
            "{}/search",
            self.cfg.searxng_url.trim_end_matches('/')
        ))
        .map_err(|e| NovaError::Validation(format!("invalid searxng url: {e}")))?;
        url.query_pairs_mut()
            .append_pair("q", query)
            .append_pair("format", "json");

        let resp = self.client.get(url).send().await?;
        if !resp.status().is_success() {
            return Err(NovaError::Tool {
                tool: "web_search".to_string(),
                message: format!("SearXNG HTTP {}", resp.status()),
            });
        }
        let body: Value = resp.json().await?;
        let mut hits = Vec::new();
        if let Some(arr) = body.get("results").and_then(Value::as_array) {
            for r in arr.iter().take(limit) {
                let title = r
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let url = r
                    .get("url")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let snippet = r
                    .get("content")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .chars()
                    .take(280)
                    .collect();
                if !url.is_empty() {
                    hits.push(SearchHit {
                        title,
                        url,
                        snippet,
                        engine: "searxng".to_string(),
                    });
                }
            }
        }
        Ok(hits)
    }

    pub async fn fetch_markdown(&self, raw_url: &str) -> Result<WebPageExtract> {
        let parsed = Url::parse(raw_url.trim())
            .map_err(|e| NovaError::Validation(format!("invalid url '{raw_url}': {e}")))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(NovaError::Validation(
                "only http/https URLs are permitted".to_string(),
            ));
        }

        // Tier 1: Native pure-Rust HTTP + dom_smoothie (Readability) + htmd
        if let Ok(resp) = self.client.get(parsed.as_str()).send().await
            && resp.status().is_success()
            && let Ok(html) = resp.text().await
            && let Some(extracted) = extract_html_to_markdown(&html, parsed.as_str())
            && extracted.markdown.chars().count() >= 80
        {
            return Ok(extracted);
        }

        // Tier 2: Fallback to Jina Reader for JS-heavy pages
        let jina_prefix = self.cfg.jina_reader_prefix.trim();
        if !jina_prefix.is_empty() {
            let jina_url = format!("{jina_prefix}{}", parsed.as_str());
            let resp = self.client.get(&jina_url).send().await?;
            if resp.status().is_success() {
                let md = resp.text().await?;
                return Ok(WebPageExtract {
                    url: parsed.to_string(),
                    title: parsed.host_str().unwrap_or("page").to_string(),
                    markdown: md,
                    extractor: "jina_reader".to_string(),
                });
            }
        }

        Err(NovaError::Tool {
            tool: "web_fetch".to_string(),
            message: format!("failed to extract readable content from {parsed}"),
        })
    }
}

pub fn extract_html_to_markdown(html: &str, url: &str) -> Option<WebPageExtract> {
    let mut readability = Readability::new(html, Some(url), None).ok()?;
    let article = readability.parse().ok()?;
    let md = htmd::convert(&article.content).unwrap_or_else(|_| article.text_content.to_string());
    let cleaned = md.trim().to_string();
    if cleaned.is_empty() {
        return None;
    }
    Some(WebPageExtract {
        url: url.to_string(),
        title: article.title,
        markdown: cleaned,
        extractor: "dom_smoothie+htmd".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_rust_readability_strips_nav_and_emits_markdown() {
        let html = r#"
        <html><head><title>Nova Architecture</title></head>
        <body>
            <nav>Home | About | Ads | Login</nav>
            <article>
                <h1>Nova Memory Core</h1>
                <p>Nova combines SQLite FTS5 trigram search, sqlite-vec dense vectors, and bi-temporal supersession inside a single static binary.</p>
                <p>Dynamic recall attaches ephemerally right before the current turn so the upstream Prompt Cache stays warm across turns.</p>
            </article>
            <footer>Copyright 2026</footer>
        </body></html>
        "#;
        let out = extract_html_to_markdown(html, "https://example.org/nova").unwrap();
        assert_eq!(out.extractor, "dom_smoothie+htmd");
        assert!(out.markdown.contains("SQLite FTS5 trigram"));
        assert!(out.markdown.contains("Prompt Cache"));
    }

    #[tokio::test]
    async fn searxng_local_loopback_search_works() {
        use axum::{Json, Router, routing::get};

        let app = Router::new().route(
            "/search",
            get(|| async {
                Json(json!({
                    "results": [
                        {
                            "title": "Rust Landlock Crate",
                            "url": "https://crates.io/crates/landlock",
                            "content": "Safe Linux Landlock LSM abstraction."
                        }
                    ]
                }))
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let cfg = WebConfig {
            searxng_url: format!("http://{addr}"),
            exa_api_key_env: String::new(),
            jina_reader_prefix: String::new(),
            fetch_timeout_secs: 10,
        };
        let web = WebCascade::new(cfg, None).unwrap();
        let hits = web.search("landlock rust", 5).await.unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].engine, "searxng");
        assert!(hits[0].title.contains("Landlock"));
    }
}
