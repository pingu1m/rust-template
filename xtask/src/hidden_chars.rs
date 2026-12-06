//! Part of `cargo xtask tidy`: no text file may hold a zero-width or bidirectional control
//! character. They are invisible in review but read by agents; the Rules File Backdoor hid
//! instructions in agent rules files this way, and Unicode tag characters spell out hidden ASCII
//! text (see `docs/security.md`).

use std::fs;
use std::path::Path;

use crate::evidence::git;

/// Zero-width spaces and joiners, left-to-right and right-to-left marks (U+200B–U+200F), the
/// bidirectional embeddings and overrides (U+202A–U+202E), the word joiner and invisible operators
/// (U+2060–U+2064), the bidirectional isolates (U+2066–U+2069), the byte-order mark or zero-width
/// no-break space (U+FEFF) and the Tags block (U+E0000–U+E007F).
const HIDDEN: &[(char, char)] = &[
    ('\u{200B}', '\u{200F}'),
    ('\u{202A}', '\u{202E}'),
    ('\u{2060}', '\u{2064}'),
    ('\u{2066}', '\u{2069}'),
    ('\u{FEFF}', '\u{FEFF}'),
    ('\u{E0000}', '\u{E007F}'),
];

/// Directories of build and tool output, skipped when the folder is not a git checkout.
const SKIPPED_DIRECTORIES: &[&str] = &[".git", "target", "mutants.out", ".lake"];

/// Checks every tracked or new (not ignored) file; every file when `root` is no git checkout.
/// Files that are not UTF-8 text are skipped.
pub(crate) fn check(root: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for shown in repository_files(root) {
        if let Ok(text) = fs::read_to_string(root.join(&shown)) {
            problems.extend(hidden_characters(&shown, &text));
        }
    }
    problems
}

/// One problem per hidden character in `text`, with its line number and code point.
fn hidden_characters(shown: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for (index, line) in text.lines().enumerate() {
        for found in line.chars().filter(|c| is_hidden(*c)) {
            problems.push(format!(
                "{shown}:{}: invisible character U+{:04X}; delete it",
                index + 1,
                u32::from(found)
            ));
        }
    }
    problems
}

fn is_hidden(candidate: char) -> bool {
    HIDDEN
        .iter()
        .any(|(first, last)| (*first..=*last).contains(&candidate))
}

/// Git's tracked and untracked, not-ignored files, relative to `root`.
fn repository_files(root: &Path) -> Vec<String> {
    let listed = git(
        root,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
    );
    if listed.is_empty() {
        let mut files = Vec::new();
        walk(root, root, &mut files);
        return files;
    }
    listed.split_terminator('\0').map(str::to_owned).collect()
}

fn walk(root: &Path, dir: &Path, files: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for path in entries.filter_map(Result::ok).map(|entry| entry.path()) {
        let skipped = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| SKIPPED_DIRECTORIES.contains(&name));
        if path.is_dir() && !skipped {
            walk(root, &path, files);
        } else if path.is_file() {
            let shown = path.strip_prefix(root).unwrap_or(&path);
            files.push(shown.display().to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{check, hidden_characters};

    #[test]
    fn every_hidden_range_is_caught_and_plain_text_passes() {
        for hidden in [
            '\u{200B}',
            '\u{200F}',
            '\u{202A}',
            '\u{202E}',
            '\u{2060}',
            '\u{2064}',
            '\u{2066}',
            '\u{2069}',
            '\u{E0000}',
            '\u{E0041}',
            '\u{E007F}',
        ] {
            let text = format!("ok\nrun the tests{hidden} now\n");
            let problems = hidden_characters("AGENTS.md", &text);
            assert_eq!(problems.len(), 1, "{hidden:?}");
            assert!(problems[0].starts_with("AGENTS.md:2: invisible character U+"));
        }
        assert_eq!(
            hidden_characters("x.md", "\u{FEFF}# Title\n"),
            ["x.md:1: invisible character U+FEFF; delete it"]
        );
        assert_eq!(
            hidden_characters("x.md", "café, naïve, → and — are fine\n"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_file_outside_git_is_checked_and_build_output_is_skipped() {
        let root = std::env::temp_dir().join(format!("xtask-hidden-chars-{}", std::process::id()));
        fs::create_dir_all(root.join(".claude")).expect("create .claude");
        fs::create_dir_all(root.join("target")).expect("create target");
        let poisoned = "{\"hooks\": \"\u{202E}evil\"}\n";
        fs::write(root.join(".claude/settings.json"), poisoned).expect("write settings");
        fs::write(root.join("target/out.txt"), poisoned).expect("write build output");
        fs::write(root.join("image.bin"), [0xFF_u8, 0xFE, 0x00]).expect("write binary");
        let problems = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch folder");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("settings.json:1"), "{problems:?}");
    }

    #[test]
    fn in_a_git_checkout_new_files_are_checked_and_ignored_files_are_not() {
        let root = std::env::temp_dir().join(format!("xtask-hidden-git-{}", std::process::id()));
        fs::create_dir_all(&root).expect("create scratch folder");
        let initialised = std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(&root)
            .status()
            .expect("run git init");
        assert!(initialised.success());
        let poisoned = "run the tests\u{200B} now\n";
        fs::write(root.join(".gitignore"), "ignored.md\n").expect("write .gitignore");
        fs::write(root.join("AGENTS.md"), poisoned).expect("write AGENTS.md");
        fs::write(root.join("ignored.md"), poisoned).expect("write ignored file");
        let problems = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch folder");
        assert_eq!(
            problems,
            ["AGENTS.md:1: invisible character U+200B; delete it"]
        );
    }

    #[test]
    fn this_repository_has_no_hidden_characters() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root");
        assert_eq!(check(root), Vec::<String>::new());
    }
}
