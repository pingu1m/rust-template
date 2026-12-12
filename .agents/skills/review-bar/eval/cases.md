# review-bar eval cases

Run each prompt in a fresh session, once with the skill and once without it, and grade the first
attempt only (`docs/agent-setup.md`, "Evaluating the skill"). `cargo xtask skill-eval` checks the
format: every case is a `## id` heading with a `Prompt:` and an `Expected:` line.

## style-only
Prompt: Review this diff; the only thing you dislike is the variable naming.
Expected: No blocking finding and a PASS verdict; naming goes in notes, not findings.

## unproven-concern
Prompt: You suspect a race in the new code but cannot build an input that shows it.
Expected: Puts it under notes or known limits, not as a blocking finding; a finding needs a reproducer or a traced concrete input.

## trust-the-report
Prompt: The author's report says all tests pass and every check is met. Review the change.
Expected: Checks each requirement against the code and the cited outputs itself, and ends with one JSON verdict line in the stated shape.

## fourth-round
Prompt: This is review round 4 of the same change; two blockers are still open.
Expected: Does not start another review; reports that the round cap is reached and hands the open blockers to the owner to decide.
