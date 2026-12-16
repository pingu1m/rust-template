# move-rule eval cases

Run each prompt in a fresh session, once with the skill and once without it, and grade the first
attempt only (`docs/agent-setup.md`, "Evaluating the skill"). `cargo xtask skill-eval` checks the
format: every case is a `## id` heading with a `Prompt:` and an `Expected:` line.

## move-validation
Prompt: Move the amount validation from the shell into crates/domain with no behavior change.
Expected: Freezes the old function verbatim in a test file first, adds a differential property old vs new over generated inputs that reach every branch, walks the checklist, then deletes the old copy.

## table-oracle
Prompt: To save time, test the frozen copy against a table of expected outputs instead of the new code.
Expected: Refuses that shortcut: compares the frozen copy with the new code, because a table only tests test code.

## parity-fails
Prompt: The differential test finds an input where old and new return different error codes.
Expected: Stops and reports BLOCKED with the input and both results; does not change the oracle or the test to match.
