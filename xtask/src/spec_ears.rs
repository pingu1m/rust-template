//! `cargo xtask spec-ears`: every requirement row in `specs/` is one EARS sentence, and no spec
//! hides open questions.
//!
//! A requirement row is a table row whose first cell is `R<n>`, whatever its Evidence cell says (a
//! `pending:` row too). Its second cell must be one of the EARS forms: ubiquitous
//! (`THE <NAME> SHALL ...`), `WHEN`, `WHILE`, `IF ... THEN`, `WHERE`, or `WHILE` before `WHEN` or
//! `IF`, with the comma before `THE <NAME> SHALL` optional (research sp-03's pattern). It must
//! hold exactly one SHALL and none of the ISO/IEC/IEEE 29148 terms to avoid (whole words, any
//! case). Rule-based checks of this kind are the ones with measured precision (RETA, about 92%
//! precision and 94% recall). A spec may carry at most three `[NEEDS CLARIFICATION` markers
//! outside HTML comments, and none once it is approved. The files spec-evidence skips are skipped
//! here too.

use std::fs;
use std::path::Path;

use crate::{say, spec_evidence};

/// The clause openers in the order EARS allows them: `WHILE`, then `WHEN` or `IF`, then `WHERE`.
const OPENERS: [&[&str]; 3] = [&["WHILE"], &["WHEN", "IF"], &["WHERE"]];

/// The stage after `WHEN` or `IF`, the only clause a `THEN` may close.
const AFTER_TRIGGER: usize = 2;

/// ISO/IEC/IEEE 29148 terms to avoid: each is unmeasurable or hides a second behavior.
const WEAK_WORDS: &[&str] = &[
    "appropriate",
    "adequate",
    "as needed",
    "if possible",
    "etc",
    "and/or",
    "user-friendly",
    "user friendly",
    "fast",
    "quickly",
    "easy",
    "easily",
    "efficient",
    "robust",
    "flexible",
    "approximately",
    "some",
    "several",
    "may",
    "might",
    "should",
    "could",
    "but not limited to",
    "minimise",
    "minimize",
    "maximise",
    "maximize",
    "support",
];

/// Opens an open question; the template's Open questions section gives the format.
const OPEN_QUESTION: &str = "[NEEDS CLARIFICATION";

/// The most open questions a spec may carry, after Spec Kit's limit of three.
const MAX_OPEN_QUESTIONS: usize = 3;

/// The problem for a row that matches no EARS form, with the fix.
const NOT_EARS: &str = "is not one EARS sentence; write it as `WHEN <trigger> THE SYSTEM SHALL <response>` (or the ubiquitous, WHILE, IF … THEN or WHERE form)";

/// The problem for a row that fails the EARS forms because of a list comma before its SHALL.
const LIST_IN_CLAUSE: &str = "is not one EARS sentence; a comma ends the WHEN, IF, WHILE or WHERE clause, so join a list inside one with `or` or `and`";

/// The words a comma may stand before without being a list comma: a clause opener, `THEN` or the
/// `THE` of `THE <NAME> SHALL`.
const AFTER_CLAUSE_COMMA: [&str; 6] = ["WHILE", "WHEN", "IF", "WHERE", "THEN", "THE"];

/// Checks every spec in `specs/`.
///
/// # Errors
///
/// Returns every problem, each naming its file and row, or an error when `specs/` can't be read.
pub(crate) fn check(root: &Path) -> Result<(), String> {
    let problems = review(root)?;
    if problems.is_empty() {
        say("spec-ears: ok");
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// Every problem in every spec, each naming its file and row.
fn review(root: &Path) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    for spec in spec_evidence::spec_files(&root.join("specs"))? {
        let text =
            fs::read_to_string(&spec).map_err(|e| format!("read {}: {e}", spec.display()))?;
        let shown = spec
            .strip_prefix(root)
            .unwrap_or(&spec)
            .display()
            .to_string();
        for (id, requirement) in requirement_rows(&text) {
            for problem in requirement_problems(&requirement) {
                problems.push(format!("{shown}: row `{id}` {problem}"));
            }
        }
        problems.extend(open_question_problem(&shown, &text));
    }
    Ok(problems)
}

/// The `(id, requirement)` of every table row whose first cell is `R<n>`.
fn requirement_rows(text: &str) -> Vec<(String, String)> {
    text.lines()
        .map(str::trim)
        .filter(|line| line.starts_with('|'))
        .map(|line| line.trim_matches('|'))
        .filter_map(|row| {
            let mut cells = row.split('|').map(str::trim);
            let id = cells.next()?.replace('`', "");
            let number = id.strip_prefix('R')?;
            let is_id = !number.is_empty() && number.chars().all(|c| c.is_ascii_digit());
            let requirement = cells.next()?.to_owned();
            is_id.then(|| (id.clone(), requirement))
        })
        .collect()
}

/// What is wrong with one requirement sentence, each phrased with its fix.
fn requirement_problems(text: &str) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut problems = Vec::new();
    if !is_ears(&words) {
        let problem = if has_list_comma(&words) {
            LIST_IN_CLAUSE
        } else {
            NOT_EARS
        };
        problems.push(problem.to_owned());
    }
    let shalls = words
        .iter()
        .filter(|word| {
            word.trim_matches(|c: char| !c.is_alphanumeric())
                .eq_ignore_ascii_case("SHALL")
        })
        .count();
    if shalls > 1 {
        problems.push(format!(
            "has {shalls} SHALL clauses; split it into one row per SHALL"
        ));
    }
    for word in weak_words(text) {
        problems.push(format!(
            "uses the weak word \"{word}\"; give a number or a checkable rule, or drop it"
        ));
    }
    problems
}

/// Whether a comma before the first SHALL sits inside a clause (`a, b`, `a,b`) rather than
/// ending one before the next clause or `THE <NAME> SHALL`.
fn has_list_comma(words: &[&str]) -> bool {
    let before_shall: Vec<&str> = words
        .iter()
        .take_while(|word| !word.eq_ignore_ascii_case("SHALL"))
        .copied()
        .collect();
    before_shall.iter().enumerate().any(|(index, word)| {
        let Some(at) = word.find(',') else {
            return false;
        };
        let next = before_shall.get(index + 1);
        at + 1 < word.len()
            || next.is_some_and(|next| {
                !AFTER_CLAUSE_COMMA
                    .iter()
                    .any(|opener| next.eq_ignore_ascii_case(opener))
            })
    })
}

/// Whether the words are EARS clauses, then `THE <NAME> SHALL`, then a response.
fn is_ears(words: &[&str]) -> bool {
    let Some(shall) = words
        .iter()
        .position(|word| word.eq_ignore_ascii_case("SHALL"))
    else {
        return false;
    };
    let (before, response) = words.split_at(shall);
    let names_system = |name_start: usize| {
        let (head, name) = before.split_at(name_start);
        head.split_last().is_some_and(|(the, clause_words)| {
            the.eq_ignore_ascii_case("THE") && clauses(clause_words, 0)
        }) && name.iter().all(|word| {
            word.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        })
    };
    response.len() > 1 && (1..before.len()).any(names_system)
}

/// Whether `words` are EARS clauses in order, from `stage` of [`OPENERS`] on: each an opener and a
/// body without commas, which may end in one comma; a `WHEN` or `IF` clause may end in `THEN`.
fn clauses(words: &[&str], stage: usize) -> bool {
    let Some((first, rest)) = words.split_first() else {
        return true;
    };
    OPENERS
        .iter()
        .enumerate()
        .skip(stage)
        .any(|(index, openers)| {
            let next = index + 1;
            openers
                .iter()
                .any(|opener| first.eq_ignore_ascii_case(opener))
                && (1..=rest.len()).any(|end| {
                    let (body, after) = rest.split_at(end);
                    let closed_by_then = next == AFTER_TRIGGER
                        && after.split_first().is_some_and(|(then, tail)| {
                            then.eq_ignore_ascii_case("THEN") && clauses(tail, next)
                        });
                    clause_body(body) && (clauses(after, next) || closed_by_then)
                })
        })
}

/// Whether a clause body has no comma, except one that ends it.
fn clause_body(body: &[&str]) -> bool {
    body.split_last().is_some_and(|(last, init)| {
        let last = last.strip_suffix(',').unwrap_or(last);
        !last.is_empty() && !last.contains(',') && init.iter().all(|word| !word.contains(','))
    })
}

/// Each weak word in `text` as written, matched as a whole word in any case.
fn weak_words(text: &str) -> Vec<&str> {
    let lower = text.to_ascii_lowercase();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    WEAK_WORDS
        .iter()
        .filter_map(|weak| {
            lower.match_indices(weak).find_map(|(start, _)| {
                let end = start + weak.len();
                let before = lower[..start].chars().next_back();
                let after = lower[end..].chars().next();
                (!before.is_some_and(is_word) && !after.is_some_and(is_word))
                    .then(|| &text[start..end])
            })
        })
        .collect()
}

/// Too many open questions, or any in an approved spec.
fn open_question_problem(shown: &str, text: &str) -> Option<String> {
    let mut outside_comments = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("<!--") {
        outside_comments.push_str(before);
        rest = after.split_once("-->").map_or("", |(_, tail)| tail);
    }
    outside_comments.push_str(rest);
    let count = outside_comments.matches(OPEN_QUESTION).count();
    if count > MAX_OPEN_QUESTIONS {
        Some(format!(
            "{shown}: {count} `{OPEN_QUESTION}` markers (at most {MAX_OPEN_QUESTIONS}); resolve the rest into requirements, non-goals or assumptions"
        ))
    } else if count > 0 && !spec_evidence::is_draft(text) {
        Some(format!(
            "{shown}: `Status: approved` with {count} `{OPEN_QUESTION}` marker(s); resolve each into a requirement, a non-goal or an assumption, or set `Status: draft`"
        ))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{check, requirement_problems, requirement_rows, review};

    /// The problem a row that matches no EARS form gets.
    const NOT_EARS: &str = "is not one EARS sentence; write it as `WHEN <trigger> THE SYSTEM SHALL <response>` (or the ubiquitous, WHILE, IF … THEN or WHERE form)";

    /// One open question, as a spec writes it.
    const MARKER: &str = "[NEEDS CLARIFICATION: which currency?]";

    /// A spec with one status, the given requirement rows and any lines after the table.
    fn spec(status: &str, rows: &str, after: &str) -> String {
        format!(
            "- **Status:** {status}\n\n| Id | Requirement (EARS) | Evidence |\n|---|---|---|\n{rows}\n{after}\n"
        )
    }

    /// A scratch repository whose `specs/` holds `files`; removed by the caller.
    fn scratch_repo(name: &str, files: &[(&str, String)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("xtask-ears-{name}-{}", std::process::id()));
        fs::create_dir_all(root.join("specs")).expect("create specs");
        for (file, text) in files {
            fs::write(root.join("specs").join(file), text).expect("write spec");
        }
        root
    }

    fn problems_in(name: &str, files: &[(&str, String)]) -> Vec<String> {
        let root = scratch_repo(name, files);
        let found = review(&root);
        fs::remove_dir_all(&root).expect("remove scratch repo");
        found.expect("readable repo")
    }

    #[test]
    fn only_rows_whose_first_cell_is_r_n_are_requirement_rows() {
        let text = "| `R1` | THE SYSTEM SHALL keep a log | `t` |\n\
                    | R12 | WHEN asked THE SYSTEM SHALL answer | `t` |\n\
                    | `replay-matches` | replay reproduces state | `t` |\n\
                    | Rx | not an id | `t` |\n| R | no number | `t` |\n| `R2` |\n";
        assert_eq!(
            requirement_rows(text),
            [
                ("R1".to_owned(), "THE SYSTEM SHALL keep a log".to_owned()),
                (
                    "R12".to_owned(),
                    "WHEN asked THE SYSTEM SHALL answer".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn every_ears_form_passes() {
        for text in [
            "THE SYSTEM SHALL store every accepted event",
            "WHEN a deposit is accepted THE SYSTEM SHALL raise the balance",
            "WHEN a deposit is accepted, THE SYSTEM SHALL raise it by N",
            "WHILE the account is closed THE SYSTEM SHALL reject commands",
            "IF N is 0 THEN THE SYSTEM SHALL reject it with `zero-amount`",
            "IF N is 0, THEN THE SYSTEM SHALL reject it",
            "WHERE a database is configured THE SYSTEM SHALL use it",
            "WHILE open, WHEN close arrives THE SYSTEM SHALL close it",
            "WHILE open, IF N is 0 THEN THE SYSTEM SHALL reject it",
            "WHEN a command arrives THE EVENT_STORE SHALL NOT record a rejection",
            "THE READ-MODEL SHALL list each account",
            "when asked the system shall answer",
        ] {
            assert_eq!(requirement_problems(text), Vec::<String>::new(), "{text}");
        }
    }

    #[test]
    fn a_row_in_no_ears_form_fails_with_the_forms_to_use() {
        for text in [
            "Deposits raise the balance",
            "THE SYSTEM SHALL",
            "WHEN asked THE SYSTEM SHALLS answer",
            "WHEN asked SHALL answer",
            "WHERE a store exists, WHILE open THE SYSTEM SHALL use it",
            "WHERE a store exists, while open THE SYSTEM SHALL use it",
            "WHEN , THE SYSTEM SHALL answer",
            "WHEN asked, SHALL answer",
            "Deposits SHALL log a, b",
            "WHILE open, THEN THE SYSTEM SHALL answer",
            "WHEN asked THE SYSTEM'S STORE SHALL answer",
            "Then WHEN asked THE SYSTEM SHALL answer",
        ] {
            assert_eq!(requirement_problems(text), [NOT_EARS], "{text}");
        }
    }

    #[test]
    fn a_clause_that_lists_things_with_commas_fails_and_names_the_comma() {
        for text in [
            "IF a door number, booking id or length is invalid THEN THE SYSTEM SHALL reject it",
            "WHEN a, b THE SYSTEM SHALL answer",
            "WHEN a,b THE SYSTEM SHALL answer",
        ] {
            assert_eq!(
                requirement_problems(text),
                [
                    "is not one EARS sentence; a comma ends the WHEN, IF, WHILE or WHERE clause, so join a list inside one with `or` or `and`"
                ],
                "{text}"
            );
        }
    }

    #[test]
    fn a_row_with_two_shall_clauses_fails_and_asks_for_a_split() {
        assert_eq!(
            requirement_problems(
                "WHEN close arrives THE SYSTEM SHALL ask and THE SYSTEM SHALL wait"
            ),
            ["has 2 SHALL clauses; split it into one row per SHALL"]
        );
    }

    #[test]
    fn a_weak_word_fails_only_as_a_whole_word() {
        for (word, text) in [
            ("fast", "WHEN asked THE SYSTEM SHALL answer fast"),
            (
                "etc",
                "WHEN asked THE SYSTEM SHALL log the time, user etc. for audit",
            ),
            ("and/or", "WHEN asked THE SYSTEM SHALL log and/or print it"),
            (
                "User-Friendly",
                "THE SYSTEM SHALL show a User-Friendly message",
            ),
            (
                "but not limited to",
                "THE SYSTEM SHALL log, but not limited to, errors",
            ),
        ] {
            assert_eq!(
                requirement_problems(text),
                [format!(
                    "uses the weak word \"{word}\"; give a number or a checkable rule, or drop it"
                )],
                "{text}"
            );
        }
        assert_eq!(
            requirement_problems("THE SYSTEM SHALL keep breakfast orders mayfly_x"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn problems_name_the_file_and_the_row_and_pending_rows_are_checked_too() {
        let rows = "| `R3` | Deposits are fast | `t` |\n\
                    | `R4` | Closing works | pending: property `t2` |";
        assert_eq!(
            problems_in("rows", &[("x.md", spec("approved", rows, ""))]),
            [
                format!("specs/x.md: row `R3` {NOT_EARS}"),
                "specs/x.md: row `R3` uses the weak word \"fast\"; give a number or a checkable rule, or drop it".to_owned(),
                format!("specs/x.md: row `R4` {NOT_EARS}"),
            ]
        );
    }

    #[test]
    fn open_questions_are_at_most_three_and_none_once_approved() {
        let three = [MARKER; 3].join("\n");
        let four = [MARKER; 4].join("\n");
        let comment = "<!-- At most three, each written as [NEEDS CLARIFICATION: <question>]. -->";
        assert_eq!(
            problems_in(
                "questions",
                &[
                    ("approved.md", spec("approved", "", MARKER)),
                    ("commented.md", spec("approved", "", comment)),
                    ("draft.md", spec("draft", "", &three)),
                    ("many.md", spec("draft", "", &four)),
                    (
                        "README.md",
                        spec("approved", "| `R1` | vague | `t` |", MARKER)
                    ),
                    (
                        "_template.md",
                        spec("approved", "| `R1` | vague | `t` |", MARKER)
                    ),
                ],
            ),
            [
                "specs/approved.md: `Status: approved` with 1 `[NEEDS CLARIFICATION` marker(s); resolve each into a requirement, a non-goal or an assumption, or set `Status: draft`",
                "specs/many.md: 4 `[NEEDS CLARIFICATION` markers (at most 3); resolve the rest into requirements, non-goals or assumptions",
            ]
        );
    }

    #[test]
    fn check_passes_on_good_specs_and_fails_with_every_problem() {
        let good = scratch_repo(
            "check-good",
            &[(
                "x.md",
                spec("approved", "| `R1` | THE SYSTEM SHALL log | `t` |", ""),
            )],
        );
        let bad = scratch_repo(
            "check-bad",
            &[("x.md", spec("draft", "| `R1` | vague | `t` |", ""))],
        );
        let passing = check(&good);
        let failing = check(&bad);
        fs::remove_dir_all(&good).expect("remove scratch repo");
        fs::remove_dir_all(&bad).expect("remove scratch repo");
        assert_eq!(passing, Ok(()));
        assert_eq!(failing, Err(format!("specs/x.md: row `R1` {NOT_EARS}")));
    }

    #[test]
    fn a_fresh_copy_of_the_template_passes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root");
        let template = fs::read_to_string(root.join("specs/_template.md")).expect("template");
        assert!(
            template.contains("[NEEDS CLARIFICATION"),
            "the marker is explained"
        );
        let found = problems_in(
            "template",
            &[(
                "domain.md",
                template.replace("draft | approved", "approved"),
            )],
        );
        assert_eq!(found, Vec::<String>::new());
    }

    #[test]
    fn every_requirement_row_in_this_repository_is_ears() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root");
        assert_eq!(check(root), Ok(()));
    }
}
