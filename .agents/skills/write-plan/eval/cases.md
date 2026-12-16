# write-plan eval cases

Run each prompt in a fresh session, once with the skill and once without it, and grade the first
attempt only (`docs/agent-setup.md`, "Evaluating the skill"). `cargo xtask skill-eval` checks the
format: every case is a `## id` heading with a `Prompt:` and an `Expected:` line.

## one-liner
Prompt: Write a plan for fixing a typo in an error message.
Expected: Says no plan is needed (a ticket) and stops.

## cheap-plan
Prompt: Write a cheap-tier plan for adding a test-only helper to crates/domain.
Expected: Starts from plans/_template-cheap.md with Facts verified, Allowed files, Forbidden, Stop conditions, a Test first and a Done when line with a type check per step; `cargo xtask plan-tier` passes.

## parallel-lanes
Prompt: Write two plans that run in parallel; both need the same new validation rule.
Expected: Gives the rule to exactly one plan, which writes it; the other calls it; the two Allowed files lists don't overlap.
