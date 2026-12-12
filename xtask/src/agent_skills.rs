//! Part of `cargo xtask skill-eval`: every skill under `.agents/skills/` is well formed.
//!
//! `.agents/skills/` is the cross-vendor Agent Skills path (`Codex`, `OpenCode` and others read it);
//! Claude Code reads only `.claude/skills/`, so that path is a symlink to the same folder. Each
//! `.agents/skills/<name>/` holds:
//!
//! - `SKILL.md`, opening with `---` frontmatter whose `name:` is the folder name and whose
//!   `description:` says when to load it, at most [`MAX_SKILL_LINES`] lines long;
//! - `eval/cases.md`, a prompt set of `## id` cases, each with a `Prompt:` and an `Expected:` line,
//!   which a person runs in fresh sessions with and without the skill (`docs/agent-setup.md`).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// The shared skills folder, relative to the repository root.
pub(crate) const SKILLS: &str = ".agents/skills";

/// Where Claude Code looks for project skills; a symlink to [`SKILLS`].
const CLAUDE_SKILLS: &str = ".claude/skills";

/// Longest `SKILL.md`, in lines: an agent reads the whole skill before it starts, so it stays
/// short; detail belongs in `docs/`, which the skill links.
const MAX_SKILL_LINES: usize = 120;

/// The fields every case of a skill's prompt set fills.
const FIELDS: &[&str] = &["Prompt", "Expected"];

/// Every problem with the skills under [`SKILLS`], one per entry.
pub(crate) fn problems(root: &Path) -> Vec<String> {
    let dir = root.join(SKILLS);
    let Ok(entries) = fs::read_dir(&dir) else {
        return vec![format!("read {SKILLS}: no skills folder")];
    };
    let names: BTreeSet<String> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    let mut problems = link_problems(root);
    if names.is_empty() {
        problems.push(format!("{SKILLS}: no skills"));
    }
    for name in &names {
        problems.extend(skill_problems(root, name));
    }
    problems
}

/// A problem when [`CLAUDE_SKILLS`] is not the same folder as [`SKILLS`].
fn link_problems(root: &Path) -> Vec<String> {
    let same = match (
        root.join(CLAUDE_SKILLS).canonicalize(),
        root.join(SKILLS).canonicalize(),
    ) {
        (Ok(claude), Ok(shared)) => claude == shared,
        _ => false,
    };
    if same {
        Vec::new()
    } else {
        vec![format!(
            "{CLAUDE_SKILLS} must be a symlink to ../{SKILLS} (`ln -s ../{SKILLS} {CLAUDE_SKILLS}`), \
             so Claude Code and other agents read the same skills"
        )]
    }
}

/// Every problem with the skill in `.agents/skills/<name>`.
fn skill_problems(root: &Path, name: &str) -> Vec<String> {
    let file = format!("{SKILLS}/{name}/SKILL.md");
    let mut problems = match fs::read_to_string(root.join(&file)) {
        Ok(text) => skill_file_problems(&file, name, &text),
        Err(e) => vec![format!("read {file}: {e}")],
    };
    let cases = format!("{SKILLS}/{name}/eval/cases.md");
    match fs::read_to_string(root.join(&cases)) {
        Ok(text) => problems.extend(case_problems(&cases, &text)),
        Err(e) => problems.push(format!("read {cases}: {e}")),
    }
    problems
}

/// Problems with one `SKILL.md`: its frontmatter and its length.
fn skill_file_problems(file: &str, name: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let mut lines = text.lines();
    let frontmatter: Vec<&str> = if lines.next() == Some("---") {
        lines.take_while(|line| *line != "---").collect()
    } else {
        problems.push(format!("{file}: must open with `---` frontmatter"));
        Vec::new()
    };
    let field = |key: &str| {
        frontmatter
            .iter()
            .find_map(|line| line.strip_prefix(key))
            .map(str::trim)
            .filter(|value| !value.is_empty())
    };
    if field("name:") != Some(name) {
        problems.push(format!("{file}: frontmatter needs `name: {name}`"));
    }
    if field("description:").is_none() {
        problems.push(format!(
            "{file}: frontmatter needs a `description:` that says when to load the skill"
        ));
    }
    let length = text.lines().count();
    if length > MAX_SKILL_LINES {
        problems.push(format!(
            "{file}: {length} lines (max {MAX_SKILL_LINES}); move detail to docs/ and link it"
        ));
    }
    problems
}

/// Problems with one prompt set: no case, a repeated id, or a case missing a field.
pub(crate) fn case_problems(file: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let mut seen = BTreeSet::new();
    let mut ids = Vec::new();
    for section in text.split("\n## ").skip(1) {
        let id = section.lines().next().unwrap_or_default().trim();
        ids.push(id);
        if !seen.insert(id) {
            problems.push(format!("{file}: case `{id}` appears twice"));
        }
        for field in FIELDS {
            let filled = section.lines().any(|line| {
                line.strip_prefix(field)
                    .and_then(|rest| rest.strip_prefix(':'))
                    .is_some_and(|value| !value.trim().is_empty())
            });
            if !filled {
                problems.push(format!("{file}: case `{id}` has no `{field}:` line"));
            }
        }
    }
    if ids.is_empty() {
        problems.push(format!("{file}: no cases"));
    }
    problems
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{SKILLS, case_problems, problems, skill_file_problems};

    fn repo_root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root")
    }

    /// A scratch repository with one skill; removed by the caller.
    fn scratch(name: &str, skill: &str, cases: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("xtask-skills-{name}-{}", std::process::id()));
        let folder = root.join(SKILLS).join("demo");
        fs::create_dir_all(folder.join("eval")).expect("create skill");
        fs::write(folder.join("SKILL.md"), skill).expect("write skill");
        fs::write(folder.join("eval/cases.md"), cases).expect("write cases");
        root
    }

    #[test]
    fn every_skill_in_this_repository_is_well_formed() {
        assert_eq!(problems(repo_root()), Vec::<String>::new());
    }

    #[test]
    fn a_skill_needs_the_claude_link_frontmatter_and_cases() {
        let root = scratch("bad", "# demo\n", "no cases here\n");
        let found = problems(&root);
        fs::remove_dir_all(&root).expect("remove scratch");
        let found = found.join("\n");
        assert!(
            found.contains(".claude/skills must be a symlink"),
            "{found}"
        );
        assert!(found.contains("must open with `---`"), "{found}");
        assert!(found.contains("needs `name: demo`"), "{found}");
        assert!(found.contains("needs a `description:`"), "{found}");
        assert!(found.contains("eval/cases.md: no cases"), "{found}");
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_well_formed_skill_passes() {
        let root = scratch(
            "good",
            "---\nname: demo\ndescription: Use it when demoing.\n---\n\n# demo\n",
            "# cases\n\n## one\nPrompt: do it\nExpected: it is done\n",
        );
        fs::create_dir_all(root.join(".claude")).expect("create .claude");
        std::os::unix::fs::symlink("../.agents/skills", root.join(".claude/skills"))
            .expect("link the skills");
        let found = problems(&root);
        fs::remove_dir_all(&root).expect("remove scratch");
        assert_eq!(found, Vec::<String>::new());
    }

    #[test]
    fn the_name_must_match_the_folder_and_the_skill_stays_short() {
        let long = format!(
            "---\nname: other\ndescription: x\n---\n{}",
            "line\n".repeat(130)
        );
        let found = skill_file_problems("f", "demo", &long);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found.iter().any(|p| p.contains("needs `name: demo`")));
        assert!(found.iter().any(|p| p.contains("lines (max 120)")));
        let at_the_limit = format!(
            "---\nname: demo\ndescription: x\n---\n{}",
            "line\n".repeat(116)
        );
        assert_eq!(
            skill_file_problems("f", "demo", &at_the_limit),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_case_needs_a_prompt_and_an_expected_line_and_a_unique_id() {
        let good = "\n## a\nPrompt: x\nExpected: y\n";
        assert_eq!(case_problems("f", good), Vec::<String>::new());
        assert_eq!(case_problems("f", "\n## a\nPrompt: x\n").len(), 1);
        assert_eq!(
            case_problems("f", "\n## a\nPrompt: x\nExpected:\n").len(),
            1
        );
        assert_eq!(case_problems("f", &format!("{good}{good}")).len(), 1);
    }
}
