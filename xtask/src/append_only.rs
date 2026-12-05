//! Part of `cargo xtask tidy`: the golden event corpus and the migrations are append-only.
//!
//! A stored event or an applied migration is history a database already holds, so changing the
//! file that describes it silently changes the past (`docs/persistence.md`). Compared with the
//! merge base of [`BASE_REF`], a file under [`APPEND_ONLY`] may be added, never modified or
//! deleted. In the corpus folder only the `.json` event and expected-state files are history; its
//! README is prose and may change. A corpus [`GROWING_FILE`] may only gain entries at its end: its
//! old text, minus the closing last line, must start the new text.
//!
//! A new project made with Copier starts with the template's example corpus and migration on
//! `main`. The owner may list exact files in [`BOOTSTRAP_ALLOWANCE`] (one path per line, `#`
//! comments): deleting a listed file is accepted, editing it never is, and a folder is not a file,
//! so the project's own corpus beside it stays protected. Without that file nothing is exempt.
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

/// The corpus folder, where only the data files are history.
const CORPUS_DIR: &str = "contracts/events/";

/// The extension of the corpus's event and expected-state files.
const CORPUS_EXTENSION: &str = ".json";

/// The owner's one-time list of template example files a new project may delete, one per line.
pub(crate) const BOOTSTRAP_ALLOWANCE: &str = ".github/append-only-bootstrap.txt";

/// One problem per append-only file this change modified or deleted.
pub(crate) fn check(root: &Path) -> Vec<String> {
    let base = git(root, &["merge-base", BASE_REF, "HEAD"]);
    if base.is_empty() {
        return Vec::new();
    }
    let mut arguments = vec![
        "diff",
        "--name-status",
        "--no-renames",
        "--diff-filter=MD",
        base.as_str(),
        "--",
    ];
    arguments.extend_from_slice(APPEND_ONLY);
    let allowed = bootstrap_allowance(root);
    git(root, &arguments)
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(_, path)| is_history(path))
        .filter(|(status, path)| !(*status == "D" && allowed.iter().any(|kept| kept == path)))
        .filter(|(status, path)| !(*status == "M" && only_grew(root, &base, path)))
        .map(|(status, path)| {
            if status == "D" {
                format!("{path}: deleted; this folder is append-only, so add a new file instead (the owner can allow a one-time deletion by listing the file in {BOOTSTRAP_ALLOWANCE})")
            } else {
                format!("{path}: modified; this folder is append-only, so add a new file instead")
            }
        })
        .collect()
}

/// Whether a file under [`APPEND_ONLY`] is stored history: anything but prose in the corpus.
fn is_history(path: &str) -> bool {
    !path.starts_with(CORPUS_DIR) || path.ends_with(CORPUS_EXTENSION)
}

/// Whether `path` is one of the corpus's append-only data files.
pub(crate) fn is_corpus_file(path: &str) -> bool {
    path.starts_with(CORPUS_DIR) && path.ends_with(CORPUS_EXTENSION)
}

/// The exact paths the owner allows a new project to delete once; empty without the file.
fn bootstrap_allowance(root: &Path) -> Vec<String> {
    std::fs::read_to_string(root.join(BOOTSTRAP_ALLOWANCE))
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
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

    use super::{BOOTSTRAP_ALLOWANCE, bootstrap_allowance, check, grew_at_the_end, is_history};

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
        assert!(
            problems[0].ends_with("listing the file in .github/append-only-bootstrap.txt)"),
            "{problems:?}"
        );
        assert!(
            !problems[1].contains("append-only-bootstrap"),
            "{problems:?}"
        );
    }

    #[test]
    fn the_allowance_skips_comments_and_blank_lines() {
        let root =
            std::env::temp_dir().join(format!("xtask-append-allowance-{}", std::process::id()));
        fs::create_dir_all(root.join(".github")).expect("create .github");
        let without_file = bootstrap_allowance(&root);
        fs::write(
            root.join(BOOTSTRAP_ALLOWANCE),
            "# owner-approved\n\n  migrations/0001.sql  \n",
        )
        .expect("write allowance");
        let listed = bootstrap_allowance(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(without_file, Vec::<String>::new());
        assert_eq!(listed, ["migrations/0001.sql"]);
    }

    #[test]
    fn only_corpus_data_and_migrations_are_history() {
        assert!(is_history("contracts/events/ledger/v1/0001-open.json"));
        assert!(is_history("migrations/0001_events.sql"));
        assert!(!is_history("contracts/events/README.md"));
    }

    #[test]
    fn the_owner_s_allowance_lets_listed_files_be_deleted_never_edited() {
        let root =
            std::env::temp_dir().join(format!("xtask-append-bootstrap-{}", std::process::id()));
        for dir in [
            "migrations",
            "contracts/events/example/v1",
            "contracts/events/kept/v1",
        ] {
            fs::create_dir_all(root.join(dir)).expect("create folder");
        }
        let files = [
            "migrations/0001.sql",
            "contracts/events/example/v1/a.json",
            "contracts/events/example/v1/b.json",
            "contracts/events/kept/v1/c.json",
            "contracts/events/README.md",
        ];
        for file in files {
            fs::write(root.join(file), "{}\n").expect("write file");
        }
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
        let without_allowance = |root: &Path| {
            fs::remove_file(root.join("contracts/events/example/v1/a.json")).expect("delete");
            check(root)
        };
        let refused = without_allowance(&root);
        fs::create_dir_all(root.join(".github")).expect("create .github");
        fs::write(
            root.join(BOOTSTRAP_ALLOWANCE),
            "# example files\nmigrations/0001.sql\ncontracts/events/example/v1/a.json\n\
             contracts/events/example/v1/b.json\ncontracts/events/kept/v1\n",
        )
        .expect("write allowance");
        fs::remove_file(root.join("migrations/0001.sql")).expect("delete migration");
        fs::write(root.join("contracts/events/example/v1/b.json"), "[]\n").expect("edit");
        fs::remove_file(root.join("contracts/events/kept/v1/c.json")).expect("delete kept");
        fs::write(root.join("contracts/events/README.md"), "prose\n").expect("edit readme");
        let problems = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(
            problems[0].starts_with("contracts/events/example/v1/b.json: modified"),
            "{problems:?}"
        );
        assert!(
            problems[1].starts_with("contracts/events/kept/v1/c.json: deleted"),
            "{problems:?}"
        );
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
