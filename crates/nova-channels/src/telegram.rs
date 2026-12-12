use std::collections::BTreeMap;
use std::time::Duration;

use hmac::{Hmac, Mac};
use nova_core::{NovaError, Result, SecretString};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::Sha256;

use crate::weixin::chunk_text_preserving_paragraphs;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramInboundUpdate {
    pub update_id: i64,
    pub chat_id: String,
    pub text: String,
    pub username: Option<String>,
}

/// Telegram Bot API client supporting long-polling, safe 4000-char chunked delivery,
/// and official Telegram Mini App `initData` HMAC-SHA256 verification.
#[derive(Clone)]
pub struct TelegramBotClient {
    base_url: String,
    bot_token: SecretString,
    client: Client,
}

impl TelegramBotClient {
    pub fn new(bot_token: SecretString) -> Result<Self> {
        Self::with_base_url("https://api.telegram.org", bot_token)
    }

    pub fn with_base_url(base_url: impl Into<String>, bot_token: SecretString) -> Result<Self> {
        let client = Client::builder().timeout(Duration::from_secs(40)).build()?;
        Ok(Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            bot_token,
            client,
        })
    }

    pub fn bot_token(&self) -> &SecretString {
        &self.bot_token
    }

    pub async fn send_message(&self, chat_id: &str, text: &str) -> Result<usize> {
        let chunks = chunk_text_preserving_paragraphs(text, 3900);
        let url = format!(
            "{}/bot{}/sendMessage",
            self.base_url,
            self.bot_token.expose()
        );
        for chunk in &chunks {
            let resp = self
                .client
                .post(&url)
                .json(&json!({
                    "chat_id": chat_id,
                    "text": chunk,
                    "disable_web_page_preview": false,
                }))
                .send()
                .await?;
            if !resp.status().is_success() {
                let status = resp.status();
                let detail = resp.text().await.unwrap_or_default();
                return Err(NovaError::Channel {
                    channel: "telegram".to_string(),
                    message: format!(
                        "sendMessage HTTP {status}: {}",
                        detail.chars().take(240).collect::<String>()
                    ),
                });
            }
        }
        Ok(chunks.len())
    }

    pub async fn get_updates(
        &self,
        offset: i64,
        timeout_secs: u64,
    ) -> Result<Vec<TelegramInboundUpdate>> {
        let url = format!(
            "{}/bot{}/getUpdates",
            self.base_url,
            self.bot_token.expose()
        );
        let resp = self
            .client
            .post(&url)
            .json(&json!({
                "offset": offset,
                "timeout": timeout_secs,
                "allowed_updates": ["message"]
            }))
            .send()
            .await?;
        let body: Value = resp.json().await?;
        let mut updates = Vec::new();
        if let Some(arr) = body.get("result").and_then(Value::as_array) {
            for u in arr {
                let update_id = u.get("update_id").and_then(Value::as_i64).unwrap_or(0);
                let Some(msg) = u.get("message") else {
                    continue;
                };
                let chat_id = msg
                    .get("chat")
                    .and_then(|c| c.get("id"))
                    .and_then(Value::as_i64)
                    .map(|id| id.to_string())
                    .unwrap_or_default();
                let text = msg
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let username = msg
                    .get("from")
                    .and_then(|f| f.get("username"))
                    .and_then(Value::as_str)
                    .map(ToString::to_string);
                if !chat_id.is_empty() && !text.is_empty() {
                    updates.push(TelegramInboundUpdate {
                        update_id,
                        chat_id,
                        text,
                        username,
                    });
                }
            }
        }
        Ok(updates)
    }
}

/// Verifies Telegram Mini App `window.Telegram.WebApp.initData` using HMAC-SHA256
/// per Telegram official WebApps specification (`HMAC_SHA256("WebAppData", bot_token)`).
pub fn verify_telegram_mini_app_init_data(
    init_data: &str,
    bot_token: &str,
) -> Result<BTreeMap<String, String>> {
    let mut pairs: BTreeMap<String, String> = BTreeMap::new();
    let mut received_hash = String::new();
    for (k, v) in url::form_urlencoded::parse(init_data.as_bytes()) {
        if k == "hash" {
            received_hash = v.into_owned();
        } else {
            pairs.insert(k.into_owned(), v.into_owned());
        }
    }
    if received_hash.is_empty() {
        return Err(NovaError::Channel {
            channel: "telegram_mini_app".to_string(),
            message: "missing hash in initData".to_string(),
        });
    }
    let data_check_string = pairs
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n");

    let mut secret_mac = HmacSha256::new_from_slice(b"WebAppData")
        .map_err(|e| NovaError::Validation(e.to_string()))?;
    secret_mac.update(bot_token.as_bytes());
    let secret_key = secret_mac.finalize().into_bytes();

    let mut check_mac = HmacSha256::new_from_slice(&secret_key)
        .map_err(|e| NovaError::Validation(e.to_string()))?;
    check_mac.update(data_check_string.as_bytes());
    let expected_hex = hex::encode(check_mac.finalize().into_bytes());

    if expected_hex.eq_ignore_ascii_case(&received_hash) {
        Ok(pairs)
    } else {
        Err(NovaError::Channel {
            channel: "telegram_mini_app".to_string(),
            message: "invalid Telegram Mini App HMAC signature".to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_valid_telegram_mini_app_hmac_and_rejects_tampered() {
        let token = "123456:ABC-TEST-TOKEN";
        let mut secret = HmacSha256::new_from_slice(b"WebAppData").unwrap();
        secret.update(token.as_bytes());
        let key = secret.finalize().into_bytes();

        let data_check = "auth_date=1765500000\nquery_id=AAHdF6IQ\nuser={\"id\":42}";
        let mut mac = HmacSha256::new_from_slice(&key).unwrap();
        mac.update(data_check.as_bytes());
        let hash = hex::encode(mac.finalize().into_bytes());

        let init_data =
            format!("query_id=AAHdF6IQ&user=%7B%22id%22%3A42%7D&auth_date=1765500000&hash={hash}");
        let parsed = verify_telegram_mini_app_init_data(&init_data, token).unwrap();
        assert_eq!(parsed["auth_date"], "1765500000");

        let tampered = init_data.replace("42", "99");
        assert!(verify_telegram_mini_app_init_data(&tampered, token).is_err());
    }
}
