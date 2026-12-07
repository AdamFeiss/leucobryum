//! The user's Claude skills: one directory per skill below `~/.claude/skills`, each with a `SKILL.md`.

use std::path::{Path, PathBuf};

use serde::Serialize;

const FILE: &str = "SKILL.md";
const MAX_LISTED_FILES: usize = 200;

#[derive(Debug, Serialize, PartialEq)]
pub struct Summary {
    pub name: String,
    pub description: String,
    /// Files besides `SKILL.md`.
    pub files: usize,
}

#[derive(Debug, Serialize)]
pub struct Skill {
    pub name: String,
    pub content: String,
    pub files: Vec<String>,
}

/// A skill name is the name of its directory, so it must not be able to leave the skills directory.
pub fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    name.len() <= 64
        && chars
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn skill_dir(dir: &Path, name: &str) -> Option<PathBuf> {
    valid_name(name).then(|| dir.join(name))
}

/// The value of `key` in the `---` front matter. A folded or literal block (`>`, `|`) is joined into one line.
pub fn front_matter_value(content: &str, key: &str) -> Option<String> {
    let rest = content.strip_prefix("---")?;
    let block = &rest[..rest.find("\n---")?];
    let mut lines = block.lines();
    let first = lines.find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))?.trim();
    let value = if first.starts_with(['>', '|']) {
        lines
            .take_while(|l| l.starts_with([' ', '\t']))
            .map(str::trim)
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        first.trim_matches(['"', '\'']).to_string()
    };
    Some(value).filter(|v| !v.is_empty())
}

/// Files below the skill directory, relative to it, without `SKILL.md`.
fn files_of(root: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            if out.len() >= MAX_LISTED_FILES {
                return;
            }
            let path = entry.path();
            let Ok(relative) = path.strip_prefix(root) else {
                continue;
            };
            if path.is_dir() {
                if depth < 3 {
                    walk(root, &path, depth + 1, out);
                }
            } else if relative != Path::new(FILE) {
                out.push(relative.display().to_string());
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, 0, &mut out);
    out.sort();
    out
}

/// Every directory below `dir` that holds a `SKILL.md`, by name. A missing `dir` means no skills yet.
pub fn list(dir: &Path) -> std::io::Result<Vec<Summary>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut skills: Vec<Summary> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let content = std::fs::read_to_string(entry.path().join(FILE)).ok()?;
            Some(Summary {
                description: front_matter_value(&content, "description").unwrap_or_default(),
                files: files_of(&entry.path()).len(),
                name,
            })
        })
        .collect();
    skills.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(skills)
}

pub fn read(dir: &Path, name: &str) -> Option<Skill> {
    let root = skill_dir(dir, name)?;
    let content = std::fs::read_to_string(root.join(FILE)).ok()?;
    Some(Skill {
        name: name.to_string(),
        files: files_of(&root),
        content,
    })
}

/// What a skill file must have to be one: front matter with a `name` and a `description`.
pub fn check(content: &str) -> Result<(), String> {
    if !content.starts_with("---") || front_matter_value(content, "name").is_none() {
        return Err("The file must start with front matter that has a `name:` line (between two `---` lines).".into());
    }
    if front_matter_value(content, "description").is_none() {
        return Err(
            "The front matter needs a `description:` line. Claude uses it to decide when to load the skill.".into(),
        );
    }
    Ok(())
}

pub fn template(name: &str, description: &str) -> String {
    let description = description.trim().replace('\n', " ");
    format!("---\nname: {name}\ndescription: {description}\n---\n\n# {name}\n\nWrite the instructions here.\n")
}

/// Creates the skill. Fails when one with this name exists.
pub fn create(dir: &Path, name: &str, description: &str) -> Result<(), String> {
    let root = skill_dir(dir, name).ok_or("Use lowercase letters, digits and `-` (at most 64 characters).")?;
    if root.exists() {
        return Err(format!("A skill named `{name}` exists already."));
    }
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    std::fs::write(root.join(FILE), template(name, description)).map_err(|e| e.to_string())
}

/// Replaces the text of an existing skill. The file ends with one newline: a form submission trims the text.
pub fn write(dir: &Path, name: &str, content: &str) -> Result<(), String> {
    check(content)?;
    let content = format!("{}\n", content.trim_end());
    let root = skill_dir(dir, name)
        .filter(|r| r.join(FILE).is_file())
        .ok_or("No such skill.")?;
    std::fs::write(root.join(FILE), content).map_err(|e| e.to_string())
}

/// Deletes the skill directory. A symlinked skill only loses the link, not what it points to.
pub fn remove(dir: &Path, name: &str) -> Result<(), String> {
    let root = skill_dir(dir, name).ok_or("No such skill.")?;
    let meta = std::fs::symlink_metadata(&root).map_err(|_| "No such skill.".to_string())?;
    let result = if meta.file_type().is_symlink() {
        std::fs::remove_file(&root)
    } else {
        std::fs::remove_dir_all(&root)
    };
    result.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("jar-skills-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn names_cannot_leave_the_directory() {
        assert!(valid_name("technical-writing-style"));
        for bad in ["", "..", "a/b", "A", "-a", "a b", &"a".repeat(65)] {
            assert!(!valid_name(bad), "{bad}");
        }
    }

    #[test]
    fn front_matter_values_may_be_folded() {
        let text = "---\nname: x\ndescription: >\n  One line\n  and two.\nother: 1\n---\nBody";
        assert_eq!(
            front_matter_value(text, "description").as_deref(),
            Some("One line and two.")
        );
        assert_eq!(front_matter_value(text, "name").as_deref(), Some("x"));
        assert_eq!(front_matter_value("no front matter", "name"), None);
    }

    #[test]
    fn a_skill_is_created_listed_edited_and_removed() {
        let dir = temp("cycle");
        create(&dir, "demo", "Does a demo.").unwrap();
        assert!(create(&dir, "demo", "again").is_err());
        std::fs::write(dir.join("demo/REFERENCE.md"), "x").unwrap();

        let listed = list(&dir).unwrap();
        assert_eq!(
            listed,
            [Summary {
                name: "demo".into(),
                description: "Does a demo.".into(),
                files: 1
            }]
        );

        let edited = "---\nname: demo\ndescription: New.\n---\nBody\n";
        write(&dir, "demo", edited).unwrap();
        assert_eq!(read(&dir, "demo").unwrap().content, edited);
        assert!(write(&dir, "demo", "no front matter").is_err());
        assert!(write(&dir, "missing", edited).is_err());

        remove(&dir, "demo").unwrap();
        assert!(list(&dir).unwrap().is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_missing_directory_has_no_skills() {
        assert!(list(&temp("missing")).unwrap().is_empty());
    }
}
