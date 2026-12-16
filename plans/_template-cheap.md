# <Issue number>: <short name>

<!-- Copy to plans/<issue>-<slug>.md for a task a cheap-tier model implements (plans/README.md).
     A frontier or mid model writes it and checks every fact first. `cargo xtask plan-tier` fails a
     `Tier: cheap` plan without Facts, Allowed files, Forbidden, Stop conditions or Completion
     report, or a step
     without a Test first line and a Done when line that runs `cargo clippy`, `cargo check` or the
     gate. If a step needs more than about 150 diff lines, or the plan has to carry whole files,
     the task is not cheap: write `Tier: mid` with that reason (plans/README.md, Tier). -->

Tier: cheap
Tier reason: <one line: why a cheap model can do this, e.g. one file, a failing test already shows the bug>

## Executor preamble (read first, follow exactly)

You are implementing this plan literally.

1. Do the steps in order. Before each step, write its test exactly as given. Change code until the
   step's Done when command prints the expected output, and paste that output.
2. Touch only the files under Allowed files.
3. If a step is wrong, ambiguous, contradicts another step, or is impossible, stop and check the
   Stop conditions. Never silently simplify, rename, reorder, merge or skip an instruction or a test.
4. Never weaken a test, lint, proof or gate to make it pass.
5. Finish with the Completion report below, written in your reply, not in this file (only
   Deviations is appended here). "All green" without it is not done.
6. The before-stop hook runs clippy and every test, so it can stay red until the last step; each
   step's own Done when command is what tells you the step is done.

## Goal

<One paragraph: what the user can do, or what is fixed, when this ships. Link the issue.>

## Spec ids

<The `specs/` rows this plan satisfies, like `R2` and `replay-matches` in the domain's spec, or
"none" for equivalence work.>

## Facts (verified <date>)

<Each a fact the planner checked by running it: a function's signature, a type's fields or
variants, a test name, a command's output. Mark anything unchecked UNVERIFIED; step 1 checks it first.>

## Creates

<Each file a step creates, one backticked path per bullet. `cargo xtask tidy` accepts these paths
in this plan before they exist; any other missing path fails. Write "none" if no step creates a
file.>

## Deletes

<Each file a step deletes (`git rm <path>`), one backticked path per bullet, or "none".
`cargo xtask tidy` accepts these paths in this plan after they are gone.>

## Allowed files

<Every file a step may create, change or delete, in backticks: the files this plan owns. A file a
command regenerates (the OpenAPI document, the `.sqlx/` query cache) is listed too, and committed.
Anything else is a deviation; a change needed elsewhere goes in the report as "needs from the
integrator". When plans run in parallel, no two list the same file, and each rule (a validation,
a fold, a mapping) is written by exactly one of them; name here the rules this plan owns.>

## Forbidden

- No new dependencies, because dependencies are owner-approved (`AGENTS.md`).
- No edits outside Allowed files.
- Never weaken, skip or delete a test, because a passing gate then proves nothing.
- No renames, because a rename widens the diff beyond what the steps check.

## Stop conditions

Stop, write what happened under Deviations, and hand back when:

- a fact above turns out wrong;
- a file a step names is missing;
- a test cannot be written as the step specifies;
- a step needs a file or a rule another plan owns;
- the gate is red twice in a row. Clearing a cache first (`cargo clean -p <crate>`) and rerunning
  does not count as a red run.

## Steps

<Writing a Done when line: a step whose tests need PostgreSQL puts the variable in the command
and runs the ignored tests
(`DATABASE_URL=postgres://... cargo nextest run -p store-pg --run-ignored all`), since without
them those tests are skipped and pass. Select tests by name and expect `0 failed`, never a count
such as `2 passed`: a count breaks when the crate has tests the planner didn't count. Scope format
and test checks to the step's crate (`cargo fmt -p <crate> --check`): other crates may hold someone
else's uncommitted work. A Change that edits existing text quotes the old text byte for byte,
copied from the file, in a ```text block.>

### Step 1: <short name>

**Test first** (<test file>, `<exact_test_name>`):

```rust
// the exact assertions; the step is done when this passes
```

**Change:** <the exact function, type or module to add or change. For fragile logic (parsing,
ids, retries, state transitions) give the code itself, with the reason in one clause.>

**Interfaces:** consumes <functions, types, events it calls or reads>; produces <functions, types,
events a later step uses>.

**Done when:** `cargo clippy --workspace --all-targets -- -D warnings` passes, `cargo fmt -p <crate> --check`
passes and `cargo nextest run -p <crate> -E 'test(/<test name>/)'` prints `0 failed`. `cargo nextest run` builds only the tests it runs and runs no clippy, so a step done
on it alone leaves the next step a red build or lint.

### Step 2: <short name>

**Test first** (<test file>, `<exact_test_name>`):

```rust
```

**Change:** <...>

**Interfaces:** consumes <...>; produces <...>.

**Done when:** `cargo xtask ci` ends with no failed gate.

## Review focus

<Up to five inputs the tests don't cover that are most likely to bite (the largest amount, an
empty history, a retry after a conflict, a closed account), so the reviewer knows where to look.>

## Deviations

<The implementer appends one entry per problem: step, problem, what was done instead, why.>

## Completion report

<The implementer writes this in its reply, not in this file:>

- Status: DONE, or BLOCKED with the item, what was tried, what was seen and the smallest decision
  or resource that would unblock it (everything independent of it finished first).
- A claims table, one row per command run on the final commit:
  `| Claim | Command | Exit code | Evidence line (output tail) |`; `unrun` for a command not run.
- Each step: status and its Done when output.
- Each deviation above.
- Each test weakened, skipped or not written.
- Anything believed still broken.
