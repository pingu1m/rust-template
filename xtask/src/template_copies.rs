//! Part of `cargo xtask tidy`: each Copier template copy renders back to the file it copies, and
//! the project README a new project gets is a page about that project.
//!
//! GitHub reads this repository's real `.github/CODEOWNERS`, `LICENSE` and `ops/slo.yaml`, while
//! projects made with Copier get the rendered `.jinja` copies (Copier skips a file that has a
//! `.jinja` twin). A copy differs from its file only in the templated owner lines, so rendering it
//! with this repository's own answers ([`TEMPLATE_ANSWERS`]) must give the file back byte for
//! byte; otherwise one of the two was edited alone.
//!
//! The project README (`README.md.jinja`) is its own short page, not a copy of this repository's
//! README: it must render a title from `project_name`, every relative link in it must resolve, and
//! it must not tell anyone to use GitHub's template button, which loses template updates.
//!
//! Copier leaves `copier.yml` out of a project, so in a project all of this is skipped.

use std::fs;
use std::path::Path;

/// Each template copy and the file it must render back to.
const COPIES: &[(&str, &str)] = &[
    (".github/CODEOWNERS.jinja", ".github/CODEOWNERS"),
    ("LICENSE.jinja", "LICENSE"),
    ("ops/slo.yaml.jinja", "ops/slo.yaml"),
];

/// The answers this repository's own plain files are written with. `copier.yml` gives `owner`
/// no default, so a new project can't inherit the template author as its code owner.
const TEMPLATE_ANSWERS: &[(&str, &str)] =
    &[("owner", "pingu1m"), ("project_name", "rust-template")];

/// The Copier settings file; a project made from the template doesn't have it.
const SETTINGS: &str = "copier.yml";

/// The project README template and the title line it must start with.
const PROJECT_README: (&str, &str) = ("README.md.jinja", "# {{ project_name }}");

/// Wording that sends people to GitHub's template button instead of Copier.
const TEMPLATE_BUTTON: &str = "Use this template";

/// One problem per copy that is missing or doesn't render back to its file, and per problem with
/// the project README.
pub(crate) fn check(root: &Path) -> Vec<String> {
    if !root.join(SETTINGS).exists() {
        return Vec::new();
    }
    let mut problems: Vec<String> = COPIES
        .iter()
        .filter_map(|(copy, file)| {
            let template = fs::read_to_string(root.join(copy)).unwrap_or_default();
            let real = fs::read_to_string(root.join(file)).unwrap_or_default();
            (template.is_empty() || render(&template) != real).then(|| {
                format!(
                    "{copy}: does not render to {file} with this repository's answers; edit both"
                )
            })
        })
        .collect();
    problems.extend(readme_problems(root));
    problems
}

/// Problems with the project README template: its title, its links and the template button.
fn readme_problems(root: &Path) -> Vec<String> {
    let (file, title) = PROJECT_README;
    let text = fs::read_to_string(root.join(file)).unwrap_or_default();
    let mut problems = Vec::new();
    if !text.starts_with(title) {
        problems.push(format!("{file}: must start with `{title}`"));
    }
    if text.contains(TEMPLATE_BUTTON) {
        problems.push(format!(
            "{file}: says \"{TEMPLATE_BUTTON}\"; projects are made with Copier"
        ));
    }
    problems.extend(
        relative_links(&text)
            .filter(|link| !root.join(link).exists())
            .map(|link| format!("{file}: links to `{link}`, which does not exist")),
    );
    problems
}

/// The target of every Markdown link that is a repository path, without its `#anchor`.
fn relative_links(text: &str) -> impl Iterator<Item = &str> {
    text.split("](").skip(1).filter_map(|after| {
        let target = after.split(')').next()?;
        let path = target.split('#').next()?;
        let is_relative = !path.is_empty() && !path.contains("://") && !path.starts_with('/');
        is_relative.then_some(path)
    })
}

/// Replaces every `{{ name }}` with this repository's answer.
fn render(template: &str) -> String {
    TEMPLATE_ANSWERS
        .iter()
        .fold(template.to_owned(), |text, (name, value)| {
            text.replace(&format!("{{{{ {name} }}}}"), value)
        })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{check, relative_links, render};

    fn scratch_repo(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("xtask-copies-{name}-{}", std::process::id()));
        fs::create_dir_all(root.join(".github")).expect("create root");
        fs::create_dir_all(root.join("ops")).expect("create ops");
        fs::write(root.join("copier.yml"), "owner:\n  type: str\n").expect("write");
        for (file, text) in [
            (".github/CODEOWNERS", "/specs/ @pingu1m\n"),
            (".github/CODEOWNERS.jinja", "/specs/ @{{ owner }}\n"),
            ("LICENSE", "Copyright pingu1m\n"),
            ("LICENSE.jinja", "Copyright {{ owner }}\n"),
            ("ops/slo.yaml", "owner: pingu1m\n"),
            ("ops/slo.yaml.jinja", "owner: {{ owner }}\n"),
            (
                "README.md.jinja",
                "# {{ project_name }}\n\nSee [setup](LICENSE#top).\n",
            ),
        ] {
            fs::write(root.join(file), text).expect("write");
        }
        root
    }

    #[test]
    fn answers_fill_the_template() {
        assert_eq!(render("/specs/ @{{ owner }}\n"), "/specs/ @pingu1m\n");
    }

    #[test]
    fn links_are_read_without_anchors_and_urls() {
        let text = "[a](docs/x.md#y) [b](https://e.com) [c](#here) [d](AGENTS.md)";
        assert_eq!(
            relative_links(text).collect::<Vec<_>>(),
            ["docs/x.md", "AGENTS.md"]
        );
    }

    #[test]
    fn a_copy_edited_alone_or_a_bad_project_readme_fails() {
        let root = scratch_repo("bad");
        let clean = check(&root);
        fs::write(root.join("LICENSE"), "Copyright someone else\n").expect("write");
        fs::write(
            root.join("README.md.jinja"),
            "# Template\n\nUse this template. See [gone](docs/gone.md).\n",
        )
        .expect("write");
        let problems = check(&root);
        fs::remove_file(root.join("copier.yml")).expect("remove settings");
        let in_a_project = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(clean, Vec::<String>::new());
        assert_eq!(problems.len(), 4, "{problems:?}");
        assert!(
            problems[0].starts_with("LICENSE.jinja: does not render"),
            "{problems:?}"
        );
        assert!(problems[1].contains("must start with"), "{problems:?}");
        assert!(problems[2].contains("Use this template"), "{problems:?}");
        assert!(problems[3].contains("`docs/gone.md`"), "{problems:?}");
        assert_eq!(in_a_project, Vec::<String>::new());
    }

    #[test]
    fn this_repository_s_template_copies_match_their_files() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root");
        assert_eq!(check(root), Vec::<String>::new());
    }
}
