use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::Result;
use crate::prompt::estimate_tokens;
use crate::types::{ChatMessage, Role};

/// Lossless Context Management (LCM) DAG summary node persisted alongside raw L0 messages.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextDagNode {
    pub id: String,
    pub thread_id: String,
    pub level: u32,
    pub parent_ids: Vec<String>,
    /// Permanent constraints anchored across iterative compactions (Factory-style anchoring).
    pub anchored_constraints: Vec<String>,
    pub summary_text: String,
    pub covered_message_ids: Vec<String>,
    pub token_estimate: usize,
    pub created_at: DateTime<Utc>,
}

/// Immediately spills oversized tool output to disk and returns a concise head+tail reference
/// so a single large scrape or log dump never triggers premature context compaction.
pub fn spill_oversized_tool_output(
    output: &str,
    max_inline_chars: usize,
    artifacts_dir: &Path,
) -> Result<(String, Option<String>)> {
    let char_count = output.chars().count();
    if char_count <= max_inline_chars {
        return Ok((output.to_string(), None));
    }

    std::fs::create_dir_all(artifacts_dir)?;
    let mut hasher = Sha256::new();
    hasher.update(output.as_bytes());
    let digest = hex::encode(hasher.finalize());
    let short_hash = &digest[..12];
    let filename = format!("tool-output-{short_hash}.txt");
    let full_path = artifacts_dir.join(&filename);
    std::fs::write(&full_path, output)?;

    let head_len = (max_inline_chars / 2).max(200);
    let tail_len = (max_inline_chars / 4).max(120);
    let head: String = output.chars().take(head_len).collect();
    let tail: String = output
        .chars()
        .rev()
        .take(tail_len)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    let preview = format!(
        "{head}\n\n... [spilled {char_count} chars to {}; inspect with read_file if exact lines are needed] ...\n\n{tail}",
        full_path.display()
    );
    Ok((preview, Some(full_path.display().to_string())))
}

pub fn estimate_history_tokens(messages: &[ChatMessage]) -> usize {
    messages
        .iter()
        .map(|m| {
            estimate_tokens(&m.content)
                + m.reasoning_content
                    .as_deref()
                    .map(estimate_tokens)
                    .unwrap_or(0)
                + 8
        })
        .sum()
}

pub fn should_compact(
    messages: &[ChatMessage],
    context_length: usize,
    high_water_ratio: f64,
    protect_recent_turns: usize,
) -> bool {
    if messages.len() <= protect_recent_turns {
        return false;
    }
    let threshold = ((context_length as f64) * high_water_ratio.clamp(0.2, 0.92)) as usize;
    estimate_history_tokens(messages) >= threshold
}

/// Builds a deterministic anchored iterative summary prompt for the fast non-thinking tier.
pub fn build_anchored_compaction_prompt(
    existing_anchor: Option<&ContextDagNode>,
    messages_to_fold: &[ChatMessage],
) -> String {
    let mut prompt = String::from(
        "Update the anchored conversation summary below without dropping standing constraints, decisions, or file/URI references.\n\
         Output strictly JSON: {\"anchored_constraints\": [\"...\"], \"summary\": \"...\"}.\n\n",
    );
    if let Some(prev) = existing_anchor {
        prompt.push_str("## Existing Anchored Constraints\n");
        for item in &prev.anchored_constraints {
            prompt.push_str("- ");
            prompt.push_str(item);
            prompt.push('\n');
        }
        prompt.push_str("\n## Existing Summary\n");
        prompt.push_str(&prev.summary_text);
        prompt.push_str("\n\n");
    }
    prompt.push_str("## New Messages To Fold\n");
    for msg in messages_to_fold {
        let role = match msg.role {
            Role::System => "system",
            Role::User => "user",
            Role::Assistant => "assistant",
            Role::Tool => "tool",
        };
        let snippet: String = msg.content.chars().take(600).collect();
        prompt.push_str(&format!("[{role} id={}] {snippet}\n", msg.id));
    }
    prompt
}

/// Deterministic zero-LLM lossless DAG rollup used as fallback or in offline/benchmark runs.
pub fn fold_deterministic_dag_node(
    thread_id: &str,
    existing_anchor: Option<&ContextDagNode>,
    messages_to_fold: &[ChatMessage],
) -> ContextDagNode {
    let mut constraints: Vec<String> = existing_anchor
        .map(|n| n.anchored_constraints.clone())
        .unwrap_or_default();

    let mut lines: Vec<String> = Vec::new();
    if let Some(prev) = existing_anchor
        && !prev.summary_text.trim().is_empty()
    {
        lines.push(prev.summary_text.clone());
    }

    let mut covered_ids = Vec::with_capacity(messages_to_fold.len());
    for msg in messages_to_fold {
        covered_ids.push(msg.id.clone());
        let first_line = msg
            .content
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim();
        let clipped: String = first_line.chars().take(140).collect();
        if (first_line.contains("必须")
            || first_line.contains("严禁")
            || first_line.contains("不可")
            || first_line.contains("MUST")
            || first_line.contains("NEVER"))
            && !constraints.iter().any(|c| c == &clipped)
        {
            constraints.push(clipped.clone());
        }
        let role_tag = match msg.role {
            Role::User => "U",
            Role::Assistant => "A",
            Role::Tool => "T",
            Role::System => "S",
        };
        if !clipped.is_empty() {
            lines.push(format!("- [{role_tag}] {clipped}"));
        }
    }

    let summary_text = lines.join("\n");
    let token_estimate = estimate_tokens(&summary_text);
    let parent_ids = existing_anchor
        .map(|n| vec![n.id.clone()])
        .unwrap_or_default();
    let level = existing_anchor.map(|n| n.level + 1).unwrap_or(1);

    ContextDagNode {
        id: format!("dag_{}", &uuid::Uuid::new_v4().simple().to_string()[..12]),
        thread_id: thread_id.to_string(),
        level,
        parent_ids,
        anchored_constraints: constraints,
        summary_text,
        covered_message_ids: covered_ids,
        token_estimate,
        created_at: Utc::now(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ChannelKind;

    #[test]
    fn spills_oversized_tool_output_losslessly() {
        let dir = tempfile::tempdir().unwrap();
        let big = "line_data_0123456789\n".repeat(500);
        let (preview, spilled) = spill_oversized_tool_output(&big, 600, dir.path()).unwrap();
        let path = spilled.expect("must spill to file");
        assert!(preview.contains("spilled"));
        assert_eq!(std::fs::read_to_string(path).unwrap(), big);
    }

    #[test]
    fn anchored_dag_preserves_constraints_and_links_parents() {
        let m1 = ChatMessage::user(
            "main",
            "严禁触碰个人网站与交易 Bot 生产目录",
            ChannelKind::WebStudio,
        );
        let m2 = ChatMessage::assistant("main", "明白，会在 Landlock 层硬拦截。", None);
        let n1 = fold_deterministic_dag_node("main", None, &[m1, m2]);
        assert_eq!(n1.level, 1);
        assert_eq!(n1.covered_message_ids.len(), 2);
        assert!(
            n1.anchored_constraints
                .iter()
                .any(|c| c.contains("严禁触碰个人网站"))
        );

        let m3 = ChatMessage::user("main", "继续推进 M1 记忆引擎", ChannelKind::WebStudio);
        let n2 = fold_deterministic_dag_node("main", Some(&n1), &[m3]);
        assert_eq!(n2.level, 2);
        assert_eq!(n2.parent_ids, vec![n1.id]);
        assert!(
            n2.anchored_constraints
                .iter()
                .any(|c| c.contains("严禁触碰个人网站"))
        );
    }
}
