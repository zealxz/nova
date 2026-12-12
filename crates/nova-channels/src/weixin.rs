use aes::Aes128;
use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit, generic_array::GenericArray};
use nova_core::{NovaError, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;

/// WeChat iLink Bot protocol client (HTTP JSON long-polling `getupdates`, `context_token` replies,
/// AES-128-ECB CDN media cipher, and safe paragraph chunking).
#[derive(Clone)]
pub struct WeixinIlinkClient {
    base_url: String,
    token: String,
    account_id: String,
    client: Client,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeixinInboundMessage {
    pub from_user_id: String,
    pub text: String,
    pub context_token: Option<String>,
    pub msg_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WeixinSendResult {
    Delivered { chunks: usize },
    StaleContextToken { detail: String },
}

impl WeixinIlinkClient {
    pub fn new(
        base_url: impl Into<String>,
        token: impl Into<String>,
        account_id: impl Into<String>,
    ) -> Result<Self> {
        let client = Client::builder().timeout(Duration::from_secs(45)).build()?;
        Ok(Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            token: token.into(),
            account_id: account_id.into(),
            client,
        })
    }

    pub fn account_id(&self) -> &str {
        &self.account_id
    }

    pub async fn get_updates(&self, sync_buf: &str) -> Result<(Vec<WeixinInboundMessage>, String)> {
        let url = format!("{}/ilink/bot/getupdates", self.base_url);
        let resp = self
            .client
            .post(&url)
            .bearer_auth(&self.token)
            .json(&json!({
                "get_updates_buf": sync_buf,
                "base_info": { "channel_version": "nova-0.1" }
            }))
            .send()
            .await?;
        let status = resp.status();
        let body: Value = resp.json().await.map_err(|e| NovaError::Channel {
            channel: "weixin".to_string(),
            message: format!("HTTP {status} JSON decode error: {e}"),
        })?;

        let new_buf = body
            .get("get_updates_buf")
            .and_then(Value::as_str)
            .unwrap_or(sync_buf)
            .to_string();

        let mut msgs = Vec::new();
        if let Some(arr) = body.get("msgs").and_then(Value::as_array) {
            for m in arr {
                let from_user_id = m
                    .get("from_user_id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let context_token = m
                    .get("context_token")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(ToString::to_string);
                let msg_id = m
                    .get("message_id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let text = extract_ilink_text(m);
                if !from_user_id.is_empty() && !text.is_empty() {
                    msgs.push(WeixinInboundMessage {
                        from_user_id,
                        text,
                        context_token,
                        msg_id,
                    });
                }
            }
        }
        Ok((msgs, new_buf))
    }

    pub async fn send_text(
        &self,
        to_user_id: &str,
        context_token: Option<&str>,
        text: &str,
        chunk_max_chars: usize,
    ) -> Result<WeixinSendResult> {
        let Some(ctx_token) = context_token.filter(|s| !s.trim().is_empty()) else {
            return Ok(WeixinSendResult::StaleContextToken {
                detail: "no active WeChat iLink context_token".to_string(),
            });
        };

        let chunks = chunk_text_preserving_paragraphs(text, chunk_max_chars.max(200));
        let url = format!("{}/ilink/bot/sendmessage", self.base_url);
        for chunk in &chunks {
            let payload = json!({
                "msg": {
                    "from_user_id": "",
                    "to_user_id": to_user_id,
                    "client_id": uuid::Uuid::new_v4().to_string(),
                    "message_type": 2,
                    "message_state": 2,
                    "context_token": ctx_token,
                    "item_list": [{
                        "type": 1,
                        "text_item": { "text": chunk }
                    }]
                }
            });
            let resp = self
                .client
                .post(&url)
                .bearer_auth(&self.token)
                .json(&payload)
                .send()
                .await?;
            let body: Value = resp.json().await.unwrap_or_else(|_| json!({}));
            if is_stale_ilink_response(&body) {
                let errmsg = body
                    .get("errmsg")
                    .and_then(Value::as_str)
                    .unwrap_or("context token expired")
                    .to_string();
                return Ok(WeixinSendResult::StaleContextToken { detail: errmsg });
            }
        }
        Ok(WeixinSendResult::Delivered {
            chunks: chunks.len(),
        })
    }
}

fn extract_ilink_text(msg: &Value) -> String {
    if let Some(items) = msg.get("item_list").and_then(Value::as_array) {
        let mut parts = Vec::new();
        for item in items {
            if let Some(t) = item
                .get("text_item")
                .and_then(|ti| ti.get("text"))
                .and_then(Value::as_str)
            {
                parts.push(t.to_string());
            }
        }
        if !parts.is_empty() {
            return parts.join("\n");
        }
    }
    msg.get("text")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

pub fn is_stale_ilink_response(body: &Value) -> bool {
    let ret = body.get("ret").and_then(Value::as_i64).unwrap_or(0);
    let errcode = body.get("errcode").and_then(Value::as_i64).unwrap_or(0);
    let errmsg = body
        .get("errmsg")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_lowercase();
    ret == -14
        || errcode == -14
        || errcode == 40001
        || errmsg.contains("session")
        || errmsg.contains("context")
        || errmsg.contains("expired")
}

/// AES-128-ECB + PKCS#7 padding used by WeChat iLink CDN media transfers.
pub fn aes128_ecb_encrypt(plaintext: &[u8], key: &[u8; 16]) -> Vec<u8> {
    let cipher = Aes128::new(GenericArray::from_slice(key));
    let pad_len = 16 - (plaintext.len() % 16);
    let mut buf = Vec::with_capacity(plaintext.len() + pad_len);
    buf.extend_from_slice(plaintext);
    buf.resize(plaintext.len() + pad_len, pad_len as u8);
    for block in buf.as_chunks_mut::<16>().0 {
        cipher.encrypt_block(GenericArray::from_mut_slice(block));
    }
    buf
}

pub fn aes128_ecb_decrypt(ciphertext: &[u8], key: &[u8; 16]) -> Result<Vec<u8>> {
    if ciphertext.is_empty() || !ciphertext.len().is_multiple_of(16) {
        return Err(NovaError::Channel {
            channel: "weixin".to_string(),
            message: "invalid AES-128-ECB ciphertext block length".to_string(),
        });
    }
    let cipher = Aes128::new(GenericArray::from_slice(key));
    let mut buf = ciphertext.to_vec();
    for block in buf.as_chunks_mut::<16>().0 {
        cipher.decrypt_block(GenericArray::from_mut_slice(block));
    }
    let pad = *buf.last().unwrap_or(&0) as usize;
    if pad == 0 || pad > 16 || pad > buf.len() {
        return Err(NovaError::Channel {
            channel: "weixin".to_string(),
            message: "invalid PKCS#7 padding".to_string(),
        });
    }
    buf.truncate(buf.len() - pad);
    Ok(buf)
}

pub fn chunk_text_preserving_paragraphs(text: &str, max_chars: usize) -> Vec<String> {
    if text.chars().count() <= max_chars {
        return vec![text.to_string()];
    }
    let mut out = Vec::new();
    let mut current = String::new();
    for para in text.split("\n\n") {
        let add_len = para.chars().count() + if current.is_empty() { 0 } else { 2 };
        if current.chars().count() + add_len <= max_chars {
            if !current.is_empty() {
                current.push_str("\n\n");
            }
            current.push_str(para);
        } else {
            if !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
            if para.chars().count() <= max_chars {
                current.push_str(para);
            } else {
                let mut buf = String::new();
                for ch in para.chars() {
                    buf.push(ch);
                    if buf.chars().count() >= max_chars {
                        out.push(std::mem::take(&mut buf));
                    }
                }
                if !buf.is_empty() {
                    current = buf;
                }
            }
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aes128_ecb_roundtrip_matches_ilink_cdn_spec() {
        let key = *b"0123456789abcdef";
        let plain = b"Nova WeChat iLink CDN media payload test!";
        let enc = aes128_ecb_encrypt(plain, &key);
        let dec = aes128_ecb_decrypt(&enc, &key).unwrap();
        assert_eq!(dec, plain);
    }

    #[test]
    fn paragraph_chunker_respects_max_chars() {
        let body = format!(
            "{}\n\n{}\n\n{}",
            "甲".repeat(120),
            "乙".repeat(120),
            "丙".repeat(120)
        );
        let chunks = chunk_text_preserving_paragraphs(&body, 200);
        assert_eq!(chunks.len(), 3);
        assert!(chunks.iter().all(|c| c.chars().count() <= 200));
    }
}
