use std::collections::HashMap;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use nova_core::config::McpServerConfig;
use nova_core::{NovaError, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpPoolStatus {
    pub configured_servers: usize,
    pub active_processes: usize,
    pub servers: Vec<McpServerRuntimeState>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerRuntimeState {
    pub namespace: String,
    pub transport: String,
    pub running: bool,
    pub idle_ttl_secs: u64,
    pub cached_tools: usize,
}

struct RunningStdioServer {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
    last_used: Instant,
    idle_ttl: Duration,
}

impl RunningStdioServer {
    async fn spawn(cfg: &McpServerConfig) -> Result<Self> {
        let mut cmd = Command::new(&cfg.command);
        cmd.args(&cfg.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        for (k, v) in &cfg.env {
            cmd.env(k, v);
        }
        let mut child = cmd.spawn().map_err(|e| NovaError::Tool {
            tool: format!("mcp:{}", cfg.command),
            message: format!("failed to spawn stdio MCP server: {e}"),
        })?;
        let stdin = child.stdin.take().ok_or_else(|| NovaError::Tool {
            tool: cfg.command.clone(),
            message: "MCP child missing stdin".to_string(),
        })?;
        let stdout = child.stdout.take().ok_or_else(|| NovaError::Tool {
            tool: cfg.command.clone(),
            message: "MCP child missing stdout".to_string(),
        })?;
        let mut srv = Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            next_id: 1,
            last_used: Instant::now(),
            idle_ttl: Duration::from_secs(cfg.idle_ttl_secs.max(30)),
        };
        // Standard MCP initialize handshake
        let _ = srv
            .rpc_call(
                "initialize",
                json!({
                    "protocolVersion": "2024-11-05",
                    "clientInfo": { "name": "nova", "version": "0.1.0" },
                    "capabilities": {}
                }),
                Duration::from_secs(cfg.timeout_secs.max(10)),
            )
            .await?;
        let _ = srv.rpc_notify("notifications/initialized", json!({})).await;
        Ok(srv)
    }

    async fn rpc_notify(&mut self, method: &str, params: Value) -> Result<()> {
        let msg = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        });
        let line = format!("{}\n", serde_json::to_string(&msg)?);
        self.stdin.write_all(line.as_bytes()).await?;
        self.stdin.flush().await?;
        Ok(())
    }

    async fn rpc_call(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value> {
        let id = self.next_id;
        self.next_id += 1;
        let msg = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });
        let line = format!("{}\n", serde_json::to_string(&msg)?);
        self.stdin.write_all(line.as_bytes()).await?;
        self.stdin.flush().await?;

        let read_fut = async {
            let mut buf = String::new();
            loop {
                buf.clear();
                let n = self.stdout.read_line(&mut buf).await?;
                if n == 0 {
                    return Err(NovaError::Tool {
                        tool: method.to_string(),
                        message: "MCP server closed stdout unexpectedly".to_string(),
                    });
                }
                let trimmed = buf.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Ok(v) = serde_json::from_str::<Value>(trimmed)
                    && v.get("id").and_then(Value::as_u64) == Some(id)
                {
                    if let Some(err) = v.get("error") {
                        return Err(NovaError::Tool {
                            tool: method.to_string(),
                            message: err.to_string(),
                        });
                    }
                    return Ok(v.get("result").cloned().unwrap_or(Value::Null));
                }
            }
        };

        let result = tokio::time::timeout(timeout, read_fut)
            .await
            .map_err(|_| NovaError::Tool {
                tool: method.to_string(),
                message: format!("MCP call timed out after {}s", timeout.as_secs()),
            })??;
        self.last_used = Instant::now();
        Ok(result)
    }

    async fn shutdown(mut self) {
        let _ = self.child.kill().await;
    }
}

/// Two-Phase Lazy MCP Process Pool:
/// - Phase 1: Exposes a compact ~150-token static namespace catalog at 0 MiB idle RAM.
/// - Phase 2: Spawns stdio MCP child lazily on first `describe` / `call` and auto-reaps after idle TTL.
#[derive(Clone)]
pub struct LazyMcpPool {
    configs: Arc<std::sync::RwLock<HashMap<String, McpServerConfig>>>,
    running: Arc<Mutex<HashMap<String, RunningStdioServer>>>,
    schema_cache: Arc<Mutex<HashMap<String, Vec<Value>>>>,
    http_client: reqwest::Client,
}

impl LazyMcpPool {
    pub fn new(configs: HashMap<String, McpServerConfig>) -> Self {
        Self {
            configs: Arc::new(std::sync::RwLock::new(configs)),
            running: Arc::new(Mutex::new(HashMap::new())),
            schema_cache: Arc::new(Mutex::new(HashMap::new())),
            http_client: reqwest::Client::new(),
        }
    }

    pub async fn hot_reload(&self, next: HashMap<String, McpServerConfig>) {
        if let Ok(mut guard) = self.configs.write() {
            *guard = next;
        }
        self.schema_cache.lock().await.clear();
        let mut running = self.running.lock().await;
        for (_, srv) in running.drain() {
            srv.shutdown().await;
        }
    }

    pub fn list_configs(&self) -> HashMap<String, McpServerConfig> {
        self.configs.read().map(|g| g.clone()).unwrap_or_default()
    }

    /// Compact static catalog injected into immutable system prompt (~20 tokens per MCP server).
    pub fn render_static_catalog(&self) -> String {
        let cfgs = self.list_configs();
        if cfgs.is_empty() {
            return String::new();
        }
        let mut keys: Vec<&String> = cfgs.keys().collect();
        keys.sort();
        keys.into_iter()
            .map(|k| {
                let c = &cfgs[k];
                let desc = if c.description.trim().is_empty() {
                    format!("Lazy MCP server ({})", c.transport)
                } else {
                    c.description.clone()
                };
                format!(
                    "- `{k}` ({}): {desc} — call `mcp_describe` to inspect schemas",
                    c.tier
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn tier_for_namespace(&self, namespace: &str) -> nova_core::ActionTier {
        let cfgs = self.list_configs();
        match cfgs
            .get(namespace)
            .map(|c| c.tier.as_str())
            .unwrap_or("local_write")
        {
            "read_only" => nova_core::ActionTier::ReadOnly,
            "external_side_effect" => nova_core::ActionTier::ExternalSideEffect,
            _ => nova_core::ActionTier::LocalWrite,
        }
    }

    pub async fn describe_namespace(&self, namespace: &str) -> Result<Vec<Value>> {
        if let Some(cached) = self.schema_cache.lock().await.get(namespace).cloned() {
            return Ok(cached);
        }
        let cfg = self
            .list_configs()
            .remove(namespace)
            .ok_or_else(|| NovaError::Tool {
                tool: "mcp_describe".to_string(),
                message: format!("unknown MCP namespace '{namespace}'"),
            })?;

        let result = self
            .invoke_raw(namespace, &cfg, "tools/list", json!({}))
            .await?;
        let tools = result
            .get("tools")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        self.schema_cache
            .lock()
            .await
            .insert(namespace.to_string(), tools.clone());
        Ok(tools)
    }

    pub async fn inspect_namespace(&self, namespace: &str) -> Result<Value> {
        self.schema_cache.lock().await.remove(namespace);
        let started = Instant::now();
        let tools = self.describe_namespace(namespace).await?;
        Ok(json!({
            "namespace": namespace,
            "ok": true,
            "latency_ms": started.elapsed().as_millis() as u64,
            "tools_count": tools.len(),
            "tools": tools,
        }))
    }

    pub async fn call_tool(
        &self,
        namespace: &str,
        tool_name: &str,
        arguments: Value,
    ) -> Result<Value> {
        let cfg = self
            .list_configs()
            .remove(namespace)
            .ok_or_else(|| NovaError::Tool {
                tool: "mcp_call".to_string(),
                message: format!("unknown MCP namespace '{namespace}'"),
            })?;
        self.invoke_raw(
            namespace,
            &cfg,
            "tools/call",
            json!({ "name": tool_name, "arguments": arguments }),
        )
        .await
    }

    async fn invoke_raw(
        &self,
        namespace: &str,
        cfg: &McpServerConfig,
        method: &str,
        params: Value,
    ) -> Result<Value> {
        if cfg.transport.eq_ignore_ascii_case("http") {
            let resp = self
                .http_client
                .post(&cfg.url)
                .timeout(Duration::from_secs(cfg.timeout_secs.max(10)))
                .json(&json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": method,
                    "params": params
                }))
                .send()
                .await?;
            let v: Value = resp.json().await?;
            if let Some(err) = v.get("error") {
                return Err(NovaError::Tool {
                    tool: format!("{namespace}:{method}"),
                    message: err.to_string(),
                });
            }
            return Ok(v.get("result").cloned().unwrap_or(Value::Null));
        }

        let mut guard = self.running.lock().await;
        if !guard.contains_key(namespace) {
            let spawned = RunningStdioServer::spawn(cfg).await?;
            guard.insert(namespace.to_string(), spawned);
        }
        let srv = guard.get_mut(namespace).expect("just inserted");
        srv.rpc_call(
            method,
            params,
            Duration::from_secs(cfg.timeout_secs.max(10)),
        )
        .await
    }

    /// Reaps any idle stdio MCP subprocess whose last call exceeded its configured TTL.
    pub async fn reap_idle(&self) -> usize {
        let mut guard = self.running.lock().await;
        let now = Instant::now();
        let expired: Vec<String> = guard
            .iter()
            .filter(|(_, s)| now.duration_since(s.last_used) >= s.idle_ttl)
            .map(|(k, _)| k.clone())
            .collect();
        let mut reaped = 0usize;
        for key in expired {
            if let Some(srv) = guard.remove(&key) {
                srv.shutdown().await;
                reaped += 1;
            }
        }
        reaped
    }

    pub async fn status(&self) -> McpPoolStatus {
        let cfgs = self.list_configs();
        let running = self.running.lock().await;
        let cache = self.schema_cache.lock().await;
        let mut servers = Vec::new();
        for (ns, cfg) in cfgs.iter() {
            servers.push(McpServerRuntimeState {
                namespace: ns.clone(),
                transport: cfg.transport.clone(),
                running: running.contains_key(ns),
                idle_ttl_secs: cfg.idle_ttl_secs,
                cached_tools: cache.get(ns).map(Vec::len).unwrap_or(0),
            });
        }
        servers.sort_by(|a, b| a.namespace.cmp(&b.namespace));
        McpPoolStatus {
            configured_servers: cfgs.len(),
            active_processes: running.len(),
            servers,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn idle_pool_starts_with_zero_running_processes_and_compact_catalog() {
        let mut cfgs = HashMap::new();
        cfgs.insert(
            "qq_mail".to_string(),
            McpServerConfig {
                transport: "stdio".to_string(),
                command: "echo".to_string(),
                args: vec![],
                url: String::new(),
                env: HashMap::new(),
                idle_ttl_secs: 600,
                timeout_secs: 30,
                tier: "external_side_effect".to_string(),
                description: "Read, draft, and send email".to_string(),
            },
        );
        let pool = LazyMcpPool::new(cfgs);
        let status = pool.status().await;
        assert_eq!(status.configured_servers, 1);
        assert_eq!(status.active_processes, 0);
        let catalog = pool.render_static_catalog();
        assert!(catalog.contains("qq_mail"));
        assert!(catalog.contains("external_side_effect"));
    }
}
