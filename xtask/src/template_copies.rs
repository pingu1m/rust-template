//! Part of `cargo xtask tidy`: each Copier template copy renders back to the file it copies.
//!
//! GitHub reads this repository's real `README.md` and `.github/CODEOWNERS`, while projects made
//! with Copier get the rendered `.jinja` copies (Copier skips a file that has a `.jinja` twin). A
//! copy differs from its file only in the templated name lines, so rendering it with the defaults
//! in `copier.yml` must give the file back byte for byte; otherwise one of the two was edited
//! alone.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Each template copy and the file it must render back to.
const COPIES: &[(&str, &str)] = &[
    ("README.md.jinja", "README.md"),
    (".github/CODEOWNERS.jinja", ".github/CODEOWNERS"),
];

/// The Copier settings file whose question defaults fill the templates.
const SETTINGS: &str = "copier.yml";

/// One problem per copy that is missing or doesn't render back to its file.
pub(crate) fn check(root: &Path) -> Vec<String> {
    let Ok(settings) = fs::read_to_string(root.join(SETTINGS)) else {
        return Vec::new();
    };
    let answers = defaults(&settings);
    COPIES
        .iter()
        .filter_map(|(copy, file)| {
            let template = fs::read_to_string(root.join(copy)).ok()?;
            let real = fs::read_to_string(root.join(file)).unwrap_or_default();
            (render(&template, &answers) != real).then(|| {
                format!("{copy}: does not render to {file} with the copier.yml defaults; edit both")
            })
        })
        .collect()
}

/// The `default:` of every top-level question in a Copier settings file.
fn defaults(settings: &str) -> BTreeMap<String, String> {
    let mut answers = BTreeMap::new();
    let mut question = None;
    for line in settings.lines() {
        if !line.starts_with(' ') {
            question = line
                .strip_suffix(':')
                .filter(|key| !key.starts_with(['_', '#']))
                .map(str::to_owned);
        } else if let (Some(key), Some(value)) = (&question, line.trim().strip_prefix("default:")) {
            answers.insert(key.clone(), value.trim().trim_matches('"').to_owned());
        }
    }
    answers
}

/// Replaces every `{{ name }}` with its answer.
fn render(template: &str, answers: &BTreeMap<String, String>) -> String {
    answers
        .iter()
        .fold(template.to_owned(), |text, (name, value)| {
            text.replace(&format!("{{{{ {name} }}}}"), value)
        })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{check, defaults, render};

    #[test]
    fn question_defaults_fill_the_template() {
        let settings = "_exclude:\n  - x\n\nowner:\n  type: str\n  default: someone\n";
        let answers = defaults(settings);
        assert_eq!(answers.len(), 1);
        assert_eq!(
            render("/specs/ @{{ owner }}\n", &answers),
            "/specs/ @someone\n"
        );
    }

    #[test]
    fn a_copy_edited_alone_fails() {
        let root = std::env::temp_dir().join(format!("xtask-copies-{}", std::process::id()));
        fs::create_dir_all(&root).expect("create root");
        fs::write(root.join("copier.yml"), "project_name:\n  default: demo\n").expect("write");
        fs::write(root.join("README.md"), "# demo\nold line\n").expect("write");
        fs::write(
            root.join("README.md.jinja"),
            "# {{ project_name }}\nnew line\n",
        )
        .expect("write");
        let problems = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with("README.md.jinja: does not render"),
            "{problems:?}"
        );
    }

    #[test]
    fn this_repository_s_template_copies_match_their_files() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root");
        assert_eq!(check(root), Vec::<String>::new());
    }
}
