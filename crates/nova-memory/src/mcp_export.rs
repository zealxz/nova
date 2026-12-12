use std::sync::Arc;

use nova_core::Result;
use nova_core::config::MemoryConfig;
use serde_json::{Value, json};

use crate::embedding::EmbeddingProvider;
use crate::recall::{RecallEngine, RecallQuery};
use crate::store::{AtomKind, MemoryStore, NewAtomInput, Visibility};

/// Optional local JSON-RPC 2.0 MCP handler exposing strictly `visibility = "shared"` memory assets
/// so external coding agents (Claude Code / Codex / Cursor) can share engineering knowledge
/// without ever accessing private life/health memories.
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

    pub async fn handle_jsonrpc(&self, req: &Value) -> Result<Value> {
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

        let result = match method {
            "initialize" => json!({
                "protocolVersion": "2024-11-05",
                "serverInfo": { "name": "nova-memory-shared", "version": "0.1.0" },
                "capabilities": { "tools": {} }
            }),
            "tools/list" => json!({
                "tools": [
                    {
                        "name": "memory_search_shared",
                        "description": "Search Nova memory assets marked visibility=shared (private personal records are strictly excluded).",
                        "inputSchema": {
                            "type": "object",
                            "properties": { "query": { "type": "string" } },
                            "required": ["query"]
                        }
                    },
                    {
                        "name": "memory_list_shared_scenes",
                        "description": "List L2 Living Scenes marked visibility=shared.",
                        "inputSchema": { "type": "object", "properties": {} }
                    },
                    {
                        "name": "memory_remember_shared",
                        "description": "Store a shared engineering fact or decision into Nova L1 memory.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "subject": { "type": "string" },
                                "content": { "type": "string" },
                                "tags": { "type": "array", "items": { "type": "string" } }
                            },
                            "required": ["subject", "content"]
                        }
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
                    "meta": { "hits": out.hits.len(), "acl": "shared_only" }
                }))
            }
            "memory_list_shared_scenes" => {
                let scenes = self.store.list_scenes(Some(Visibility::Shared))?;
                Ok(json!({
                    "content": [{ "type": "text", "text": serde_json::to_string_pretty(&scenes)? }]
                }))
            }
            "memory_remember_shared" => {
                let subject = args.get("subject").and_then(Value::as_str).unwrap_or("");
                let content = args.get("content").and_then(Value::as_str).unwrap_or("");
                let tags: Vec<String> = args
                    .get("tags")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(ToString::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                let outcome = self.store.retain_atom(NewAtomInput {
                    id: None,
                    kind: AtomKind::Fact,
                    subject: subject.to_string(),
                    content: content.to_string(),
                    tags,
                    confidence: 1.0,
                    decay_exempt: false,
                    visibility: Visibility::Shared,
                    valid_from: None,
                    valid_to: None,
                    supersedes_id: None,
                    supersede_reason: None,
                    provenance: json!({"source": "local_mcp_shared"}),
                })?;
                Ok(json!({
                    "content": [{ "type": "text", "text": serde_json::to_string(&outcome)? }]
                }))
            }
            other => Ok(json!({
                "isError": true,
                "content": [{ "type": "text", "text": format!("unknown tool: {other}") }]
            })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embedding::NoopEmbeddingProvider;

    #[tokio::test]
    async fn shared_mcp_acl_strictly_blocks_private_health_memories() {
        let store = MemoryStore::open_in_memory().unwrap();
        store
            .retain_atom(NewAtomInput {
                id: Some("priv_health".to_string()),
                kind: AtomKind::Constraint,
                subject: "个人健康隐私".to_string(),
                content: "胆碱能性荨麻疹私密记录".to_string(),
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

        let mcp = SharedMemoryMcpHandler::new(
            store,
            Arc::new(NoopEmbeddingProvider),
            MemoryConfig::default(),
        );

        let priv_resp = mcp
            .handle_jsonrpc(&json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": { "name": "memory_search_shared", "arguments": { "query": "胆碱能性荨麻疹" } }
            }))
            .await
            .unwrap();
        let priv_text = priv_resp["result"]["content"][0]["text"].as_str().unwrap();
        assert!(!priv_text.contains("荨麻疹"));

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
    }
}
