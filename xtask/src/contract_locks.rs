//! Part of `cargo xtask tidy`: every file copied into `contracts/` from another repository matches
//! the lock beside it.
//!
//! A copy (another service's scenarios, say) sits next to a lock, `<name>.lock.json`, that records
//! where it came from: `source` (the repository), `commit` (the full commit id it was copied at),
//! `path` (the file's path there) and `sha256` (the copy's hash). The copy is the lock's folder plus
//! the file name of `path`. Its SHA-256 must equal the lock's, so a hand edit of a copy fails and
//! every update names its source; the fix is to copy again and update the lock together
//! (`docs/spec-governance.md`, "Copying another repository's contracts"). The sibling
//! typescript-frontend-template runs the same check in `scripts/api-types.ts`. A repository with no
//! lock passes and runs no hasher; with a lock, `shasum` or `sha256sum` must be installed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Everything copied from other repositories lives under here.
const CONTRACTS_DIR: &str = "contracts";

/// The file-name ending of a lock.
const LOCK_SUFFIX: &str = ".lock.json";

/// The fields every lock must have, each a JSON string.
const LOCK_FIELDS: [&str; 4] = ["source", "commit", "path", "sha256"];

/// The length of a full git commit id in hexadecimal.
const COMMIT_LENGTH: usize = 40;

/// The programs that print a file's SHA-256 first on their output line, tried in order: macOS
/// and most Linux images ship `shasum`, the rest `sha256sum`. The doc's copy loop uses `shasum` too.
const HASHERS: &[(&str, &[&str])] = &[("shasum", &["-a", "256"]), ("sha256sum", &[])];

/// One problem per lock that is malformed, names a missing copy, or doesn't match its copy.
pub(crate) fn check(root: &Path) -> Vec<String> {
    let mut locks = Vec::new();
    collect_locks(&root.join(CONTRACTS_DIR), &mut locks);
    locks.sort();
    locks
        .iter()
        .flat_map(|lock| {
            let shown = lock
                .strip_prefix(root)
                .unwrap_or(lock)
                .display()
                .to_string();
            let text = fs::read_to_string(lock).unwrap_or_default();
            lock_problems(root, &shown, &text)
        })
        .collect()
}

/// Every `*.lock.json` file under `dir`; a missing folder has none.
fn collect_locks(dir: &Path, locks: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for path in entries.filter_map(Result::ok).map(|entry| entry.path()) {
        if path.is_dir() {
            collect_locks(&path, locks);
        } else if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(LOCK_SUFFIX))
        {
            locks.push(path);
        }
    }
}

/// Problems with one lock, read from `text`, against the copy beside it.
fn lock_problems(root: &Path, shown: &str, text: &str) -> Vec<String> {
    let fields: Vec<Option<String>> = LOCK_FIELDS
        .iter()
        .map(|field| string_field(text, field))
        .collect();
    let [Some(source), Some(commit), Some(path), Some(sha256)] = fields.as_slice() else {
        return vec![format!(
            "{shown}: needs to be JSON with string fields {}",
            LOCK_FIELDS.join(", ")
        )];
    };
    let mut problems = Vec::new();
    let is_commit =
        commit.len() == COMMIT_LENGTH && commit.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'));
    if !is_commit {
        problems.push(format!(
            "{shown}: `commit` must be a full {COMMIT_LENGTH}-character commit id"
        ));
    }
    let folder = Path::new(shown).parent().unwrap_or_else(|| Path::new(""));
    let name = Path::new(path).file_name().unwrap_or_default();
    let copy = folder.join(name).display().to_string();
    let copy_path = root.join(&copy);
    if !copy_path.is_file() {
        problems.push(format!("{shown}: names `{path}`, but `{copy}` is missing"));
        return problems;
    }
    match sha256_hex(&copy_path) {
        Err(message) => problems.push(format!("{copy}: {message}")),
        Ok(actual) if actual != *sha256 => problems.push(format!(
            "{copy}: SHA-256 {actual} differs from the lock's {sha256}; copy the file from {source}@{commit} and update the lock, never edit the copy"
        )),
        Ok(_) => {}
    }
    problems
}

/// The value of the JSON string field `name` in a flat object, or `None`.
fn string_field(text: &str, name: &str) -> Option<String> {
    let after_key = text.split_once(&format!("\"{name}\""))?.1;
    let after_colon = after_key.trim_start().strip_prefix(':')?;
    let value = after_colon.trim_start().strip_prefix('"')?;
    let end = value.find('"')?;
    Some(value.get(..end)?.to_owned())
}

/// The SHA-256 of the file at `path` in lowercase hexadecimal, from the first hasher installed.
fn sha256_hex(path: &Path) -> Result<String, String> {
    for (program, arguments) in HASHERS {
        let Ok(output) = Command::new(program).args(*arguments).arg(path).output() else {
            continue;
        };
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout);
            return text
                .split_whitespace()
                .next()
                .map(str::to_owned)
                .ok_or_else(|| format!("{program} printed no hash"));
        }
    }
    Err("can't hash it: install shasum or sha256sum".to_owned())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{check, sha256_hex, string_field};

    #[test]
    fn the_hash_is_the_sha256_of_the_file() {
        let root = std::env::temp_dir().join(format!("xtask-locks-hash-{}", std::process::id()));
        fs::create_dir_all(&root).expect("create folder");
        fs::write(root.join("abc"), "abc").expect("write");
        let hash = sha256_hex(&root.join("abc"));
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(
            hash,
            Ok("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".to_owned())
        );
    }

    #[test]
    fn string_fields_are_read_from_a_flat_object() {
        let text = "{\n  \"source\": \"o/r\",\n  \"path\" : \"a/b.scenario\"\n}\n";
        assert_eq!(string_field(text, "source"), Some("o/r".to_owned()));
        assert_eq!(string_field(text, "path"), Some("a/b.scenario".to_owned()));
        assert_eq!(string_field(text, "commit"), None);
    }

    #[test]
    fn a_matching_copy_passes_and_an_edited_missing_or_malformed_one_fails() {
        let root = std::env::temp_dir().join(format!("xtask-locks-{}", std::process::id()));
        let folder = root.join("contracts/stock");
        fs::create_dir_all(&folder).expect("create folder");
        let commit = "0123456789abcdef0123456789abcdef01234567";
        let lock = |path: &str, sha: &str| {
            format!(
                "{{\n  \"source\": \"o/stock-api\",\n  \"commit\": \"{commit}\",\n  \"path\": \"{path}\",\n  \"sha256\": \"{sha}\"\n}}\n"
            )
        };
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        fs::write(folder.join("basic.scenario"), "abc").expect("write copy");
        fs::write(
            folder.join("basic.lock.json"),
            lock("contracts/stock/basic.scenario", abc),
        )
        .expect("write lock");
        let clean = check(&root);
        fs::write(folder.join("basic.scenario"), "edited").expect("edit copy");
        fs::write(
            folder.join("gone.lock.json"),
            lock("contracts/stock/gone.scenario", abc),
        )
        .expect("write lock");
        fs::write(folder.join("bad.lock.json"), "{\"source\": \"o/r\"}").expect("write lock");
        let problems = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(clean, Vec::<String>::new());
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert!(
            problems[0].starts_with("contracts/stock/bad.lock.json: needs to be JSON"),
            "{problems:?}"
        );
        assert!(
            problems[1].starts_with("contracts/stock/basic.scenario: SHA-256 ")
                && problems[1].contains(&format!("copy the file from o/stock-api@{commit}")),
            "{problems:?}"
        );
        assert!(
            problems[2].contains("but `contracts/stock/gone.scenario` is missing"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_short_commit_id_fails() {
        let root = std::env::temp_dir().join(format!("xtask-locks-short-{}", std::process::id()));
        fs::create_dir_all(root.join("contracts")).expect("create folder");
        fs::write(root.join("contracts/x.scenario"), "").expect("write copy");
        fs::write(
            root.join("contracts/x.lock.json"),
            "{\"source\": \"o/r\", \"commit\": \"abc123\", \"path\": \"x.scenario\", \
             \"sha256\": \"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\"}",
        )
        .expect("write lock");
        let problems = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(
            problems,
            ["contracts/x.lock.json: `commit` must be a full 40-character commit id"]
        );
    }

    #[test]
    fn this_repository_s_copies_match_their_locks() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root");
        assert_eq!(check(root), Vec::<String>::new());
    }
}
