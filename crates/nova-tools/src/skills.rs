use std::collections::HashMap;
use std::path::{Path, PathBuf};

use nova_core::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillEntry {
    pub name: String,
    pub description: String,
    pub path: PathBuf,
}

/// Framework-decoupled loader for pure Markdown `SKILL.md` directories.
/// Exposes a compact static catalog in the immutable system prompt prefix and loads full instructions on demand.
#[derive(Debug, Clone, Default)]
pub struct SkillLoader {
    skills: HashMap<String, SkillEntry>,
}

impl SkillLoader {
    pub fn scan_dir(dir: &Path) -> Result<Self> {
        let mut skills = HashMap::new();
        if !dir.is_dir() {
            return Ok(Self { skills });
        }
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let skill_file = path.join("SKILL.md");
            if !skill_file.is_file() {
                continue;
            }
            let content = std::fs::read_to_string(&skill_file)?;
            let dir_name = entry.file_name().to_string_lossy().to_string();
            let (name, description) = parse_frontmatter(&content, &dir_name);
            skills.insert(
                name.clone(),
                SkillEntry {
                    name,
                    description,
                    path: skill_file,
                },
            );
        }
        Ok(Self { skills })
    }

    pub fn list(&self) -> Vec<&SkillEntry> {
        let mut items: Vec<&SkillEntry> = self.skills.values().collect();
        items.sort_by(|a, b| a.name.cmp(&b.name));
        items
    }

    pub fn render_static_catalog(&self) -> String {
        let items = self.list();
        if items.is_empty() {
            return String::new();
        }
        items
            .into_iter()
            .map(|s| format!("- `{}`: {}", s.name, s.description))
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn load_body(&self, name: &str) -> Result<Option<String>> {
        let Some(entry) = self.skills.get(name.trim()) else {
            return Ok(None);
        };
        let raw = std::fs::read_to_string(&entry.path)?;
        Ok(Some(raw))
    }
}

fn parse_frontmatter(raw: &str, fallback_name: &str) -> (String, String) {
    let mut name = fallback_name.to_string();
    let mut description = String::new();
    let mut lines = raw.lines();
    if lines.next().map(str::trim) == Some("---") {
        for line in lines {
            let t = line.trim();
            if t == "---" {
                break;
            }
            if let Some(rest) = t.strip_prefix("name:") {
                let clean = rest.trim().trim_matches('"').trim_matches('\'');
                if !clean.is_empty() {
                    name = clean.to_string();
                }
            } else if let Some(rest) = t.strip_prefix("description:") {
                description = rest.trim().trim_matches('"').trim_matches('\'').to_string();
            }
        }
    }
    if description.is_empty() {
        description = format!("Load `{name}` skill instructions on demand.");
    }
    (name, description)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_and_renders_static_catalog_deterministically() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("alpha")).unwrap();
        std::fs::write(
            dir.path().join("alpha/SKILL.md"),
            "---\nname: alpha\ndescription: \"First skill\"\n---\n# Body\nDo A.",
        )
        .unwrap();

        let loader = SkillLoader::scan_dir(dir.path()).unwrap();
        assert_eq!(loader.list().len(), 1);
        assert!(
            loader
                .render_static_catalog()
                .contains("`alpha`: First skill")
        );
        assert!(
            loader
                .load_body("alpha")
                .unwrap()
                .unwrap()
                .contains("Do A.")
        );
    }
}
