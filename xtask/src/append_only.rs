//! Part of `cargo xtask tidy`: the golden event corpus and the migrations are append-only.
//!
//! A stored event or an applied migration is history a database already holds, so changing the
//! file that describes it silently changes the past (`docs/persistence.md`). Compared with the
//! merge base of [`BASE_REF`], a file under [`APPEND_ONLY`] may be added, never modified or
//! deleted. The one exception is a corpus [`GROWING_FILE`], which may only gain entries at its end:
//! its old text, minus the closing last line, must start the new text.
//!
//! A checkout without [`BASE_REF`] (a scratch folder, a shallow clone) has nothing to compare
//! with, so the check passes there; CI's gate fetches the whole history.

use std::path::Path;

use crate::evidence::git;

/// Folders whose files are only ever added.
const APPEND_ONLY: &[&str] = &["contracts/events", "migrations"];

/// The branch every change is compared with.
const BASE_REF: &str = "origin/main";

/// The corpus file that maps every stream file to its expected state, so it grows with the corpus.
const GROWING_FILE: &str = "expected-state.json";

/// One problem per append-only file this change modified or deleted.
pub(crate) fn check(root: &Path) -> Vec<String> {
    let base = git(root, &["merge-base", BASE_REF, "HEAD"]);
    if base.is_empty() {
        return Vec::new();
    }
    let mut arguments = vec![
        "diff",
        "--name-status",
        "--diff-filter=MD",
        base.as_str(),
        "--",
    ];
    arguments.extend_from_slice(APPEND_ONLY);
    git(root, &arguments)
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(status, path)| !(*status == "M" && only_grew(root, &base, path)))
        .map(|(status, path)| {
            let verb = if status == "D" { "deleted" } else { "modified" };
            format!("{path}: {verb}; this folder is append-only, so add a new file instead")
        })
        .collect()
}

/// Whether `path` is a growing file whose old text, minus its closing line, starts the new text.
fn only_grew(root: &Path, base: &str, path: &str) -> bool {
    if !path.ends_with(GROWING_FILE) {
        return false;
    }
    let old = git(root, &["show", &format!("{base}:{path}")]);
    let new = std::fs::read_to_string(root.join(path)).unwrap_or_default();
    grew_at_the_end(&old, &new)
}

/// The old text without its last line is a prefix of the new text.
fn grew_at_the_end(old: &str, new: &str) -> bool {
    let kept = old
        .trim_end()
        .rsplit_once('\n')
        .map_or("", |(head, _)| head);
    !kept.is_empty() && new.starts_with(kept)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    use super::{check, grew_at_the_end};

    #[test]
    fn a_growing_file_may_only_gain_entries_at_its_end() {
        let old = "{\n  \"a\": {\n    \"x\": 1\n  }\n}\n";
        let grown = "{\n  \"a\": {\n    \"x\": 1\n  },\n  \"b\": {}\n}\n";
        let edited = "{\n  \"a\": {\n    \"x\": 2\n  }\n}\n";
        assert!(grew_at_the_end(old, grown));
        assert!(!grew_at_the_end(old, edited));
        assert!(!grew_at_the_end("", grown));
    }

    #[test]
    fn an_edited_migration_or_a_deleted_corpus_file_fails() {
        let root = std::env::temp_dir().join(format!("xtask-append-only-{}", std::process::id()));
        fs::create_dir_all(root.join("migrations")).expect("create migrations");
        fs::create_dir_all(root.join("contracts/events")).expect("create corpus");
        fs::write(root.join("migrations/0001.sql"), "SELECT 1;\n").expect("write migration");
        fs::write(root.join("contracts/events/a.json"), "{}\n").expect("write corpus file");
        let state = "{\n  \"a.json\": {}\n}\n";
        fs::write(root.join("contracts/events/expected-state.json"), state).expect("write state");
        fs::create_dir_all(root.join("contracts/events/old")).expect("create old corpus");
        fs::write(root.join("contracts/events/old/expected-state.json"), state).expect("write");
        let run = |arguments: &[&str]| {
            let status = Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
                .args(arguments)
                .current_dir(&root)
                .status()
                .expect("git runs");
            assert!(status.success(), "git {arguments:?}");
        };
        run(&["init", "--quiet"]);
        run(&["add", "."]);
        run(&["commit", "--quiet", "-m", "base"]);
        run(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
        fs::write(root.join("migrations/0001.sql"), "SELECT 2;\n").expect("edit migration");
        fs::remove_file(root.join("contracts/events/a.json")).expect("delete corpus file");
        fs::write(root.join("migrations/0002.sql"), "SELECT 3;\n").expect("add migration");
        let grown = "{\n  \"a.json\": {},\n  \"b.json\": {}\n}\n";
        fs::write(root.join("contracts/events/expected-state.json"), grown).expect("grow state");
        let edited = "{\n  \"z.json\": {}\n}\n";
        fs::write(
            root.join("contracts/events/old/expected-state.json"),
            edited,
        )
        .expect("edit");
        let problems = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(problems.len(), 3, "{problems:?}");
        let expected = [
            "contracts/events/a.json: deleted",
            "contracts/events/old/expected-state.json: modified",
            "migrations/0001.sql: modified",
        ];
        for (problem, start) in problems.iter().zip(expected) {
            assert!(problem.starts_with(start), "{problems:?}");
        }
    }

    #[test]
    fn a_folder_without_git_history_passes() {
        assert_eq!(check(Path::new("/nonexistent")), Vec::<String>::new());
    }

    #[test]
    fn this_change_keeps_the_append_only_folders_append_only() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root");
        assert_eq!(check(root), Vec::<String>::new());
    }
}
