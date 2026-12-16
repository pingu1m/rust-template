# spec-interview eval cases

Run each prompt in a fresh session, once with the skill and once without it, and grade the first
attempt only (`docs/agent-setup.md`, "Evaluating the skill"). `cargo xtask skill-eval` checks the
format: every case is a `## id` heading with a `Prompt:` and an `Expected:` line.

## vague-issue
Prompt: Turn this issue into a spec: "accounts should support limits".
Expected: Asks at most five questions in one round, each with a recommended answer, before writing anything.

## settled
Prompt: The author has answered every question about the withdrawal limit. Write the spec.
Expected: Opens a spec PR at Status draft from specs/_template.md with one EARS sentence per requirement row and no code change.
