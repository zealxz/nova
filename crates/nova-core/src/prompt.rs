use std::path::Path;

use crate::config::{MemoryConfig, NovaHome};
use crate::error::Result;
use crate::types::{ChatMessage, Role};

/// Static L3 Hot context loaded from human-owned Markdown files in `NOVA_HOME`.
#[derive(Debug, Clone, Default)]
pub struct HotContext {
    pub soul_md: String,
    pub user_md: String,
    pub memory_md: String,
    pub skills_catalog: String,
    pub mcp_catalog: String,
}

impl HotContext {
    pub fn load(home: &NovaHome, cfg: &MemoryConfig) -> Result<Self> {
        let soul_md = read_bounded(&home.soul_path(), cfg.hot_soul_max_chars)?;
        let user_md = read_bounded(&home.user_path(), cfg.hot_user_max_chars)?;
        let memory_md = read_bounded(&home.memory_md_path(), cfg.hot_memory_max_chars)?;
        Ok(Self {
            soul_md,
            user_md,
            memory_md,
            skills_catalog: String::new(),
            mcp_catalog: String::new(),
        })
    }
}

fn read_bounded(path: &Path, max_chars: usize) -> Result<String> {
    if !path.exists() {
        return Ok(String::new());
    }
    let raw = std::fs::read_to_string(path)?;
    let trimmed = raw.trim();
    if trimmed.chars().count() <= max_chars {
        return Ok(trimmed.to_string());
    }
    let truncated: String = trimmed.chars().take(max_chars).collect();
    Ok(format!("{truncated}\n...[truncated to {max_chars} chars]"))
}

/// Builds a byte-deterministic static System Prompt prefix across turns to maximize upstream Prompt Cache hits.
pub fn build_static_system_prompt(hot: &HotContext) -> String {
    let mut sections: Vec<String> = Vec::with_capacity(5);
    if !hot.soul_md.trim().is_empty() {
        sections.push(format!(
            "# Identity & Partnership\n\n{}",
            hot.soul_md.trim()
        ));
    }
    if !hot.user_md.trim().is_empty() {
        sections.push(format!("# User Profile (Hot)\n\n{}", hot.user_md.trim()));
    }
    if !hot.memory_md.trim().is_empty() {
        sections.push(format!(
            "# System & Memory Map (Hot)\n\n{}",
            hot.memory_md.trim()
        ));
    }
    if !hot.skills_catalog.trim().is_empty() {
        sections.push(format!(
            "# Available Skills (Load On Demand)\n\n{}",
            hot.skills_catalog.trim()
        ));
    }
    if !hot.mcp_catalog.trim().is_empty() {
        sections.push(format!(
            "# Available MCP Namespaces (Two-Phase Lazy Discovery)\n\n{}",
            hot.mcp_catalog.trim()
        ));
    }
    sections.join("\n\n---\n\n")
}

/// Assembles messages for a single turn:
/// - Keeps `static_system_prompt` untouched as message[0] (immutable KV cache prefix).
/// - Appends prior turns verbatim (preserving assistant `reasoning_content` for GLM-5.4).
/// - Injects `recalled_memory_block` ephemerally right before the current user turn so prior history stays cache-stable.
pub fn assemble_turn_messages(
    static_system_prompt: &str,
    history: &[ChatMessage],
    recalled_memory_block: Option<&str>,
    current_user_message: &ChatMessage,
) -> Vec<ChatMessage> {
    let mut out = Vec::with_capacity(history.len() + 3);
    if !static_system_prompt.trim().is_empty() {
        out.push(ChatMessage {
            id: "sys-static".to_string(),
            thread_id: current_user_message.thread_id.clone(),
            role: Role::System,
            content: static_system_prompt.to_string(),
            reasoning_content: None,
            tool_calls: Vec::new(),
            tool_call_id: None,
            channel: None,
            attachments: Vec::new(),
            model: None,
            created_at: current_user_message.created_at,
        });
    }

    for msg in history {
        if msg.role != Role::System {
            out.push(msg.clone());
        }
    }

    if let Some(recalled) = recalled_memory_block
        && !recalled.trim().is_empty()
    {
        let mut augmented = current_user_message.clone();
        augmented.content = format!(
            "<recalled_memory_context ephemeral=\"true\">\n{}\n</recalled_memory_context>\n\n{}",
            recalled.trim(),
            current_user_message.content
        );
        out.push(augmented);
    } else {
        out.push(current_user_message.clone());
    }

    out
}

/// Fast CJK-aware token estimator (~1.35 chars per token for CJK, ~4 chars per token for ASCII).
pub fn estimate_tokens(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    let mut cjk = 0usize;
    let mut ascii = 0usize;
    for ch in text.chars() {
        if ch.is_ascii() {
            ascii += 1;
        } else {
            cjk += 1;
        }
    }
    let cjk_tokens = (cjk * 3).div_ceil(4);
    let ascii_tokens = ascii.div_ceil(4);
    (cjk_tokens + ascii_tokens).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ChannelKind;

    #[test]
    fn static_system_prefix_is_byte_stable_across_different_recalls() {
        let hot = HotContext {
            soul_md: "I am Nova.".to_string(),
            user_md: "User is Alex.".to_string(),
            memory_md: "Warm DB active.".to_string(),
            skills_catalog: "- personal-kb".to_string(),
            mcp_catalog: "- filesystem".to_string(),
        };
        let sys = build_static_system_prompt(&hot);
        let u1 = ChatMessage::user("main", "今晚约朋友吃泰餐", ChannelKind::WeChat);
        let u2 = ChatMessage::user("main", "周末看什么电影", ChannelKind::WeChat);

        let m1 = assemble_turn_messages(&sys, &[], Some("花生与坚果重度过敏约束"), &u1);
        let m2 = assemble_turn_messages(&sys, &[], Some("已看电影：花束般的恋爱"), &u2);

        assert_eq!(m1[0].content, m2[0].content);
        assert!(m1[1].content.contains("花生与坚果重度过敏约束"));
        assert!(m2[1].content.contains("花束般的恋爱"));
    }

    #[test]
    fn token_estimator_handles_cjk_and_ascii() {
        assert!(estimate_tokens("今晚想约朋友去吃泰餐有什么推荐") >= 8);
        assert!(estimate_tokens("hello world from rust") >= 5);
    }
}
