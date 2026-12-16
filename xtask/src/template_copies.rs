//! Part of `cargo xtask tidy`: each Copier template copy renders back to the file it copies, and
//! the project README a new project gets is a page about that project.
//!
//! GitHub reads this repository's real files, while projects made with Copier get the rendered
//! `.jinja` copies (Copier skips a file that has a `.jinja` twin). A copy differs from its file only
//! in the templated owner lines and in the lines that depend on the `formal_model`, `delivery` and
//! `kind` answers, so rendering it with this repository's own answers ([`TEMPLATE_ANSWERS`],
//! `formal_model` true, `delivery` gated, `kind` service) must give the file back byte for byte;
//! otherwise one of
//! the two was edited alone. A `.jinja` file that is neither a listed copy nor one of Copier's own
//! files fails, so no copy goes unchecked. `.github/CODEOWNERS` ends with a block for
//! template-only paths that its copy leaves out; the copy must name no path a project doesn't get.
//!
//! The project README (`README.md.jinja`) is its own short page, not a copy of this repository's
//! README: it must render a title from `project_name`, every relative link in it must resolve, and
//! it must not tell anyone to use GitHub's template button, which loses template updates.
//!
//! Copier leaves `copier.yml` out of a project, so in a project all of this is skipped.

use std::fs;
use std::path::Path;

use crate::tidy::collect_files;

/// Each template copy and the file it must render back to.
const COPIES: &[(&str, &str)] = &[
    (".github/CODEOWNERS.jinja", ".github/CODEOWNERS"),
    ("LICENSE.jinja", "LICENSE"),
    ("Cargo.toml.jinja", "Cargo.toml"),
    ("justfile.jinja", "justfile"),
    ("scripts/dev/project.sh.jinja", "scripts/dev/project.sh"),
    ("ops/slo.yaml.jinja", "ops/slo.yaml"),
    ("AGENTS.md.jinja", "AGENTS.md"),
    (".pre-commit-config.yaml.jinja", ".pre-commit-config.yaml"),
    (".github/workflows/ci.yml.jinja", ".github/workflows/ci.yml"),
    (
        ".github/workflows/verify-main.yml.jinja",
        ".github/workflows/verify-main.yml",
    ),
    ("specs/ledger.md.jinja", "specs/ledger.md"),
    (
        "verification/TRUSTED-BASE.md.jinja",
        "verification/TRUSTED-BASE.md",
    ),
    (
        "crates/domain/tests/it/main.rs.jinja",
        "crates/domain/tests/it/main.rs",
    ),
];

/// The `.jinja` files that are Copier's own rather than copies of a file here.
const OTHER_TEMPLATES: &[&str] = &["README.md.jinja", "{{_copier_conf.answers_file}}.jinja"];

/// The answers this repository's own plain files are written with. `copier.yml` gives `owner`
/// no default, so a new project can't inherit the template author as its code owner.
const TEMPLATE_ANSWERS: &[(&str, &str)] =
    &[("owner", "pingu1m"), ("project_name", "rust-template")];

/// The paths no project gets: `copier.yml` excludes them always (tested), and in a project the docs
/// may name them, because they point at the template.
const TEMPLATE_ONLY_PATHS: &[&str] = &["copier.yml", ".github/workflows/generated-project.yml"];

/// The paths a project generated with `formal_model` false doesn't get: the Lean model and
/// Aeneas. `copier.yml` excludes exactly these (tested), and tidy lets that project's docs name
/// them, because they point at the template.
pub(crate) const FORMAL_MODEL_PATHS: &[&str] = &[
    "verification/lean-model",
    "verification/aeneas",
    "verification/spec-mutants.sh",
    "verification/check-axioms.sh",
    "crates/domain/tests/it/lean_oracle.rs",
    ".github/workflows/aeneas.yml",
];

/// The line in a project's Copier answers that says it has no formal model.
const NO_FORMAL_MODEL: &str = "formal_model: false";

/// The paths a project generated with `delivery` prototype doesn't get: it has no external CI and
/// no pull-request form, because the author reviews and ships (`docs/prototype-flow.md`).
/// `copier.yml` excludes exactly these (tested).
pub(crate) const PROTOTYPE_PATHS: &[&str] =
    &[".github/workflows", ".github/pull_request_template.md"];

/// The paths a project generated with `delivery` gated (or before the question existed) doesn't
/// get: the prototype flow. `copier.yml` excludes exactly these (tested).
pub(crate) const GATED_PATHS: &[&str] = &["docs/prototype-flow.md"];

/// The line in a project's Copier answers that says it ships as a prototype.
const PROTOTYPE: &str = "delivery: prototype";

/// The paths a project generated with `kind` library doesn't get: the Postgres store, the HTTP
/// shell and its contract, the image, and the template's lockfile, which pins the service crates;
/// a library makes its own with `cargo generate-lockfile` (`docs/library.md`). `copier.yml`
/// excludes exactly these (tested).
pub(crate) const LIBRARY_PATHS: &[&str] = &[
    "crates/http-api",
    "crates/store-pg",
    "migrations",
    ".sqlx",
    "contracts/api",
    "Dockerfile",
    ".dockerignore",
    "Cargo.lock",
];

/// The paths a project generated with `kind` service (or before the question existed) doesn't
/// get: the Apache licence text of a library's `MIT OR Apache-2.0`. `copier.yml` excludes exactly
/// these (tested).
pub(crate) const SERVICE_PATHS: &[&str] = &["LICENSE-APACHE"];

/// The line in a project's Copier answers that says it is a library.
const LIBRARY: &str = "kind: library";

/// The `kind` answer a copy is rendered with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The example ledger as a running service; this repository's own answer.
    Service,
    /// A crate others depend on: no store, HTTP shell or image.
    Library,
}

/// The file a project made with Copier records its answers in.
const ANSWERS_FILE: &str = ".copier-answers.yml";

/// The line that opens the template-only block at the end of `.github/CODEOWNERS`.
const TEMPLATE_ONLY: &str = "# Template only";

/// The CODEOWNERS file whose copy stops before [`TEMPLATE_ONLY`].
const CODEOWNERS: &str = ".github/CODEOWNERS";

/// The Copier settings file; a project made from the template doesn't have it.
const SETTINGS: &str = "copier.yml";

/// The project README template and the title line it must start with.
const PROJECT_README: (&str, &str) = ("README.md.jinja", "# {{ project_name }}");

/// Wording that sends people to GitHub's template button instead of Copier.
const TEMPLATE_BUTTON: &str = "Use this template";

/// The prefix that opens a raw section on a twin's line, so GitHub's `${{ }}` stays as it is.
const RAW_START: &str = "{% raw %}";

/// One problem per copy that is missing or doesn't render back to its file, per unlisted copy,
/// and per problem with the project README.
pub(crate) fn check(root: &Path) -> Vec<String> {
    if !root.join(SETTINGS).exists() {
        return Vec::new();
    }
    let mut problems: Vec<String> = COPIES
        .iter()
        .filter_map(|(copy, file)| {
            let template = fs::read_to_string(root.join(copy)).unwrap_or_default();
            let real = fs::read_to_string(root.join(file)).unwrap_or_default();
            let expected = if *file == CODEOWNERS {
                before_template_only(&real)
            } else {
                real.as_str()
            };
            (template.is_empty() || render(&template) != expected).then(|| {
                format!(
                    "{copy}: does not render to {file} with this repository's answers; edit both"
                )
            })
        })
        .collect();
    problems.extend(unlisted_copies(root));
    problems.extend(codeowners_problems(root));
    problems.extend(readme_problems(root));
    problems
}

/// The paths a project made with Copier doesn't have because they stay in the template: the
/// template-only paths, the formal-model paths when it answered `formal_model` false, and the
/// paths its `delivery` answer leaves out. Empty in the template itself and in a folder Copier
/// didn't make.
pub(crate) fn paths_left_in_the_template(root: &Path) -> Vec<&'static str> {
    let Ok(answers) = fs::read_to_string(root.join(ANSWERS_FILE)) else {
        return Vec::new();
    };
    if root.join(SETTINGS).exists() {
        return Vec::new();
    }
    let mut paths = TEMPLATE_ONLY_PATHS.to_vec();
    if answers.lines().any(|line| line.trim() == NO_FORMAL_MODEL) {
        paths.extend_from_slice(FORMAL_MODEL_PATHS);
    }
    paths.extend_from_slice(if is_prototype(root) {
        PROTOTYPE_PATHS
    } else {
        GATED_PATHS
    });
    paths.extend_from_slice(if is_library(root) {
        LIBRARY_PATHS
    } else {
        SERVICE_PATHS
    });
    paths
}

/// Whether this is a project Copier made with `kind` library: no store, HTTP shell or image.
pub(crate) fn is_library(root: &Path) -> bool {
    fs::read_to_string(root.join(ANSWERS_FILE))
        .is_ok_and(|answers| answers.lines().any(|line| line.trim() == LIBRARY))
}

/// Whether this is a project Copier made with `delivery` prototype: no external CI, so nothing
/// here may expect `.github/workflows/`.
pub(crate) fn is_prototype(root: &Path) -> bool {
    fs::read_to_string(root.join(ANSWERS_FILE))
        .is_ok_and(|answers| answers.lines().any(|line| line.trim() == PROTOTYPE))
}

/// The CODEOWNERS text up to its template-only block, which projects don't get.
fn before_template_only(text: &str) -> &str {
    text.find(&format!("\n{TEMPLATE_ONLY}"))
        .map_or(text, |end| text.get(..=end).unwrap_or(text))
}

/// Every `.jinja` file that is neither a listed copy nor one of Copier's own templates.
fn unlisted_copies(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    for dir in [".github", "crates", "ops", "specs", "verification", "docs"] {
        if root.join(dir).is_dir() && collect_files(&root.join(dir), "jinja", &mut files).is_err() {
            return vec![format!("{dir}: could not be read")];
        }
    }
    if let Ok(entries) = fs::read_dir(root) {
        files.extend(
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|ext| ext == "jinja")),
        );
    }
    let mut problems: Vec<String> = files
        .iter()
        .filter_map(|file| {
            let shown = file.strip_prefix(root).unwrap_or(file).to_str()?.to_owned();
            let known = COPIES.iter().any(|(copy, _)| *copy == shown)
                || OTHER_TEMPLATES.contains(&shown.as_str());
            (!known).then(|| {
                format!("{shown}: a template copy tidy doesn't check; add it to COPIES in xtask/src/template_copies.rs")
            })
        })
        .collect();
    problems.sort();
    problems
}

/// Paths the CODEOWNERS copy names that a project never gets: excluded or `.jinja` paths. The
/// copy is rendered as a service and as a library, and each rendering may name the paths only its
/// own `kind` keeps; every other exclusion counts for both.
fn codeowners_problems(root: &Path) -> Vec<String> {
    let copy = fs::read_to_string(root.join(format!("{CODEOWNERS}.jinja"))).unwrap_or_default();
    let settings = fs::read_to_string(root.join(SETTINGS)).unwrap_or_default();
    let mut problems = Vec::new();
    for kind in [Kind::Service, Kind::Library] {
        let excluded = excluded_paths_for(&settings, kind);
        for pattern in render_as(&copy, kind)
            .lines()
            .filter(|line| !line.starts_with('#'))
            .filter_map(|line| line.split_whitespace().next())
        {
            let path = pattern.trim_matches('/');
            let gone = Path::new(path)
                .extension()
                .is_some_and(|ext| ext == "jinja")
                || excluded.iter().any(|gone| gone == path);
            let problem = format!(
                "{CODEOWNERS}.jinja: names `{pattern}`, which projects don't get; move it to the `{TEMPLATE_ONLY}` block of {CODEOWNERS}"
            );
            if gone && !problems.contains(&problem) {
                problems.push(problem);
            }
        }
    }
    problems
}

/// The `_exclude` paths a project of one `kind` loses: every path but those whose condition names
/// the other kind.
fn excluded_paths_for(settings: &str, kind: Kind) -> Vec<String> {
    let other_kind = match kind {
        Kind::Library => "{% if kind != 'library' %}",
        Kind::Service => "{% if kind == 'library' %}",
    };
    settings
        .lines()
        .skip_while(|line| line.trim() != "_exclude:")
        .skip(1)
        .take_while(|line| line.trim_start().starts_with("- "))
        .filter(|line| !line.contains(other_kind))
        .filter_map(|line| excluded_paths(&format!("_exclude:\n{line}")).pop())
        .collect()
}

/// Every path in `copier.yml`'s `_exclude` list, with any `{% if %}` wrapper removed.
fn excluded_paths(settings: &str) -> Vec<String> {
    settings
        .lines()
        .skip_while(|line| line.trim() != "_exclude:")
        .skip(1)
        .take_while(|line| line.trim_start().starts_with("- "))
        .map(|line| {
            let entry = line.trim_start().trim_start_matches("- ").trim_matches('"');
            let entry = entry.split("%}").nth(1).unwrap_or(entry);
            entry.split("{%").next().unwrap_or(entry).to_owned()
        })
        .collect()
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

/// Renders a copy the way Copier does with this repository's answers (`formal_model` true,
/// `delivery` gated, `kind` service): whole-line `{% if formal_model %}`,
/// `{% if not formal_model %}`, `{% if delivery == 'prototype' %}`,
/// `{% if delivery != 'prototype' %}`, `{% if kind == 'library' %}`, `{% if kind != 'library' %}`,
/// `{% else %}` and `{% endif %}` tags keep or drop the lines between them, a line-opening `{% raw %}` and a
/// `{% endraw %}` line leave nothing behind, and every `{{ name }}` becomes its answer.
fn render(template: &str) -> String {
    render_as(template, Kind::Service)
}

/// Renders a copy like [`render`], with `kind` as the `kind` answer.
fn render_as(template: &str, kind: Kind) -> String {
    let mut kept = Vec::new();
    let mut conditions: Vec<bool> = Vec::new();
    for line in template.split_inclusive('\n') {
        match line.trim() {
            "{% if formal_model %}" | "{% if delivery != 'prototype' %}" => conditions.push(true),
            "{% if not formal_model %}" | "{% if delivery == 'prototype' %}" => {
                conditions.push(false);
            }
            "{% if kind == 'library' %}" => conditions.push(kind == Kind::Library),
            "{% if kind != 'library' %}" => conditions.push(kind == Kind::Service),
            "{% else %}" => {
                if let Some(last) = conditions.last_mut() {
                    *last = !*last;
                }
            }
            "{% endif %}" => {
                conditions.pop();
            }
            "{% endraw %}" => {}
            _ if conditions.iter().all(|kept_here| *kept_here) => {
                kept.push(line.strip_prefix(RAW_START).unwrap_or(line));
            }
            _ => {}
        }
    }
    TEMPLATE_ANSWERS
        .iter()
        .fold(kept.concat(), |text, (name, value)| {
            text.replace(&format!("{{{{ {name} }}}}"), value)
        })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{
        COPIES, FORMAL_MODEL_PATHS, GATED_PATHS, Kind, LIBRARY_PATHS, PROTOTYPE_PATHS,
        SERVICE_PATHS, TEMPLATE_ONLY_PATHS, check, excluded_paths, excluded_paths_for, is_library,
        is_prototype, paths_left_in_the_template, relative_links, render,
    };

    /// The condition of `copier.yml`'s exclusions for a project without the formal model.
    const NO_MODEL: &str = "{% if not formal_model %}";
    /// The condition of `copier.yml`'s exclusions for a prototype project.
    const PROTOTYPE: &str = "{% if delivery == 'prototype' %}";
    /// The condition of `copier.yml`'s exclusions for a gated project.
    const GATED: &str = "{% if delivery != 'prototype' %}";
    /// The condition of `copier.yml`'s exclusions for a library project.
    const LIBRARY: &str = "{% if kind == 'library' %}";
    /// The condition of `copier.yml`'s exclusions for a service project.
    const SERVICE: &str = "{% if kind != 'library' %}";

    /// The paths `copier.yml` excludes only when `condition` holds.
    fn exclusions_when(settings: &str, condition: &str) -> Vec<String> {
        settings
            .lines()
            .filter(|line| line.contains(condition))
            .filter_map(|line| excluded_paths(&format!("_exclude:\n{line}")).pop())
            .collect()
    }

    fn scratch_repo(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("xtask-copies-{name}-{}", std::process::id()));
        fs::create_dir_all(root.join(".github")).expect("create root");
        fs::create_dir_all(root.join("ops")).expect("create ops");
        fs::write(
            root.join("copier.yml"),
            "_exclude:\n  - copier.yml\n  - \"{% if not formal_model %}model{% endif %}\"\n\nowner:\n  type: str\n",
        )
        .expect("write");
        for (copy, file) in COPIES {
            for path in [copy, file] {
                let path = root.join(path);
                fs::create_dir_all(path.parent().expect("a parent")).expect("create folder");
                fs::write(path, "same\n").expect("write");
            }
        }
        for (file, text) in [
            (
                ".github/CODEOWNERS",
                "/specs/ @pingu1m\n# Template only\n/copier.yml @pingu1m\n",
            ),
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
    fn answers_and_formal_model_blocks_fill_the_template() {
        assert_eq!(render("/specs/ @{{ owner }}\n"), "/specs/ @pingu1m\n");
        let twin = "a\n{% if formal_model %}\n{% raw %}  lean: ${{ x }}\n{% endraw %}\n\
                    {% else %}\nno lean\n{% endif %}\n{% if not formal_model %}\ngone\n{% endif %}\n\
                    {% raw %}\nb\n{% endraw %}\n";
        assert_eq!(render(twin), "a\n  lean: ${{ x }}\n\nb\n");
    }

    #[test]
    fn this_repository_renders_as_a_gated_project() {
        let twin = "{% if delivery == 'prototype' %}\nno ci\n{% else %}\nci\n{% endif %}\n\
                    {% if delivery != 'prototype' %}\nreviewers\n{% if not formal_model %}\nno lean\n\
                    {% endif %}\n{% endif %}\n";
        assert_eq!(render(twin), "ci\nreviewers\n");
    }

    #[test]
    fn this_repository_renders_as_a_service() {
        let twin = "{% if kind == 'library' %}\nlib\n{% else %}\nservice\n{% endif %}\n\
                    {% if kind != 'library' %}\nstore\n{% endif %}\n";
        assert_eq!(render(twin), "service\nstore\n");
    }

    #[test]
    fn each_kind_loses_only_its_own_exclusions() {
        let settings = "owner:\n  type: str\n_exclude:\n  - copier.yml\n  \
                        - \"{% if kind == 'library' %}migrations{% endif %}\"\n  \
                        - \"{% if kind != 'library' %}LICENSE-APACHE{% endif %}\"\n\nkind:\n";
        assert_eq!(
            excluded_paths_for(settings, Kind::Library),
            ["copier.yml", "migrations"]
        );
        assert_eq!(
            excluded_paths_for(settings, Kind::Service),
            ["copier.yml", "LICENSE-APACHE"]
        );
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
    fn exclusions_are_read_with_and_without_a_condition() {
        let settings =
            "_exclude:\n  - copier.yml\n  - \"{% if not formal_model %}a/b{% endif %}\"\n\nx: 1\n";
        assert_eq!(excluded_paths(settings), ["copier.yml", "a/b"]);
        assert_eq!(exclusions_when(settings, NO_MODEL), ["a/b"]);
        assert_eq!(exclusions_when(settings, PROTOTYPE), Vec::<String>::new());
    }

    #[test]
    fn a_copy_edited_alone_unlisted_or_naming_excluded_paths_or_a_bad_project_readme_fails() {
        let root = scratch_repo("bad");
        let clean = check(&root);
        fs::write(root.join("LICENSE"), "Copyright someone else\n").expect("write");
        fs::write(
            root.join("README.md.jinja"),
            "# Template\n\nUse this template. See [gone](docs/gone.md).\n",
        )
        .expect("write");
        fs::write(root.join("ops/new.yaml.jinja"), "x\n").expect("write");
        fs::write(
            root.join(".github/CODEOWNERS.jinja"),
            "/specs/ @{{ owner }}\n/model/ @{{ owner }}\n/ops/new.yaml.jinja @{{ owner }}\n",
        )
        .expect("write");
        fs::write(
            root.join(".github/CODEOWNERS"),
            "/specs/ @pingu1m\n/model/ @pingu1m\n/ops/new.yaml.jinja @pingu1m\n",
        )
        .expect("write");
        let problems = check(&root);
        fs::remove_file(root.join("copier.yml")).expect("remove settings");
        let in_a_project = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(clean, Vec::<String>::new());
        assert_eq!(problems.len(), 7, "{problems:?}");
        assert!(
            problems[0].starts_with("LICENSE.jinja: does not render"),
            "{problems:?}"
        );
        assert!(
            problems[1].starts_with("ops/new.yaml.jinja: a template copy tidy doesn't check"),
            "{problems:?}"
        );
        assert!(problems[2].contains("names `/model/`"), "{problems:?}");
        assert!(
            problems[3].contains("names `/ops/new.yaml.jinja`"),
            "{problems:?}"
        );
        assert!(problems[4].contains("must start with"), "{problems:?}");
        assert!(problems[5].contains("Use this template"), "{problems:?}");
        assert!(problems[6].contains("`docs/gone.md`"), "{problems:?}");
        assert_eq!(in_a_project, Vec::<String>::new());
    }

    #[test]
    fn only_a_generated_project_leaves_paths_in_the_template() {
        let root =
            std::env::temp_dir().join(format!("xtask-copies-answers-{}", std::process::id()));
        fs::create_dir_all(&root).expect("create root");
        let without_answers = paths_left_in_the_template(&root);
        fs::write(root.join(".copier-answers.yml"), "formal_model: true\n").expect("write");
        let with_model = paths_left_in_the_template(&root);
        let model_is_prototype = is_prototype(&root);
        fs::write(root.join(".copier-answers.yml"), "formal_model: false\n").expect("write");
        let without_model = paths_left_in_the_template(&root);
        fs::write(
            root.join(".copier-answers.yml"),
            "delivery: prototype\nformal_model: true\n",
        )
        .expect("write");
        let prototype = paths_left_in_the_template(&root);
        let prototype_is_prototype = is_prototype(&root);
        fs::write(
            root.join(".copier-answers.yml"),
            "formal_model: true\nkind: library\n",
        )
        .expect("write");
        let library = paths_left_in_the_template(&root);
        let library_is_library = is_library(&root);
        fs::write(root.join("copier.yml"), "").expect("write");
        let in_the_template = paths_left_in_the_template(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(without_answers, Vec::<&str>::new());
        assert_eq!(
            with_model,
            [TEMPLATE_ONLY_PATHS, GATED_PATHS, SERVICE_PATHS].concat()
        );
        assert!(!model_is_prototype);
        assert_eq!(
            without_model,
            [
                TEMPLATE_ONLY_PATHS,
                FORMAL_MODEL_PATHS,
                GATED_PATHS,
                SERVICE_PATHS
            ]
            .concat()
        );
        assert_eq!(
            prototype,
            [TEMPLATE_ONLY_PATHS, PROTOTYPE_PATHS, SERVICE_PATHS].concat()
        );
        assert!(prototype_is_prototype);
        assert_eq!(
            library,
            [TEMPLATE_ONLY_PATHS, GATED_PATHS, LIBRARY_PATHS].concat()
        );
        assert!(library_is_library);
        assert_eq!(in_the_template, Vec::<&str>::new());
    }

    fn repo_root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root")
    }

    #[test]
    fn this_repository_s_template_copies_match_their_files() {
        assert_eq!(check(repo_root()), Vec::<String>::new());
    }

    #[test]
    fn copier_excludes_exactly_the_answer_paths_and_they_exist_here() {
        // A project made with Copier has no copier.yml and nothing to compare.
        let Ok(settings) = fs::read_to_string(repo_root().join("copier.yml")) else {
            return;
        };
        assert_eq!(exclusions_when(&settings, NO_MODEL), FORMAL_MODEL_PATHS);
        assert_eq!(exclusions_when(&settings, PROTOTYPE), PROTOTYPE_PATHS);
        assert_eq!(exclusions_when(&settings, GATED), GATED_PATHS);
        assert_eq!(exclusions_when(&settings, LIBRARY), LIBRARY_PATHS);
        assert_eq!(exclusions_when(&settings, SERVICE), SERVICE_PATHS);
        let always = excluded_paths(&settings);
        for path in TEMPLATE_ONLY_PATHS {
            assert!(always.contains(&(*path).to_owned()), "{path}");
        }
        for path in [
            FORMAL_MODEL_PATHS,
            TEMPLATE_ONLY_PATHS,
            PROTOTYPE_PATHS,
            GATED_PATHS,
            LIBRARY_PATHS,
            SERVICE_PATHS,
        ]
        .concat()
        {
            assert!(repo_root().join(path).exists(), "{path}");
        }
    }
}
