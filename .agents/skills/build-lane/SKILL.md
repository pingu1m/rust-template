---
name: build-lane
description: Build one lane of work from its brief or plan - read the contract, trace the code before editing, touch only the files the lane owns, keep the tree valid at every commit, check your own work against the real repository, and hand back DONE or BLOCKED with a claims table of commands and exit codes. Use when you are given a brief, plan or issue to implement, especially as one of several parallel lanes.
---

# build-lane

You build one lane. Its brief or plan gives the goal, the non-goals, the files you own and the
checks that say it is done. These rules are what made cheap builders succeed in a 40-lane
adoption (December 2026).

## Before you edit

1. Read the whole brief. Write down each done check and what would prove it.
2. Trace the code it names: handlers, callers, the tests that cover them, the spec rows in
   `specs/`. Search for an existing helper before you write one.
3. Classify the change (`AGENTS.md`): equivalence, same contract, bug fix or new behavior. New
   behavior needs an approved spec first; a bug fix starts with a failing test.
4. Moving a rule with no behavior change? Load `move-rule` too.

## While you build

- Touch only the files you own. A change you need elsewhere goes in your report under "Needs from
  the integrator"; another lane may own that file.
- A rule (a validation, a fold, a mapping) gets one copy, written by the lane the brief names as
  its owner. If your brief doesn't say you own it, call the existing one.
- Commit in small steps, each leaving a tree that builds and passes its tests.
- Never weaken a test, lint, property, proof, baseline or gate to get green. A failing test is
  never a flake: find the cause.
- Splitting a file? Repoint every reference: spec Evidence cells, error-code tables, path
  allow-lists, test registries and rustdoc intra-doc links (`cargo doc` with
  `RUSTDOCFLAGS="-D warnings"` finds the last).
- Two red gate runs in a row: stop and re-plan, don't loop.

## Check your own work

Run this on your final commit, in your own worktree, on the real repository (not a fixture):

1. **Diff against the brief.** For each done check and non-goal, point at the hunk that meets it.
   Look for what is missing, what is extra (out of scope) and what is misunderstood.
2. **More than the happy path.** One neighbouring boundary or failure (empty, limit plus one,
   refused) and one passing control (an input that must behave exactly as before). Where you
   replaced behavior, run old and new on the same inputs.
3. **Tests really ran.** Each test you cite ran (a count above zero for its filter) and asserts
   the specific outcome, not only that nothing panicked.
4. **The gate commands yourself:** `cargo fmt --all --check`, `cargo clippy -p <crate>
   --all-targets -- -D warnings`, `cargo nextest run -p <crate>`, `cargo xtask tidy`,
   `cargo xtask spec-evidence`, and `cargo xtask ci` once at the end. Keep each exit code.
   One heavy build per machine: if another gate runs there, wait.

## Hand back

1. **Status:** `DONE`, or `BLOCKED` with the item, what you tried, what you saw and the smallest
   decision or resource that would unblock it. Finish everything independent of the blocker
   first: an empty run is the worst outcome, a precise BLOCKED with real progress a good one.
   Never guess past a missing fact.
2. **Changes:** files, and the done check each one serves.
3. **Claims:** one row per command you ran on the final commit.

| Claim | Command | Exit code | Evidence line (output tail) |
|---|---|---|---|
| Domain tests pass | `cargo nextest run -p domain` | 0 | `42 tests run: 42 passed` |

Write `unrun` for a command you did not run, and why. Never round "mostly passed" up to passed.

4. **Deviations** from the brief, each with its reason.
