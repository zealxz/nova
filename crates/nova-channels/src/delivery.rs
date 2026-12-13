use chrono::Utc;
use nova_core::Result;
use nova_memory::MemoryStore;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::telegram::TelegramBotClient;
use crate::weixin::{WeixinIlinkClient, WeixinSendResult};

pub const DELIVERY_SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS archived_articles (
    id TEXT PRIMARY KEY,
    category TEXT NOT NULL,
    title TEXT NOT NULL,
    summary TEXT NOT NULL,
    markdown_body TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS weixin_channel_state (
    user_id TEXT PRIMARY KEY,
    context_token TEXT,
    sync_buf TEXT NOT NULL DEFAULT '',
    token_updated_at TEXT
);

CREATE TABLE IF NOT EXISTS pending_weixin_digests (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id TEXT NOT NULL,
    title TEXT NOT NULL,
    summary TEXT NOT NULL,
    article_id TEXT,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','flushed')),
    created_at TEXT NOT NULL,
    flushed_at TEXT
);

CREATE TABLE IF NOT EXISTS delivery_outbox (
    id TEXT PRIMARY KEY,
    category TEXT NOT NULL,
    title TEXT NOT NULL,
    primary_channel TEXT NOT NULL,
    final_channel TEXT NOT NULL,
    status TEXT NOT NULL,
    article_id TEXT,
    detail TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_articles_created ON archived_articles(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_pending_wx ON pending_weixin_digests(user_id, status);
"#;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchivedArticle {
    pub id: String,
    pub category: String,
    pub title: String,
    pub summary: String,
    pub markdown_body: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingWeixinDigest {
    pub id: i64,
    pub user_id: String,
    pub title: String,
    pub summary: String,
    pub article_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeliveryPayload {
    pub category: String,
    pub title: String,
    pub body: String,
    pub force_archive_pwa: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum DeliveryOutcome {
    DeliveredWeChat {
        article_id: Option<String>,
        chunks: usize,
    },
    FallbackTelegramAndQueuedDigest {
        article_id: Option<String>,
        telegram_chunks: usize,
        reason: String,
    },
    ArchivedPwaOnly {
        article_id: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeliveryStatusSnapshot {
    pub pending_weixin_digests: Vec<PendingWeixinDigest>,
    pub recent_outbox: Vec<serde_json::Value>,
    pub articles_count: i64,
}

/// First-class Rust DeliveryRouter State Machine:
/// 1. Long-form content archives to Nova Studio PWA with a private deep link.
/// 2. Attempts WeChat iLink delivery with active `context_token`.
/// 3. On stale/missing `context_token`, falls back instantaneously to Telegram and queues a compact digest.
/// 4. On next inbound WeChat message refreshing `context_token`, atomically flushes at most ONE compact summary.
#[derive(Clone)]
pub struct DeliveryRouter {
    store: MemoryStore,
    public_pwa_url: String,
    long_form_threshold_chars: usize,
    weixin_chunk_max_chars: usize,
    weixin_target_user: Option<String>,
    telegram_chat_id: Option<String>,
    weixin: Option<WeixinIlinkClient>,
    telegram: Option<TelegramBotClient>,
}

impl DeliveryRouter {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        store: MemoryStore,
        public_pwa_url: impl Into<String>,
        long_form_threshold_chars: usize,
        weixin_chunk_max_chars: usize,
        weixin_target_user: Option<String>,
        telegram_chat_id: Option<String>,
        weixin: Option<WeixinIlinkClient>,
        telegram: Option<TelegramBotClient>,
    ) -> Result<Self> {
        store.with_conn(init_delivery_schema)?;
        Ok(Self {
            store,
            public_pwa_url: public_pwa_url.into().trim_end_matches('/').to_string(),
            long_form_threshold_chars: long_form_threshold_chars.max(400),
            weixin_chunk_max_chars: weixin_chunk_max_chars.max(200),
            weixin_target_user,
            telegram_chat_id,
            weixin,
            telegram,
        })
    }

    pub fn archive_article(
        &self,
        category: &str,
        title: &str,
        body: &str,
    ) -> Result<ArchivedArticle> {
        let id = format!("art_{}", &uuid::Uuid::new_v4().simple().to_string()[..10]);
        let mut summary_lines = Vec::new();
        let mut in_fence = false;
        for line in body.lines() {
            let t = line.trim();
            if t.starts_with("```") {
                in_fence = !in_fence;
                continue;
            }
            if in_fence || t.is_empty() || t.starts_with('#') {
                continue;
            }
            summary_lines.push(t.trim_start_matches('>').trim_start_matches("- ").trim());
            if summary_lines.len() >= 2 {
                break;
            }
        }
        let summary: String = summary_lines.join(" ").chars().take(200).collect();
        let created_at = Utc::now().to_rfc3339();
        let art = ArchivedArticle {
            id: id.clone(),
            category: category.to_string(),
            title: title.to_string(),
            summary: summary.clone(),
            markdown_body: body.to_string(),
            created_at: created_at.clone(),
        };
        self.store.with_conn(|conn| {
            conn.execute(
                "INSERT INTO archived_articles(id, category, title, summary, markdown_body, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, category, title, summary, body, created_at],
            )?;
            Ok(())
        })?;
        Ok(art)
    }

    pub fn list_articles(&self, limit: usize) -> Result<Vec<ArchivedArticle>> {
        self.store.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, category, title, summary, markdown_body, created_at
                 FROM archived_articles ORDER BY created_at DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![limit as i64], |r| {
                Ok(ArchivedArticle {
                    id: r.get(0)?,
                    category: r.get(1)?,
                    title: r.get(2)?,
                    summary: r.get(3)?,
                    markdown_body: r.get(4)?,
                    created_at: r.get(5)?,
                })
            })?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })
    }

    pub fn get_article(&self, id: &str) -> Result<Option<ArchivedArticle>> {
        self.store.with_conn(|conn| {
            conn.query_row(
                "SELECT id, category, title, summary, markdown_body, created_at
                 FROM archived_articles WHERE id = ?1",
                params![id],
                |r| {
                    Ok(ArchivedArticle {
                        id: r.get(0)?,
                        category: r.get(1)?,
                        title: r.get(2)?,
                        summary: r.get(3)?,
                        markdown_body: r.get(4)?,
                        created_at: r.get(5)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
        })
    }

    pub fn update_weixin_context_token(&self, user_id: &str, token: &str) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        self.store.with_conn(|conn| {
            conn.execute(
                "INSERT INTO weixin_channel_state(user_id, context_token, token_updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(user_id) DO UPDATE SET
                    context_token = excluded.context_token,
                    token_updated_at = excluded.token_updated_at",
                params![user_id, token, now],
            )?;
            Ok(())
        })
    }

    pub fn get_weixin_context_token(&self, user_id: &str) -> Result<Option<String>> {
        self.store.with_conn(|conn| {
            conn.query_row(
                "SELECT context_token FROM weixin_channel_state WHERE user_id = ?1",
                params![user_id],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional()
            .map(Option::flatten)
            .map_err(Into::into)
        })
    }

    pub async fn deliver(&self, payload: &DeliveryPayload) -> Result<DeliveryOutcome> {
        let needs_archive = payload.force_archive_pwa
            || payload.body.chars().count() > self.long_form_threshold_chars;

        let article = if needs_archive {
            Some(self.archive_article(&payload.category, &payload.title, &payload.body)?)
        } else {
            None
        };

        let weixin_text = if let Some(art) = &article {
            format!(
                "[{}] {}\n\n{}\n\nRead full article: {}/#article/{}",
                art.category, art.title, art.summary, self.public_pwa_url, art.id
            )
        } else {
            format!(
                "[{}] {}\n\n{}",
                payload.category, payload.title, payload.body
            )
        };

        // Step 1: Attempt primary WeChat iLink delivery when configured
        if let (Some(wx), Some(target_user)) = (&self.weixin, &self.weixin_target_user) {
            let ctx_token = self.get_weixin_context_token(target_user)?;
            match wx
                .send_text(
                    target_user,
                    ctx_token.as_deref(),
                    &weixin_text,
                    self.weixin_chunk_max_chars,
                )
                .await
            {
                Ok(WeixinSendResult::Delivered { chunks }) => {
                    self.record_outbox(
                        &payload.category,
                        &payload.title,
                        "weixin",
                        "weixin",
                        "delivered",
                        article.as_ref().map(|a| a.id.as_str()),
                        "ok",
                    )?;
                    return Ok(DeliveryOutcome::DeliveredWeChat {
                        article_id: article.map(|a| a.id),
                        chunks,
                    });
                }
                Ok(WeixinSendResult::StaleContextToken { detail }) => {
                    // Instant fallback to Telegram + enqueue compact WeChat pending digest
                    return self
                        .fallback_to_telegram_and_queue(
                            payload,
                            target_user,
                            article.as_ref(),
                            &detail,
                        )
                        .await;
                }
                Err(err) => {
                    return self
                        .fallback_to_telegram_and_queue(
                            payload,
                            target_user,
                            article.as_ref(),
                            &err.to_string(),
                        )
                        .await;
                }
            }
        }

        // Step 2: If WeChat not enabled but Telegram is enabled, deliver directly to Telegram
        if let (Some(tg), Some(chat_id)) = (&self.telegram, &self.telegram_chat_id) {
            let tg_text = if let Some(art) = &article {
                format!(
                    "[{}] {}\n\n{}\n\nFull article: {}/#article/{}",
                    art.category, art.title, payload.body, self.public_pwa_url, art.id
                )
            } else {
                weixin_text
            };
            let chunks = tg.send_message(chat_id, &tg_text).await?;
            self.record_outbox(
                &payload.category,
                &payload.title,
                "telegram",
                "telegram",
                "delivered",
                article.as_ref().map(|a| a.id.as_str()),
                "direct_telegram",
            )?;
            return Ok(DeliveryOutcome::FallbackTelegramAndQueuedDigest {
                article_id: article.map(|a| a.id),
                telegram_chunks: chunks,
                reason: "weixin_disabled_direct_telegram".to_string(),
            });
        }

        // Step 3: Archive to Nova Studio PWA even when no external IM channel is enabled
        let art = match article {
            Some(a) => a,
            None => self.archive_article(&payload.category, &payload.title, &payload.body)?,
        };
        self.record_outbox(
            &payload.category,
            &payload.title,
            "web_studio",
            "web_studio",
            "archived",
            Some(&art.id),
            "pwa_only",
        )?;
        Ok(DeliveryOutcome::ArchivedPwaOnly { article_id: art.id })
    }

    async fn fallback_to_telegram_and_queue(
        &self,
        payload: &DeliveryPayload,
        wx_user: &str,
        article: Option<&ArchivedArticle>,
        reason: &str,
    ) -> Result<DeliveryOutcome> {
        let mut tg_chunks = 0usize;
        if let (Some(tg), Some(chat_id)) = (&self.telegram, &self.telegram_chat_id) {
            let tg_body = if let Some(art) = article {
                format!(
                    "[WeChat Offline Fallback · {}] {}\n\n{}\n\nFull article: {}/#article/{}",
                    art.category, art.title, payload.body, self.public_pwa_url, art.id
                )
            } else {
                format!(
                    "[WeChat Offline Fallback · {}] {}\n\n{}",
                    payload.category, payload.title, payload.body
                )
            };
            tg_chunks = tg.send_message(chat_id, &tg_body).await?;
        }

        let compact_summary: String = article
            .map(|a| a.summary.clone())
            .unwrap_or_else(|| payload.body.chars().take(120).collect());
        let now = Utc::now().to_rfc3339();
        self.store.with_conn(|conn| {
            conn.execute(
                "INSERT INTO pending_weixin_digests(user_id, title, summary, article_id, status, created_at)
                 VALUES (?1, ?2, ?3, ?4, 'pending', ?5)",
                params![
                    wx_user,
                    payload.title,
                    compact_summary,
                    article.map(|a| a.id.as_str()),
                    now
                ],
            )?;
            Ok(())
        })?;

        self.record_outbox(
            &payload.category,
            &payload.title,
            "weixin",
            "telegram",
            "fallback_delivered",
            article.map(|a| a.id.as_str()),
            reason,
        )?;

        Ok(DeliveryOutcome::FallbackTelegramAndQueuedDigest {
            article_id: article.map(|a| a.id.clone()),
            telegram_chunks: tg_chunks,
            reason: reason.to_string(),
        })
    }

    /// Called immediately when an inbound WeChat message refreshes `context_token`.
    /// Atomically composes and sends AT MOST ONE compact digest (<= 3 items, <= 360 chars)
    /// and marks queued digests flushed only after send confirmation.
    pub async fn on_weixin_inbound_token_refreshed(
        &self,
        user_id: &str,
        fresh_token: &str,
    ) -> Result<usize> {
        self.update_weixin_context_token(user_id, fresh_token)?;
        let Some(wx) = &self.weixin else {
            return Ok(0);
        };
        let pending = self.list_pending_digests(user_id)?;
        if pending.is_empty() {
            return Ok(0);
        }

        let mut lines =
            vec!["While you were offline, these updates were routed to Telegram:".to_string()];
        for item in pending.iter().take(3) {
            let link = item
                .article_id
                .as_deref()
                .map(|id| format!(" ({}/#article/{id})", self.public_pwa_url))
                .unwrap_or_default();
            let short: String = item.summary.chars().take(64).collect();
            lines.push(format!("• {}: {short}{link}", item.title));
        }
        if pending.len() > 3 {
            lines.push(format!(
                "...{} more archived in Nova Studio",
                pending.len() - 3
            ));
        }
        let digest_text: String = lines.join("\n").chars().take(360).collect();

        if let WeixinSendResult::Delivered { .. } = wx
            .send_text(
                user_id,
                Some(fresh_token),
                &digest_text,
                self.weixin_chunk_max_chars,
            )
            .await?
        {
            let now = Utc::now().to_rfc3339();
            let ids: Vec<i64> = pending.iter().map(|p| p.id).collect();
            self.store.with_conn(|conn| {
                for id in &ids {
                    conn.execute(
                        "UPDATE pending_weixin_digests SET status = 'flushed', flushed_at = ?1 WHERE id = ?2",
                        params![now, id],
                    )?;
                }
                Ok(())
            })?;
            return Ok(ids.len());
        }
        Ok(0)
    }

    pub fn list_pending_digests(&self, user_id: &str) -> Result<Vec<PendingWeixinDigest>> {
        self.store.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, user_id, title, summary, article_id, created_at
                 FROM pending_weixin_digests
                 WHERE user_id = ?1 AND status = 'pending'
                 ORDER BY id ASC",
            )?;
            let rows = stmt.query_map(params![user_id], |r| {
                Ok(PendingWeixinDigest {
                    id: r.get(0)?,
                    user_id: r.get(1)?,
                    title: r.get(2)?,
                    summary: r.get(3)?,
                    article_id: r.get(4)?,
                    created_at: r.get(5)?,
                })
            })?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })
    }

    pub fn status_snapshot(&self) -> Result<DeliveryStatusSnapshot> {
        self.store.with_conn(|conn| {
            let mut p_stmt = conn.prepare(
                "SELECT id, user_id, title, summary, article_id, created_at
                 FROM pending_weixin_digests WHERE status = 'pending' ORDER BY id ASC LIMIT 20",
            )?;
            let pending_weixin_digests: Vec<PendingWeixinDigest> = p_stmt
                .query_map([], |r| {
                    Ok(PendingWeixinDigest {
                        id: r.get(0)?,
                        user_id: r.get(1)?,
                        title: r.get(2)?,
                        summary: r.get(3)?,
                        article_id: r.get(4)?,
                        created_at: r.get(5)?,
                    })
                })?
                .flatten()
                .collect();

            let mut o_stmt = conn.prepare(
                "SELECT id, category, title, primary_channel, final_channel, status, article_id, detail, created_at
                 FROM delivery_outbox ORDER BY created_at DESC LIMIT 25",
            )?;
            let recent_outbox: Vec<serde_json::Value> = o_stmt
                .query_map([], |r| {
                    Ok(serde_json::json!({
                        "id": r.get::<_, String>(0)?,
                        "category": r.get::<_, String>(1)?,
                        "title": r.get::<_, String>(2)?,
                        "primary_channel": r.get::<_, String>(3)?,
                        "final_channel": r.get::<_, String>(4)?,
                        "status": r.get::<_, String>(5)?,
                        "article_id": r.get::<_, Option<String>>(6)?,
                        "detail": r.get::<_, Option<String>>(7)?,
                        "created_at": r.get::<_, String>(8)?,
                    }))
                })?
                .flatten()
                .collect();

            let articles_count: i64 =
                conn.query_row("SELECT COUNT(*) FROM archived_articles", [], |r| r.get(0))?;

            Ok(DeliveryStatusSnapshot {
                pending_weixin_digests,
                recent_outbox,
                articles_count,
            })
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn record_outbox(
        &self,
        category: &str,
        title: &str,
        primary_channel: &str,
        final_channel: &str,
        status: &str,
        article_id: Option<&str>,
        detail: &str,
    ) -> Result<()> {
        let id = format!("dlv_{}", &uuid::Uuid::new_v4().simple().to_string()[..10]);
        let now = Utc::now().to_rfc3339();
        self.store.with_conn(|conn| {
            conn.execute(
                "INSERT INTO delivery_outbox(id, category, title, primary_channel, final_channel, status, article_id, detail, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![id, category, title, primary_channel, final_channel, status, article_id, detail, now],
            )?;
            Ok(())
        })
    }
}

pub fn init_delivery_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(DELIVERY_SCHEMA_SQL)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, extract::State, routing::post};
    use nova_core::SecretString;
    use std::sync::{Arc, Mutex};

    #[tokio::test]
    async fn stale_weixin_token_falls_back_to_telegram_then_flushes_compact_digest_on_refresh() {
        type ChannelLogs = (Arc<Mutex<Vec<String>>>, Arc<Mutex<Vec<String>>>);

        let wx_sent: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let tg_sent: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

        let wx_state = Arc::clone(&wx_sent);
        let tg_state = Arc::clone(&tg_sent);

        let app = Router::new()
            .route(
                "/ilink/bot/sendmessage",
                post(
                    |State((wx_log, _tg_log)): State<ChannelLogs>,
                     Json(body): Json<serde_json::Value>| async move {
                        let tok = body["msg"]["context_token"].as_str().unwrap_or("");
                        if tok == "expired-token" {
                            Json(serde_json::json!({"ret": -14, "errmsg": "session expired"}))
                        } else {
                            let text = body["msg"]["item_list"][0]["text_item"]["text"]
                                .as_str()
                                .unwrap_or("")
                                .to_string();
                            wx_log.lock().unwrap().push(text);
                            Json(serde_json::json!({"ret": 0}))
                        }
                    },
                ),
            )
            .route(
                "/bottest-token/sendMessage",
                post(
                    |State((_wx_log, tg_log)): State<ChannelLogs>,
                     Json(body): Json<serde_json::Value>| async move {
                        tg_log
                            .lock()
                            .unwrap()
                            .push(body["text"].as_str().unwrap_or("").to_string());
                        Json(serde_json::json!({"ok": true}))
                    },
                ),
            )
            .with_state((wx_state, tg_state));

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let store = MemoryStore::open_in_memory().unwrap();
        let wx = WeixinIlinkClient::new(format!("http://{addr}"), "bot-bearer", "acc1").unwrap();
        let tg = TelegramBotClient::with_base_url(
            format!("http://{addr}"),
            SecretString::new("test-token"),
        )
        .unwrap();

        let router = DeliveryRouter::new(
            store,
            "https://example.invalid/hub",
            1800,
            1400,
            Some("wx_user_1".to_string()),
            Some("tg_chat_1".to_string()),
            Some(wx),
            Some(tg),
        )
        .unwrap();

        router
            .update_weixin_context_token("wx_user_1", "expired-token")
            .unwrap();

        let outcome = router
            .deliver(&DeliveryPayload {
                category: "fable".to_string(),
                title: "每日寓言：玻璃钟摆".to_string(),
                body: "一篇新的思维模型短寓言正文。".to_string(),
                force_archive_pwa: true,
            })
            .await
            .unwrap();

        assert!(matches!(
            outcome,
            DeliveryOutcome::FallbackTelegramAndQueuedDigest {
                telegram_chunks: 1,
                ..
            }
        ));
        assert_eq!(tg_sent.lock().unwrap().len(), 1);
        assert!(tg_sent.lock().unwrap()[0].contains("玻璃钟摆"));
        assert_eq!(router.list_pending_digests("wx_user_1").unwrap().len(), 1);

        // User sends a fresh WeChat message -> refreshes context_token -> atomic compact digest flushes once
        let flushed = router
            .on_weixin_inbound_token_refreshed("wx_user_1", "fresh-token-123")
            .await
            .unwrap();
        assert_eq!(flushed, 1);
        assert_eq!(wx_sent.lock().unwrap().len(), 1);
        assert!(wx_sent.lock().unwrap()[0].contains("玻璃钟摆"));
        assert!(router.list_pending_digests("wx_user_1").unwrap().is_empty());

        // Second refresh sends zero duplicates
        let flushed_again = router
            .on_weixin_inbound_token_refreshed("wx_user_1", "fresh-token-456")
            .await
            .unwrap();
        assert_eq!(flushed_again, 0);
        assert_eq!(wx_sent.lock().unwrap().len(), 1);
    }
}
