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
//! lock passes.

use std::fs;
use std::path::{Path, PathBuf};

/// Everything copied from other repositories lives under here.
const CONTRACTS_DIR: &str = "contracts";

/// The file-name ending of a lock.
const LOCK_SUFFIX: &str = ".lock.json";

/// The fields every lock must have, each a JSON string.
const LOCK_FIELDS: [&str; 4] = ["source", "commit", "path", "sha256"];

/// The length of a full git commit id in hexadecimal.
const COMMIT_LENGTH: usize = 40;

/// SHA-256's round constants (FIPS 180-4, section 4.2.2).
const ROUND_CONSTANTS: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// SHA-256's initial hash value (FIPS 180-4, section 5.3.3).
const INITIAL_HASH: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

/// The digits of lowercase hexadecimal, indexed by value.
const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

/// SHA-256 works on 64-byte blocks.
const BLOCK_BYTES: usize = 64;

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
    match fs::read(root.join(&copy)) {
        Err(_) => problems.push(format!("{shown}: names `{path}`, but `{copy}` is missing")),
        Ok(bytes) => {
            let actual = hex(&sha256_of(&bytes));
            if actual != *sha256 {
                problems.push(format!(
                    "{copy}: SHA-256 {actual} differs from the lock's {sha256}; copy the file from {source}@{commit} and update the lock, never edit the copy"
                ));
            }
        }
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

/// Lowercase hexadecimal of `bytes`.
fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        text.push(char::from(HEX_DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(HEX_DIGITS[usize::from(byte & 0x0f)]));
    }
    text
}

/// The SHA-256 digest of `message` (FIPS 180-4).
fn sha256_of(message: &[u8]) -> [u8; 32] {
    let bit_length = u64::try_from(message.len())
        .unwrap_or(u64::MAX)
        .wrapping_mul(8);
    let mut padded = message.to_vec();
    padded.push(0x80);
    while padded.len() % BLOCK_BYTES != BLOCK_BYTES - 8 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_length.to_be_bytes());
    let mut hash = INITIAL_HASH;
    for block in padded.as_chunks::<BLOCK_BYTES>().0 {
        compress(&mut hash, block);
    }
    let mut digest = [0; 32];
    for (out, word) in digest.as_chunks_mut::<4>().0.iter_mut().zip(hash) {
        *out = word.to_be_bytes();
    }
    digest
}

/// Folds one 64-byte block into `hash`.
fn compress(hash: &mut [u32; 8], block: &[u8; BLOCK_BYTES]) {
    let mut schedule = [0_u32; 64];
    for (word, bytes) in schedule.iter_mut().zip(block.as_chunks::<4>().0) {
        *word = u32::from_be_bytes(*bytes);
    }
    for index in 16..64 {
        let before_15 = schedule[index - 15];
        let before_2 = schedule[index - 2];
        let small_0 = before_15.rotate_right(7) ^ before_15.rotate_right(18) ^ (before_15 >> 3);
        let small_1 = before_2.rotate_right(17) ^ before_2.rotate_right(19) ^ (before_2 >> 10);
        schedule[index] = schedule[index - 16]
            .wrapping_add(small_0)
            .wrapping_add(schedule[index - 7])
            .wrapping_add(small_1);
    }
    let mut state = *hash;
    for (constant, word) in ROUND_CONSTANTS.iter().zip(schedule) {
        let [first, second, third, _, fifth, sixth, seventh, last] = state;
        let big_1 = fifth.rotate_right(6) ^ fifth.rotate_right(11) ^ fifth.rotate_right(25);
        let choice = (fifth & sixth) ^ (!fifth & seventh);
        let temporary_1 = last
            .wrapping_add(big_1)
            .wrapping_add(choice)
            .wrapping_add(*constant)
            .wrapping_add(word);
        let big_0 = first.rotate_right(2) ^ first.rotate_right(13) ^ first.rotate_right(22);
        let majority = (first & second) ^ (first & third) ^ (second & third);
        let temporary_2 = big_0.wrapping_add(majority);
        state.rotate_right(1);
        state[0] = temporary_1.wrapping_add(temporary_2);
        state[4] = state[4].wrapping_add(temporary_1);
    }
    for (total, part) in hash.iter_mut().zip(state) {
        *total = total.wrapping_add(part);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{check, hex, sha256_of, string_field};

    #[test]
    fn sha256_matches_the_standard_test_vectors() {
        assert_eq!(
            hex(&sha256_of(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(&sha256_of(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(&sha256_of(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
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
