use std::sync::Arc;

use nova_core::Result;
use nova_core::config::MemoryConfig;
use serde_json::{Value, json};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader};

use crate::embedding::EmbeddingProvider;
use crate::recall::{RecallEngine, RecallQuery};
use crate::store::{MemoryStore, Visibility};

/// Strictly read-only local JSON-RPC 2.0 MCP handler exposing ONLY `visibility = "shared"`
/// memory assets so external coding agents (Claude Code / Codex / Cursor) can share engineering
/// knowledge without mutating Nova's vault or ever accessing private life/health memories.
pub struct SharedMemoryMcpHandler {
    store: MemoryStore,
    recall: RecallEngine,
}

impl SharedMemoryMcpHandler {
    pub fn new(
        store: MemoryStore,
        embedding: Arc<dyn EmbeddingProvider>,
        cfg: MemoryConfig,
    ) -> Self {
        let recall = RecallEngine::new(store.clone(), embedding, cfg);
        Self { store, recall }
    }

    /// Runs the JSON-RPC 2.0 newline-delimited stdio MCP server until stdin EOF.
    pub async fn serve_stdio(&self) -> Result<()> {
        let stdin = BufReader::new(tokio::io::stdin());
        let stdout = tokio::io::stdout();
        self.serve_reader_writer(stdin, stdout).await
    }

    /// Serves newline-delimited JSON-RPC 2.0 MCP frames over arbitrary async streams.
    /// Notifications (no `id` or `notifications/*`) intentionally emit no response per MCP spec.
    pub async fn serve_reader_writer<R, W>(&self, mut reader: R, mut writer: W) -> Result<()>
    where
        R: AsyncBufRead + Unpin,
        W: AsyncWrite + Unpin,
    {
        let mut line = String::new();
        loop {
            line.clear();
            let bytes = reader.read_line(&mut line).await?;
            if bytes == 0 {
                break;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let response = match serde_json::from_str::<Value>(trimmed) {
                Ok(req) => self.handle_jsonrpc_message(&req).await?,
                Err(err) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("parse error: {err}") }
                })),
            };
            if let Some(resp) = response {
                let encoded = serde_json::to_string(&resp)?;
                writer.write_all(encoded.as_bytes()).await?;
                writer.write_all(b"\n").await?;
                writer.flush().await?;
            }
        }
        Ok(())
    }

    /// Handles a JSON-RPC 2.0 request or notification; returns `None` for notifications.
    pub async fn handle_jsonrpc_message(&self, req: &Value) -> Result<Option<Value>> {
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        if req.get("id").is_none() || method.starts_with("notifications/") {
            return Ok(None);
        }
        self.handle_jsonrpc(req).await.map(Some)
    }

    pub async fn handle_jsonrpc(&self, req: &Value) -> Result<Value> {
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

        let result = match method {
            "initialize" => json!({
                "protocolVersion": "2024-11-05",
                "serverInfo": {
                    "name": "nova-memory-shared",
                    "version": env!("CARGO_PKG_VERSION")
                },
                "capabilities": { "tools": {} }
            }),
            "ping" => json!({}),
            "tools/list" => json!({
                "tools": [
                    {
                        "name": "memory_search_shared",
                        "description": "Read-only search over Nova memory assets marked visibility=shared (private personal records are strictly excluded at the SQL query boundary).",
                        "inputSchema": {
                            "type": "object",
                            "properties": { "query": { "type": "string" } },
                            "required": ["query"]
                        }
                    },
                    {
                        "name": "memory_list_shared_scenes",
                        "description": "Read-only listing of L2 Living Scenes marked visibility=shared.",
                        "inputSchema": { "type": "object", "properties": {} }
                    }
                ]
            }),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                self.dispatch_tool(name, &args).await?
            }
            other => {
                return Ok(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": { "code": -32601, "message": format!("method not found: {other}") }
                }));
            }
        };

        Ok(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": result
        }))
    }

    async fn dispatch_tool(&self, name: &str, args: &Value) -> Result<Value> {
        match name {
            "memory_search_shared" => {
                let query_text = args.get("query").and_then(Value::as_str).unwrap_or("");
                let mut q = RecallQuery::new(query_text);
                q.visibility_filter = Some(Visibility::Shared);
                let out = self.recall.recall(&q).await?;
                Ok(json!({
                    "content": [{ "type": "text", "text": out.context_block }],
                    "meta": {
                        "hits": out.hits.len(),
                        "acl": "shared_only",
                        "mode": "read_only"
                    }
                }))
            }
            "memory_list_shared_scenes" => {
                let scenes = self.store.list_scenes(Some(Visibility::Shared))?;
                Ok(json!({
                    "content": [{ "type": "text", "text": serde_json::to_string_pretty(&scenes)? }],
                    "meta": {
                        "count": scenes.len(),
                        "acl": "shared_only",
                        "mode": "read_only"
                    }
                }))
            }
            other => Ok(json!({
                "isError": true,
                "content": [{
                    "type": "text",
                    "text": format!("read-only shared memory MCP server: unknown or disallowed tool '{other}'")
                }]
            })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embedding::NoopEmbeddingProvider;
    use crate::store::{AtomKind, NewAtomInput};

    #[tokio::test]
    async fn shared_mcp_acl_strictly_blocks_private_health_memories_and_enforces_readonly() {
        let store = MemoryStore::open_in_memory().unwrap();
        store
            .retain_atom(NewAtomInput {
                id: Some("priv_health".to_string()),
                kind: AtomKind::Constraint,
                subject: "个人健康隐私".to_string(),
                content: "花生与坚果重度过敏私密记录".to_string(),
                tags: vec!["健康".to_string(), "隐私".to_string()],
                confidence: 1.0,
                decay_exempt: true,
                visibility: Visibility::Private,
                valid_from: None,
                valid_to: None,
                supersedes_id: None,
                supersede_reason: None,
                provenance: json!({}),
            })
            .unwrap();
        store
            .retain_atom(NewAtomInput {
                id: Some("shared_eng".to_string()),
                kind: AtomKind::Fact,
                subject: "Rust 工程约定".to_string(),
                content: "Nova 使用 rusqlite bundled 与 sqlite-vec 静态编译。".to_string(),
                tags: vec!["Rust".to_string(), "架构".to_string()],
                confidence: 1.0,
                decay_exempt: false,
                visibility: Visibility::Shared,
                valid_from: None,
                valid_to: None,
                supersedes_id: None,
                supersede_reason: None,
                provenance: json!({}),
            })
            .unwrap();
        store
            .upsert_scene(
                "nova://scenes/shared-backend",
                "Shared Backend Rules",
                "Shared engineering scene",
                "Overview",
                &["shared_eng".to_string()],
                &["rust".to_string()],
                Visibility::Shared,
            )
            .unwrap();
        store
            .upsert_scene(
                "nova://scenes/private-health",
                "Private Health",
                "Private medical notes",
                "Private overview",
                &["priv_health".to_string()],
                &["过敏".to_string()],
                Visibility::Private,
            )
            .unwrap();

        let mcp = SharedMemoryMcpHandler::new(
            store.clone(),
            Arc::new(NoopEmbeddingProvider),
            MemoryConfig::default(),
        );

        // Verify tools/list strictly exposes only read-only tools
        let list_resp = mcp
            .handle_jsonrpc(&json!({
                "jsonrpc": "2.0",
                "id": 0,
                "method": "tools/list"
            }))
            .await
            .unwrap();
        let tools = list_resp["result"]["tools"].as_array().unwrap();
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        assert_eq!(
            names,
            vec!["memory_search_shared", "memory_list_shared_scenes"]
        );

        // Verify write attempts are rejected without mutating the store
        let before_count = store.stats().unwrap().atoms_active;
        let write_resp = mcp
            .handle_jsonrpc(&json!({
                "jsonrpc": "2.0",
                "id": 99,
                "method": "tools/call",
                "params": {
                    "name": "memory_remember_shared",
                    "arguments": { "subject": "Injected", "content": "Should fail" }
                }
            }))
            .await
            .unwrap();
        assert_eq!(write_resp["result"]["isError"], Value::Bool(true));
        assert_eq!(store.stats().unwrap().atoms_active, before_count);

        let priv_resp = mcp
            .handle_jsonrpc(&json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": { "name": "memory_search_shared", "arguments": { "query": "花生过敏" } }
            }))
            .await
            .unwrap();
        let priv_text = priv_resp["result"]["content"][0]["text"].as_str().unwrap();
        assert!(!priv_text.contains("花生"));

        let shared_resp = mcp
            .handle_jsonrpc(&json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": { "name": "memory_search_shared", "arguments": { "query": "sqlite-vec 架构" } }
            }))
            .await
            .unwrap();
        let shared_text = shared_resp["result"]["content"][0]["text"]
            .as_str()
            .unwrap();
        assert!(shared_text.contains("sqlite-vec"));

        // Verify stdio framing handles initialize, notifications (no reply), ping, and scenes list
        let input = concat!(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n",
            "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"memory_list_shared_scenes\",\"arguments\":{}}}\n"
        );
        let mut out_buf: Vec<u8> = Vec::new();
        mcp.serve_reader_writer(BufReader::new(input.as_bytes()), &mut out_buf)
            .await
            .unwrap();
        let lines: Vec<&str> = std::str::from_utf8(&out_buf).unwrap().lines().collect();
        assert_eq!(lines.len(), 3, "notifications must not produce responses");
        let init_msg: Value = serde_json::from_str(lines[0]).unwrap();
        assert_eq!(init_msg["id"], 1);
        assert_eq!(
            init_msg["result"]["serverInfo"]["name"],
            "nova-memory-shared"
        );
        let scenes_msg: Value = serde_json::from_str(lines[2]).unwrap();
        let scenes_text = scenes_msg["result"]["content"][0]["text"].as_str().unwrap();
        assert!(scenes_text.contains("shared-backend"));
        assert!(!scenes_text.contains("private-health"));
    }
}
