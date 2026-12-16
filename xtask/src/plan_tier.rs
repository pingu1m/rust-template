//! `cargo xtask plan-tier`: a plan written for a cheap implementer carries what it can't work
//! out alone.
//!
//! A plan whose `Tier:` line says `cheap` must have `## Facts`, `## Allowed files`, `## Forbidden`,
//! `## Stop conditions` and `## Completion report` sections and at least one `### Step` heading; every step must hold a
//! "Test first" line and a "Done when" line that runs a type check (`cargo check`, `cargo clippy`
//! or the gate) (plans/README.md, research sp-02). Cheap models follow a plan literally and
//! rarely ask when it is ambiguous, so a missing stop rule or finish line is filled by a guess.
//! Plans for other tiers are not checked. Every Markdown file in `plans/` but its README is a
//! plan, `_template-cheap.md` included.

use std::fs;
use std::path::Path;

use crate::say;

/// The sections a cheap-tier plan needs, each with what it must say; a heading may add words.
const REQUIRED_SECTIONS: [(&str, &str); 5] = [
    ("## Facts", "list the call shapes and paths you checked"),
    ("## Allowed files", "list the files the steps may touch"),
    ("## Forbidden", "list what no step may do"),
    (
        "## Stop conditions",
        "say when the implementer stops and hands back",
    ),
    (
        "## Completion report",
        "ask for DONE or BLOCKED and a claims table of commands with exit codes",
    ),
];

/// Opens one step of a plan.
const STEP_HEADING: &str = "### Step";

/// Commands that type-check the whole workspace: `cargo nextest run` builds only the tests it
/// runs and runs no clippy, so a step finished on it alone can leave the next step red.
const TYPE_CHECKS: [&str; 3] = ["cargo check", "cargo clippy", "cargo xtask ci"];

/// What one step of a cheap-tier plan holds, as far as the check cares.
#[derive(Default)]
struct Step<'a> {
    /// The `### Step` heading line.
    heading: &'a str,
    /// Whether a line names the test written first.
    test_first: bool,
    /// Whether a line says when the step is done.
    done_when: bool,
    /// Whether a Done when line runs one of [`TYPE_CHECKS`].
    type_check: bool,
}

/// Checks every plan in `plans/`.
///
/// # Errors
///
/// Returns every gap, each naming its plan, or an error when `plans/` can't be read.
pub(crate) fn check(root: &Path) -> Result<(), String> {
    let dir = root.join("plans");
    let entries = fs::read_dir(&dir).map_err(|e| format!("read {}: {e}", dir.display()))?;
    let mut plans: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .filter(|path| path.file_name().is_some_and(|name| name != "README.md"))
        .collect();
    plans.sort();
    let mut problems = Vec::new();
    for plan in &plans {
        let text = fs::read_to_string(plan).map_err(|e| format!("read {}: {e}", plan.display()))?;
        let shown = plan
            .strip_prefix(root)
            .unwrap_or(plan)
            .display()
            .to_string();
        for problem in cheap_plan_problems(&text) {
            problems.push(format!("{shown}: {problem}"));
        }
    }
    if problems.is_empty() {
        say(&format!("plan-tier: ok ({} plans)", plans.len()));
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// What a `Tier: cheap` plan lacks, each phrased with its fix; empty for other tiers.
fn cheap_plan_problems(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let cheap = lines.iter().any(|line| {
        line.strip_prefix("Tier:")
            .is_some_and(|tier| tier.trim() == "cheap")
    });
    if !cheap {
        return Vec::new();
    }
    let mut problems: Vec<String> = REQUIRED_SECTIONS
        .iter()
        .filter(|(heading, _)| {
            !lines.iter().any(|line| {
                line.strip_prefix(heading)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
            })
        })
        .map(|(heading, fix)| {
            format!(
                "`Tier: cheap` plan has no `{heading}` section; {fix}, or plan for a higher tier"
            )
        })
        .collect();
    let steps = steps(&lines);
    if steps.is_empty() {
        problems.push(format!("`Tier: cheap` plan has no `{STEP_HEADING}` headings; write each step with its own Done when line, or plan for a higher tier"));
    }
    for step in &steps {
        problems.extend(step_problems(step));
    }
    problems
}

/// Each `### Step` of a plan, read up to the next heading of level 2 or 3.
fn steps<'a>(lines: &[&'a str]) -> Vec<Step<'a>> {
    let mut steps: Vec<Step<'a>> = Vec::new();
    let mut in_step = false;
    for line in lines {
        if line.starts_with(STEP_HEADING) {
            steps.push(Step {
                heading: line,
                ..Step::default()
            });
            in_step = true;
        } else if line.starts_with("## ") || line.starts_with("### ") {
            in_step = false;
        } else if let Some(step) = steps.last_mut().filter(|_| in_step) {
            let lower = line.to_ascii_lowercase();
            step.test_first |= lower.contains("test first");
            if lower.contains("done when") {
                step.done_when = true;
                step.type_check |= TYPE_CHECKS.iter().any(|command| line.contains(command));
            }
        }
    }
    steps
}

/// What one step of a cheap-tier plan lacks, each phrased with its fix.
fn step_problems(step: &Step<'_>) -> Vec<String> {
    let heading = step.heading;
    let mut problems = Vec::new();
    if !step.test_first {
        problems.push(format!(
            "step `{heading}` has no Test first line; give the test file, name and assertions"
        ));
    }
    if !step.done_when {
        problems.push(format!(
            "step `{heading}` has no Done when line; add the command and its expected output"
        ));
    } else if !step.type_check {
        problems.push(format!(
            "step `{heading}` has no type check in its Done when line; `cargo nextest run` builds only the tests it runs and runs no clippy, so add `cargo clippy --workspace --all-targets -- -D warnings` (or `cargo check`, or end with `cargo xtask ci`)"
        ));
    }
    problems
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{cheap_plan_problems, check};

    /// The parts of a complete cheap-tier plan, by name.
    const SECTIONS: [(&str, &str); 6] = [
        (
            "facts",
            "## Facts (verified 2026-12-05)\n\n- `parse` takes one `&str`\n",
        ),
        ("allowed", "## Allowed files\n\n- `xtask/src/x.rs`\n"),
        ("forbidden", "## Forbidden\n\n- No new dependencies\n"),
        (
            "stop",
            "## Stop conditions\n\n- 2 consecutive red gate runs\n",
        ),
        (
            "steps",
            "## Steps\n\n### Step 1: parse\n\n**Test first** (xtask/src/x.rs, `parses`)\n\n\
             **Done when:** `cargo clippy --workspace --all-targets -- -D warnings` passes and \
             `cargo nextest run` prints 1 passed\n\n\
             ### Step 2: render\n\n**Test first** (xtask/src/x.rs, `renders`)\n\n\
             Done when: `cargo xtask ci` passes\n",
        ),
        (
            "report",
            "## Completion report\n\nStatus DONE or BLOCKED, and the claims table.\n",
        ),
    ];

    /// A cheap-tier plan with every required part except those named in `without`.
    fn cheap_plan(without: &[&str]) -> String {
        let parts: Vec<&str> = SECTIONS
            .iter()
            .filter(|(name, _)| !without.contains(name))
            .map(|(_, text)| *text)
            .collect();
        format!(
            "# Plan\n\nTier: cheap\nTier reason: one file\n\n{}",
            parts.join("\n")
        )
    }

    #[test]
    fn a_complete_cheap_tier_plan_passes_and_other_tiers_are_not_checked() {
        assert_eq!(cheap_plan_problems(&cheap_plan(&[])), Vec::<String>::new());
        assert_eq!(
            cheap_plan_problems("# Plan\n\nTier: frontier\n"),
            Vec::<String>::new()
        );
        assert_eq!(
            cheap_plan_problems("# Plan\n\nTier: mid\n\n### Step 1: x\n"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_cheap_tier_plan_without_allowed_files_or_stop_conditions_fails() {
        assert_eq!(
            cheap_plan_problems(&cheap_plan(&["allowed", "stop"])),
            [
                "`Tier: cheap` plan has no `## Allowed files` section; list the files the steps may touch, or plan for a higher tier",
                "`Tier: cheap` plan has no `## Stop conditions` section; say when the implementer stops and hands back, or plan for a higher tier",
            ]
        );
    }

    #[test]
    fn a_cheap_tier_plan_without_a_completion_report_fails() {
        assert_eq!(
            cheap_plan_problems(&cheap_plan(&["report"])),
            [
                "`Tier: cheap` plan has no `## Completion report` section; ask for DONE or BLOCKED and a claims table of commands with exit codes, or plan for a higher tier",
            ]
        );
    }

    #[test]
    fn a_cheap_tier_plan_without_facts_or_forbidden_fails() {
        let plan = cheap_plan(&["facts", "forbidden"]);
        let near_misses = format!("{plan}\n## Factsheet\n\n## Forbiddance\n");
        assert_eq!(
            cheap_plan_problems(&near_misses),
            [
                "`Tier: cheap` plan has no `## Facts` section; list the call shapes and paths you checked, or plan for a higher tier",
                "`Tier: cheap` plan has no `## Forbidden` section; list what no step may do, or plan for a higher tier",
            ]
        );
    }

    #[test]
    fn a_cheap_tier_plan_with_no_steps_fails() {
        assert_eq!(
            cheap_plan_problems(&cheap_plan(&["steps"])),
            [
                "`Tier: cheap` plan has no `### Step` headings; write each step with its own Done when line, or plan for a higher tier"
            ]
        );
    }

    #[test]
    fn a_step_without_a_done_when_line_fails_and_is_named() {
        let plan = cheap_plan(&[]).replace("Done when: `cargo xtask ci` passes", "Run it.");
        let after_next_heading = format!("{plan}\n## Deviations\n\nDone when: never\n");
        assert_eq!(
            cheap_plan_problems(&after_next_heading),
            [
                "step `### Step 2: render` has no Done when line; add the command and its expected output"
            ]
        );
    }

    #[test]
    fn a_step_without_a_test_first_line_fails_and_is_named() {
        let plan = cheap_plan(&[]).replace("**Test first** (xtask/src/x.rs, `renders`)", "");
        let after_next_heading = format!("{plan}\n## Deviations\n\nTest first: never\n");
        assert_eq!(
            cheap_plan_problems(&after_next_heading),
            [
                "step `### Step 2: render` has no Test first line; give the test file, name and assertions"
            ]
        );
    }

    #[test]
    fn a_done_when_line_that_only_runs_tests_fails() {
        let plan = cheap_plan(&[]).replace(
            "`cargo clippy --workspace --all-targets -- -D warnings` passes and ",
            "",
        );
        let check_elsewhere = plan.replace(
            "**Test first** (xtask/src/x.rs, `parses`)",
            "**Test first** (xtask/src/x.rs, `parses`); then run `cargo check`",
        );
        assert_eq!(
            cheap_plan_problems(&check_elsewhere),
            [
                "step `### Step 1: parse` has no type check in its Done when line; `cargo nextest run` builds only the tests it runs and runs no clippy, so add `cargo clippy --workspace --all-targets -- -D warnings` (or `cargo check`, or end with `cargo xtask ci`)"
            ]
        );
    }

    #[test]
    fn cargo_check_clippy_or_the_gate_is_a_type_check() {
        for command in [
            "`cargo check --workspace --all-targets`",
            "`cargo clippy --workspace --all-targets -- -D warnings`",
            "`cargo xtask ci`",
        ] {
            let plan =
                cheap_plan(&[]).replace("`cargo xtask ci` passes", &format!("{command} passes"));
            assert_eq!(
                cheap_plan_problems(&plan),
                Vec::<String>::new(),
                "{command}"
            );
        }
    }

    #[test]
    fn every_plan_but_the_readme_is_checked_and_problems_name_the_file() {
        let root = std::env::temp_dir().join(format!("xtask-plans-{}", std::process::id()));
        fs::create_dir_all(root.join("plans")).expect("create plans");
        fs::write(root.join("plans/README.md"), "Tier: cheap\n").expect("write");
        fs::write(root.join("plans/notes.txt"), "Tier: cheap\n").expect("write");
        fs::write(root.join("plans/_template-cheap.md"), cheap_plan(&[])).expect("write");
        fs::write(root.join("plans/12-x.md"), cheap_plan(&["stop"])).expect("write");
        let failing = check(&root);
        fs::remove_file(root.join("plans/12-x.md")).expect("remove plan");
        let passing = check(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        assert_eq!(
            failing,
            Err("plans/12-x.md: `Tier: cheap` plan has no `## Stop conditions` section; say when the implementer stops and hands back, or plan for a higher tier".to_owned())
        );
        assert_eq!(passing, Ok(()));
    }

    #[test]
    fn every_plan_in_this_repository_and_the_cheap_template_is_complete_for_its_tier() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root");
        let template = fs::read_to_string(root.join("plans/_template-cheap.md"));
        assert!(
            template
                .expect("the cheap template exists")
                .contains("\nTier: cheap\n")
        );
        assert_eq!(check(root), Ok(()));
    }
}
