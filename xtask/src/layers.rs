//! `cargo xtask layers`: crate dependencies must point inward, and the core must stay pure.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::say;

/// The parsed `xtask/layers.toml`.
#[derive(Debug, Default)]
struct Policy {
    layers: BTreeMap<String, u32>,
    forbidden: BTreeMap<String, Vec<String>>,
}

/// Checks every crate in `crates/` against `xtask/layers.toml`.
///
/// # Errors
///
/// Returns every violation found, one per line.
pub(crate) fn check(root: &Path) -> Result<(), String> {
    let text = fs::read_to_string(root.join("xtask/layers.toml"))
        .map_err(|e| format!("read layers.toml: {e}"))?;
    let policy = parse(&text);
    let mut problems = Vec::new();
    for crate_name in workspace_crates(root)? {
        let Some(&own_layer) = policy.layers.get(&crate_name) else {
            problems.push(format!("`{crate_name}` has no layer in xtask/layers.toml"));
            continue;
        };
        let direct = dependencies(root, &crate_name, Depth::Direct)?;
        let whole_tree = if policy.forbidden.contains_key(&crate_name) {
            dependencies(root, &crate_name, Depth::WholeTree)?
        } else {
            Vec::new()
        };
        problems.extend(violations(
            &policy,
            &crate_name,
            own_layer,
            &direct,
            &whole_tree,
        ));
    }
    if problems.is_empty() {
        say("layers: ok");
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// The rule breaks of one crate: a direct dependency on a higher layer, or a forbidden crate
/// anywhere in its tree.
fn violations(
    policy: &Policy,
    crate_name: &str,
    own_layer: u32,
    direct: &[String],
    whole_tree: &[String],
) -> Vec<String> {
    let upward = direct.iter().filter_map(|dependency| {
        let layer = *policy.layers.get(dependency)?;
        (layer > own_layer).then(|| {
            format!("`{crate_name}` (layer {own_layer}) depends on `{dependency}` (layer {layer})")
        })
    });
    let forbidden = policy
        .forbidden
        .get(crate_name)
        .into_iter()
        .flatten()
        .filter(|banned| whole_tree.contains(banned))
        .map(|banned| format!("`{crate_name}` reaches forbidden crate `{banned}`"));
    upward.chain(forbidden).collect()
}

/// Reads the `name = number` and `name = ["a", "b"]` lines of the two sections.
fn parse(text: &str) -> Policy {
    let mut policy = Policy::default();
    let mut section = "";
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line.trim_matches(['[', ']']);
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim().to_owned(), value.trim());
        match section {
            "layers" => {
                if let Ok(layer) = value.parse() {
                    policy.layers.insert(key, layer);
                }
            }
            "forbidden" => {
                let names = value.trim_matches(['[', ']']).split(',');
                let names = names
                    .map(|n| n.trim().trim_matches('"').to_owned())
                    .filter(|n| !n.is_empty());
                policy.forbidden.insert(key, names.collect());
            }
            _ => {}
        }
    }
    policy
}

/// The folder names in `crates/`, which are also the crate names.
fn workspace_crates(root: &Path) -> Result<Vec<String>, String> {
    let entries = fs::read_dir(root.join("crates")).map_err(|e| format!("read crates/: {e}"))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("read crates/: {e}"))?;
        if entry.path().join("Cargo.toml").is_file() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}

/// How far down the dependency tree to look.
#[derive(Clone, Copy)]
enum Depth {
    Direct,
    WholeTree,
}

/// The normal and build dependencies of a crate, at the given depth.
fn dependencies(root: &Path, crate_name: &str, depth: Depth) -> Result<Vec<String>, String> {
    let mut command = Command::new("cargo");
    command
        .current_dir(root)
        .args(["tree", "--locked", "-p", crate_name, "-e", "normal,build"]);
    command.args(["--prefix", "none", "--format", "{p}"]);
    if let Depth::Direct = depth {
        command.args(["--depth", "1"]);
    }
    let output = command
        .output()
        .map_err(|e| format!("run cargo tree: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo tree -p {crate_name}: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let names = text
        .lines()
        .skip(1)
        .filter_map(|line| line.split_whitespace().next());
    Ok(names.map(str::to_owned).collect())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use std::fs;

    use super::{Depth, check, dependencies, parse, violations, workspace_crates};

    /// A small policy: two crates share layer 1, so same-layer dependencies can be tested.
    const POLICY: &str =
        "[layers]\ndomain = 1\nmoney = 1\napp = 2\n\n[forbidden]\ndomain = [\"tokio\", \"rand\"]\n";

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| (*name).to_owned()).collect()
    }

    fn repo_root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits in the repo root")
    }

    #[test]
    fn the_policy_file_format_is_read() {
        let policy = parse(POLICY);
        assert_eq!(policy.layers.get("app"), Some(&2));
        assert_eq!(
            policy.forbidden.get("domain"),
            Some(&names(&["tokio", "rand"]))
        );
    }

    #[test]
    fn a_dependency_on_a_higher_layer_is_a_violation() {
        let policy = parse(POLICY);
        let found = violations(&policy, "domain", 1, &names(&["app"]), &[]);
        assert_eq!(found, ["`domain` (layer 1) depends on `app` (layer 2)"]);
        let allowed = violations(&policy, "app", 2, &names(&["domain"]), &[]);
        assert_eq!(allowed, Vec::<String>::new());
        let same_layer = violations(&policy, "domain", 1, &names(&["money"]), &[]);
        assert_eq!(same_layer, Vec::<String>::new());
    }

    #[test]
    fn a_forbidden_crate_anywhere_in_the_tree_is_a_violation() {
        let policy = parse(POLICY);
        let found = violations(&policy, "domain", 1, &[], &names(&["serde", "rand"]));
        assert_eq!(found, ["`domain` reaches forbidden crate `rand`"]);
    }

    #[test]
    fn this_repository_follows_its_layers() {
        assert_eq!(check(repo_root()), Ok(()));
        let cli = dependencies(repo_root(), "cli", Depth::Direct).expect("cargo tree runs");
        assert!(cli.contains(&"app".to_owned()), "{cli:?}");
    }

    #[test]
    fn a_repository_without_a_policy_fails() {
        assert!(check(Path::new("/nonexistent")).is_err());
    }

    #[test]
    fn the_workspace_crates_are_the_folders_with_a_manifest() {
        let root = std::env::temp_dir().join(format!("xtask-layers-crates-{}", std::process::id()));
        for dir in ["crates/beta", "crates/alpha", "crates/notes"] {
            fs::create_dir_all(root.join(dir)).expect("create crate folder");
        }
        for manifest in ["crates/beta/Cargo.toml", "crates/alpha/Cargo.toml"] {
            fs::write(root.join(manifest), "").expect("write manifest");
        }
        let crates = workspace_crates(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(crates, Ok(names(&["alpha", "beta"])));
    }
}
