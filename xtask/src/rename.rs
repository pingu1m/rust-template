//! `cargo xtask rename NAME`: rename the example domain, and every name made from it, in one pass.
//!
//! Run it once in a new project, on a clean working tree, before replacing the example domain. It
//! replaces [`CURRENT_NAME`] in its three spellings (`ledger`, `Ledger`, `LEDGER`; for a `snake_case`
//! name the middle one is CamelCase) in every tracked text file, and moves every tracked path that
//! contains it: the spec, the scenarios, the API contract, the event corpus, the Lean model and
//! the Aeneas proofs, the binaries, environment variables, telemetry names, the image tag and the
//! docs alike, and this file too, so it can run again. The migrations are append-only and name no
//! domain, so they are left alone.
//!
//! Moving the event corpus deletes its old paths, which tidy refuses unless the owner allows it,
//! so the old and the new path of each corpus file are written to
//! [`append_only::BOOTSTRAP_ALLOWANCE`] for the owner to review: the old ones go in this PR, the
//! new ones when the example domain is replaced (`docs/repository-setup.md`).

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::append_only::{self, BOOTSTRAP_ALLOWANCE};
use crate::say;

/// The example domain's name today; this tool rewrites it here as well, so a second run starts
/// from the new name.
const CURRENT_NAME: &str = "ledger";

/// Rust keywords, which can't name a binary module or a test function.
const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut",
    "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true", "type", "unsafe",
    "use", "where", "while",
];

/// Tracked folders the rename leaves alone: applied migrations are history.
const UNTOUCHED: &[&str] = &["migrations/"];

/// The header of the allowance file the rename writes.
const ALLOWANCE_HEADER: &str =
    "# Example files a new project may delete once; owner-approved (xtask/src/append_only.rs).\n";

/// Checks the arguments and the working tree, renames, and says what is left to do.
///
/// # Errors
///
/// Returns an error for a bad name, a dirty working tree, or a failed git command.
pub(crate) fn run(root: &Path, arguments: &[String]) -> Result<(), String> {
    let [name] = arguments else {
        return Err("usage: cargo xtask rename NAME".to_owned());
    };
    if let Some(problem) = name_problem(name, CURRENT_NAME) {
        return Err(problem);
    }
    if !git(root, &["status", "--porcelain"])?.trim().is_empty() {
        return Err("the working tree has changes; commit or stash them first".to_owned());
    }
    let moved = rename(root, CURRENT_NAME, name)?;
    let left = git(root, &["grep", "-il", CURRENT_NAME]).unwrap_or_default();
    let left: Vec<&str> = left.lines().collect();
    say(&format!("renamed `{CURRENT_NAME}` to `{name}`"));
    say(&format!(
        "{} example corpus paths listed in {BOOTSTRAP_ALLOWANCE} for the owner",
        moved.len()
    ));
    say(&format!(
        "files still naming `{CURRENT_NAME}`, to review by hand: {}",
        if left.is_empty() {
            "none".to_owned()
        } else {
            left.join(", ")
        }
    ));
    say("next: `cargo fmt --all`, `cargo xtask ci`, then commit the result as one PR");
    Ok(())
}

/// Why `new` can't replace `old`, or `None` when it can.
fn name_problem(new: &str, old: &str) -> Option<String> {
    let mut characters = new.chars();
    let well_formed = characters.next().is_some_and(|c| c.is_ascii_lowercase())
        && characters.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !well_formed {
        Some(format!(
            "`{new}` is not a lowercase snake_case name (a-z, 0-9, _; starting with a letter)"
        ))
    } else if KEYWORDS.contains(&new) {
        Some(format!("`{new}` is a Rust keyword"))
    } else if new == old {
        Some(format!("the domain is already called `{old}`"))
    } else {
        None
    }
}

/// The three spellings of `name` the repository uses: upper, CamelCase and lower.
fn spellings(name: &str) -> [String; 3] {
    let camel = name
        .split('_')
        .map(|part| {
            let mut letters = part.chars();
            letters.next().map_or_else(String::new, |first| {
                first.to_ascii_uppercase().to_string() + letters.as_str()
            })
        })
        .collect();
    [name.to_ascii_uppercase(), camel, name.to_owned()]
}

/// `text` with every spelling of `old` replaced by the same spelling of `new`.
fn rewrite(text: &str, old: &str, new: &str) -> String {
    spellings(old)
        .iter()
        .zip(spellings(new))
        .fold(text.to_owned(), |text, (before, after)| {
            text.replace(before.as_str(), &after)
        })
}

/// Renames `old` to `new` across the repository at `root`; returns each moved corpus file's old
/// and new path.
fn rename(root: &Path, old: &str, new: &str) -> Result<Vec<String>, String> {
    let tracked = git(root, &["ls-files", "-z"])?;
    let mut moved_corpus = Vec::new();
    for shown in tracked.split('\0').filter(|path| !path.is_empty()) {
        if UNTOUCHED.iter().any(|folder| shown.starts_with(folder)) {
            continue;
        }
        let path = root.join(shown);
        if let Ok(text) = fs::read_to_string(&path) {
            let renamed = rewrite(&text, old, new);
            if renamed != text {
                fs::write(&path, renamed).map_err(|e| format!("write {shown}: {e}"))?;
            }
        }
        let target = rewrite(shown, old, new);
        if target != shown {
            if let Some(parent) = root.join(&target).parent() {
                fs::create_dir_all(parent).map_err(|e| format!("create {target}: {e}"))?;
            }
            git(root, &["mv", shown, &target])?;
            if append_only::is_corpus_file(shown) {
                moved_corpus.extend([shown.to_owned(), target]);
            }
        }
    }
    remove_empty_folders(root)?;
    allow_deletion(root, &moved_corpus)?;
    Ok(moved_corpus)
}

/// Deletes the folders the moves emptied, deepest first; git keeps no empty folders anyway.
fn remove_empty_folders(dir: &Path) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("read {}: {e}", dir.display()))?;
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let skipped = path
            .file_name()
            .is_some_and(|name| name == ".git" || name == "target");
        if path.is_dir() && !skipped {
            remove_empty_folders(&path)?;
            let is_empty = fs::read_dir(&path).is_ok_and(|mut rest| rest.next().is_none());
            if is_empty {
                fs::remove_dir(&path).map_err(|e| format!("remove {}: {e}", path.display()))?;
            }
        }
    }
    Ok(())
}

/// Appends `paths` to the owner's allowance file, creating it with a header if needed.
fn allow_deletion(root: &Path, paths: &[String]) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    let allowance = root.join(BOOTSTRAP_ALLOWANCE);
    if let Some(parent) = allowance.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    let mut text = fs::read_to_string(&allowance).unwrap_or_else(|_| ALLOWANCE_HEADER.to_owned());
    for path in paths {
        text.push_str(path);
        text.push('\n');
    }
    fs::write(&allowance, text).map_err(|e| format!("write {BOOTSTRAP_ALLOWANCE}: {e}"))
}

/// Git's stdout, or an error naming the command when it fails.
fn git(root: &Path, arguments: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(arguments)
        .current_dir(root)
        .output()
        .map_err(|e| format!("git {}: {e}", arguments.join(" ")))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(format!(
            "git {}: {}",
            arguments.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::{CURRENT_NAME, name_problem, remove_empty_folders, rewrite, run, spellings};
    use crate::append_only::BOOTSTRAP_ALLOWANCE;

    /// A name for the tests to rename to, different from whatever the domain is called now.
    fn other_name() -> &'static str {
        if CURRENT_NAME == "orbit" {
            "comet"
        } else {
            "orbit"
        }
    }

    fn git(root: &Path, arguments: &[&str]) {
        let status = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(arguments)
            .current_dir(root)
            .status()
            .expect("git runs");
        assert!(status.success(), "git {arguments:?}");
    }

    /// A committed scratch repository holding every kind of file the rename handles.
    fn scratch_repo(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("xtask-rename-{name}-{}", std::process::id()));
        let [upper, camel, lower] = spellings(CURRENT_NAME);
        let files = [
            (format!("specs/{lower}.md"), format!("# Spec: {lower}\n")),
            (
                format!("contracts/events/{lower}/v1/0001.json"),
                "{}\n".to_owned(),
            ),
            (
                format!("contracts/events/{lower}/README.md"),
                format!("{lower}\n"),
            ),
            (
                format!("verification/{camel}Model.lean"),
                format!("import {camel}Model.Model\n"),
            ),
            (
                "crates/http-api/src/main.rs".to_owned(),
                format!("const LISTEN: &str = \"{upper}_LISTEN\"; // {lower}-http\n"),
            ),
            (
                "migrations/0001_events.sql".to_owned(),
                format!("-- {lower}\n"),
            ),
        ];
        for (path, text) in &files {
            let path = root.join(path);
            fs::create_dir_all(path.parent().expect("a parent")).expect("create folder");
            fs::write(path, text).expect("write file");
        }
        git(&root, &["init", "--quiet"]);
        git(&root, &["add", "."]);
        git(&root, &["commit", "--quiet", "-m", "base"]);
        root
    }

    #[test]
    fn emptied_folders_go_but_git_and_build_output_are_left_alone() {
        let root = std::env::temp_dir().join(format!("xtask-rename-empty-{}", std::process::id()));
        for dir in ["moved/away", ".git/refs/empty", "target/empty", "kept"] {
            fs::create_dir_all(root.join(dir)).expect("create folder");
        }
        fs::write(root.join("kept/file.txt"), "x\n").expect("write file");
        let removed = remove_empty_folders(&root);
        let left: Vec<bool> = ["moved", ".git/refs/empty", "target/empty", "kept/file.txt"]
            .iter()
            .map(|path| root.join(path).exists())
            .collect();
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(removed, Ok(()));
        assert_eq!(left, [false, true, true, true]);
    }

    #[test]
    fn a_name_must_be_snake_case_new_and_not_a_keyword() {
        assert_eq!(name_problem("usage_meter", CURRENT_NAME), None);
        for bad in ["Meter", "2fast", "usage-meter", "", "type"] {
            assert!(name_problem(bad, CURRENT_NAME).is_some(), "{bad}");
        }
        assert!(name_problem(CURRENT_NAME, CURRENT_NAME).is_some());
    }

    #[test]
    fn every_spelling_is_replaced_by_the_same_spelling() {
        assert_eq!(
            spellings("usage_meter"),
            ["USAGE_METER", "UsageMeter", "usage_meter"]
        );
        let [upper, camel, lower] = spellings(CURRENT_NAME);
        let text = format!("{upper}_LISTEN {camel}Model {lower}-http");
        assert_eq!(
            rewrite(&text, CURRENT_NAME, "usage_meter"),
            "USAGE_METER_LISTEN UsageMeterModel usage_meter-http"
        );
    }

    #[test]
    fn the_rename_moves_paths_rewrites_text_and_lists_the_corpus_for_the_owner() {
        let root = scratch_repo("whole");
        let new = other_name();
        let [new_upper, new_camel, _] = spellings(new);
        let outcome = run(&root, &[new.to_owned()]);
        let read = |path: &str| fs::read_to_string(root.join(path)).unwrap_or_default();
        let spec = read(&format!("specs/{new}.md"));
        let lean = read(&format!("verification/{new_camel}Model.lean"));
        let main = read("crates/http-api/src/main.rs");
        let migration = read("migrations/0001_events.sql");
        let allowance = read(BOOTSTRAP_ALLOWANCE);
        let old_corpus = root.join(format!("contracts/events/{CURRENT_NAME}"));
        let old_corpus_gone = !old_corpus.exists();
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(outcome, Ok(()));
        assert_eq!(spec, format!("# Spec: {new}\n"));
        assert_eq!(lean, format!("import {new_camel}Model.Model\n"));
        assert!(main.contains(&format!("\"{new_upper}_LISTEN\"")), "{main}");
        assert!(main.contains(&format!("{new}-http")), "{main}");
        assert_eq!(migration, format!("-- {CURRENT_NAME}\n"));
        assert!(old_corpus_gone, "the emptied folder is removed");
        let listed: Vec<&str> = allowance.lines().filter(|l| !l.starts_with('#')).collect();
        assert_eq!(
            listed,
            [
                format!("contracts/events/{CURRENT_NAME}/v1/0001.json"),
                format!("contracts/events/{new}/v1/0001.json"),
            ]
        );
    }

    #[test]
    fn a_dirty_tree_or_a_bad_name_renames_nothing() {
        let root = scratch_repo("dirty");
        let bad_name = run(&root, &["Not-A-Name".to_owned()]);
        fs::write(root.join("untracked.txt"), "x\n").expect("write");
        let dirty = run(&root, &[other_name().to_owned()]);
        let spec_kept = root.join(format!("specs/{CURRENT_NAME}.md")).exists();
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert!(bad_name.is_err(), "{bad_name:?}");
        let dirty = dirty.expect_err("a dirty tree is refused");
        assert!(dirty.contains("working tree has changes"), "{dirty}");
        assert!(spec_kept);
        assert!(run(Path::new("/nonexistent"), &[]).is_err());
    }
}
