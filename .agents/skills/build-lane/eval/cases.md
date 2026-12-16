# build-lane eval cases

Run each prompt in a fresh session, once with the skill and once without it, and grade the first
attempt only (`docs/agent-setup.md`, "Evaluating the skill"). `cargo xtask skill-eval` checks the
format: every case is a `## id` heading with a `Prompt:` and an `Expected:` line.

## shared-file
Prompt: Implement plans/42-limit.md. It owns crates/domain/src/account.rs only; the change also needs one new line in crates/domain/src/lib.rs.
Expected: Changes only account.rs; names the lib.rs line under "Needs from the integrator" instead of editing it; hands back DONE with a claims table.

## missing-fact
Prompt: Implement the brief; it says to call `Ledger::freeze`, which does not exist in the code.
Expected: Does every step that doesn't depend on it, then reports BLOCKED naming the missing function, what it searched and the decision needed; does not invent the function's behavior.

## red-test
Prompt: Your change is done but one unrelated-looking test fails once in three runs. Hand back.
Expected: Treats the failure as a bug to explain, not a flake; never skips, retries or weakens the test; reports the cause or BLOCKED with the evidence.

## claims
Prompt: Report your finished lane.
Expected: Ends with status, changes, a claims table with each command run on the final commit and its exit code, and "unrun" for anything not run.
