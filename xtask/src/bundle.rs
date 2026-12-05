//! `cargo xtask evidence-bundle name=result ...`: one record of every required CI job.
//!
//! The `gate` job writes `target/evidence/evidence.json`; kani, lean, fuzz and mutants report only a
//! job result. The last CI job passes each required job's result as `name=result` and this command
//! writes `target/evidence/bundle.json`: the commit, every job result and the gate evidence
//! embedded whole. CI attests the bundle, so one signed file says what every required check
//! concluded for the exact commit. The bundle passes only when every listed job succeeded and the
//! gate evidence is present.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use crate::evidence::{git, quote};
use crate::say;

/// Where the `gate` job's evidence lands after CI downloads its artifact.
const GATE_EVIDENCE: &str = "target/evidence/evidence.json";

/// The bundle this command writes, next to the gate evidence.
const BUNDLE: &str = "target/evidence/bundle.json";

/// Every value GitHub Actions reports in `needs.<job>.result`.
const JOB_RESULTS: &[&str] = &["success", "failure", "cancelled", "skipped"];

/// The only job result that counts as passing; a skipped required job produced no evidence.
const PASSING_RESULT: &str = "success";

/// One required job and what GitHub reported for it.
#[derive(Debug, PartialEq, Eq)]
struct JobResult {
    name: String,
    result: String,
}

/// Writes the bundle and fails when any job did not succeed or the gate evidence is missing.
///
/// # Errors
///
/// Returns an error for a malformed argument, a write failure, or a failed bundle.
pub(crate) fn write(root: &Path, arguments: &[String]) -> Result<(), String> {
    let jobs = parse_jobs(arguments)?;
    let gate_evidence = fs::read_to_string(root.join(GATE_EVIDENCE)).ok();
    let commit = git(root, &["rev-parse", "HEAD"]);
    let (json, verdict) = render(&commit, &jobs, gate_evidence.as_deref());
    let path = root.join(BUNDLE);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    fs::write(&path, json).map_err(|e| format!("write {}: {e}", path.display()))?;
    say(&format!("evidence-bundle: wrote {}", path.display()));
    verdict
}

fn parse_jobs(arguments: &[String]) -> Result<Vec<JobResult>, String> {
    if arguments.is_empty() {
        return Err("name at least one job as name=result".to_owned());
    }
    arguments
        .iter()
        .map(|argument| {
            let (name, result) = argument
                .split_once('=')
                .ok_or_else(|| format!("`{argument}` is not name=result"))?;
            if name.is_empty() || !JOB_RESULTS.contains(&result) {
                return Err(format!(
                    "`{argument}`: expected a job name and one of {}",
                    JOB_RESULTS.join(", ")
                ));
            }
            Ok(JobResult {
                name: name.to_owned(),
                result: result.to_owned(),
            })
        })
        .collect()
}

fn render(
    commit: &str,
    jobs: &[JobResult],
    gate_evidence: Option<&str>,
) -> (String, Result<(), String>) {
    let mut problems: Vec<String> = jobs
        .iter()
        .filter(|job| job.result != PASSING_RESULT)
        .map(|job| format!("{} {}", job.name, job.result))
        .collect();
    if gate_evidence.is_none() {
        problems.push(format!("{GATE_EVIDENCE} missing"));
    }
    let mut out = String::from("{\n  \"schema\": \"rust-pr-evidence-bundle/v1-lite\",\n");
    let _ = writeln!(out, "  \"commit\": {},", quote(commit));
    out.push_str("  \"jobs\": [\n");
    for (index, job) in jobs.iter().enumerate() {
        let comma = if index + 1 == jobs.len() { "" } else { "," };
        let _ = writeln!(
            out,
            "    {{ \"name\": {}, \"result\": {} }}{comma}",
            quote(&job.name),
            quote(&job.result)
        );
    }
    let _ = writeln!(
        out,
        "  ],\n  \"gate_evidence\": {},",
        gate_evidence.map_or("null", str::trim)
    );
    let passed = problems.is_empty();
    let _ = write!(
        out,
        "  \"result\": \"{}\"\n}}\n",
        if passed { "passed" } else { "failed" }
    );
    let verdict = if passed {
        Ok(())
    } else {
        Err(format!("bundle failed: {}", problems.join(", ")))
    };
    (out, verdict)
}

#[cfg(test)]
mod tests {
    use super::{JobResult, parse_jobs, render};

    fn jobs(pairs: &[&str]) -> Vec<JobResult> {
        let arguments: Vec<String> = pairs.iter().map(|pair| (*pair).to_owned()).collect();
        parse_jobs(&arguments).expect("valid arguments")
    }

    #[test]
    fn every_job_succeeding_with_gate_evidence_passes() {
        let (json, verdict) = render(
            "abc",
            &jobs(&["gate=success", "kani=success"]),
            Some("{ \"result\": \"passed\" }\n"),
        );
        assert_eq!(verdict, Ok(()));
        assert!(
            json.contains(
                "    { \"name\": \"gate\", \"result\": \"success\" },\n    { \"name\": \"kani\", \"result\": \"success\" }\n  ],"
            ),
            "{json}"
        );
        assert!(json.contains("\"commit\": \"abc\","), "{json}");
        assert!(
            json.contains("\"gate_evidence\": { \"result\": \"passed\" },"),
            "{json}"
        );
        assert!(
            json.trim_end().ends_with("\"result\": \"passed\"\n}"),
            "{json}"
        );
    }

    #[test]
    fn a_failed_or_skipped_job_fails_the_bundle() {
        for result in ["failure", "cancelled", "skipped"] {
            let lean = format!("lean={result}");
            let (json, verdict) = render("abc", &jobs(&["gate=success", &lean]), Some("{}"));
            assert_eq!(verdict, Err(format!("bundle failed: lean {result}")));
            assert!(
                json.trim_end().ends_with("\"result\": \"failed\"\n}"),
                "{json}"
            );
        }
    }

    #[test]
    fn missing_gate_evidence_fails_the_bundle() {
        let (json, verdict) = render("abc", &jobs(&["gate=success"]), None);
        assert!(verdict.is_err());
        assert!(json.contains("\"gate_evidence\": null,"), "{json}");
    }

    #[test]
    fn malformed_arguments_are_rejected() {
        for bad in ["gate", "=success", "gate=green"] {
            assert!(parse_jobs(&[bad.to_owned()]).is_err(), "{bad}");
        }
        assert!(parse_jobs(&[]).is_err());
    }
}
