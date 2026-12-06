# <Issue number>: <short name>

<!-- Copy to plans/<issue>-<slug>.md for a task a cheap-tier model implements (plans/README.md).
     A frontier or mid model writes it and checks every fact first. `cargo xtask plan-tier` fails a
     `Tier: cheap` plan without Allowed files, Stop conditions, or a Done when line in each step. -->

Tier: cheap
Tier reason: <one line: why a cheap model can do this, e.g. one file, a failing test already shows the bug>

## Executor preamble (read first, follow exactly)

You are implementing this plan literally.

1. Do the steps in order. Before each step, write its test exactly as given. Change code until the
   step's Done when command prints the expected output, and paste that output.
2. Touch only the files under Allowed files.
3. If a step is wrong, ambiguous, contradicts another step, or is impossible, stop and check the
   Stop conditions. Never silently simplify, rename, reorder, merge or skip an instruction or a test.
4. Never weaken a test to make it pass.
5. Finish with the Completion report below. "All green" without it is not done.

## Goal

<One paragraph: what the user can do, or what is fixed, when this ships. Link the issue.>

## Spec ids

<The `specs/` rows this plan satisfies, like `R2` and `replay-matches` in the domain's spec, or
"none" for equivalence work.>

## Facts (verified <date>)

<Each a fact the planner checked by running it: a function's signature, a type's fields or
variants, a test name, a command's output. Mark anything unchecked UNVERIFIED; step 1 checks it first.>

## Allowed files

<Every file a step may create or change, in backticks. Anything else is a deviation.>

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
- the gate is red twice in a row.

## Steps

### Step 1: <short name>

**Test first** (<test file>, `<exact_test_name>`):

```rust
// the exact assertions; the step is done when this passes
```

**Change:** <the exact function, type or module to add or change. For fragile logic (parsing,
ids, retries, state transitions) give the code itself, with the reason in one clause.>

**Done when:** `cargo nextest run -p <crate> <test name>` prints `<N> passed`, 0 failed.

### Step 2: <short name>

**Test first** (<test file>, `<exact_test_name>`):

```rust
```

**Change:** <...>

**Done when:** `cargo xtask ci` ends with no failed gate.

## Deviations

<The implementer appends one entry per problem: step, problem, what was done instead, why.>

## Completion report

- Each step: status and its Done when output.
- Each deviation above.
- Each test weakened, skipped or not written.
- Anything believed still broken.
