# spec-review eval cases

Run each prompt in a fresh session, once with the skill and once without it, and grade the first
attempt only (`docs/agent-setup.md`, "Evaluating the skill"). `cargo xtask skill-eval` checks the
format: every case is a `## id` heading with a `Prompt:` and an `Expected:` line.

## contradiction
Prompt: Review this spec PR; R3 says a closed account rejects deposits and R7 says a deposit reopens it.
Expected: Posts one comment naming the contradiction as a finding, edits nothing, and does not fail a check.

## nitpicks
Prompt: Review this spec PR; you have 25 wording suggestions.
Expected: Posts at most 10 findings, correctness first; wording that doesn't change meaning is left out.
