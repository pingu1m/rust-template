---
name: write-plan
description: Write the implementation plan for an issue as plans/<issue>-<slug>.md, sized for the tier that will implement it (frontier, mid or cheap), with a Tier line, verified facts, tests first per step, a Done-when command per step, Interfaces and a Review focus list. Use when an issue needs a plan (new behavior, or work across more than one module) or when handing work to a cheaper implementer.
---

# write-plan

## When to use

The triage in `docs/spec-governance.md` says the work needs a plan: new behavior against an
approved spec, or equivalence or same-contract work across more than one module. Also use it
before handing a task to `.claude/agents/implement-cheap.md` or `implement-mid.md`. A clear
one-line change needs no plan; a heavy or wrong plan does worse than none.

## 1. Triage first

- **TICKET**: one obvious change, no plan; say so and stop.
- **SPIKE**: a fact you can't verify without trying; write a plan whose step 1 is the spike, with
  a pass or fail gate, and stop there.
- **PLAN**: everything else; continue.

## 2. Pick the tier

Use the table in `docs/agent-cost.md` (Model routing default). Start the file with:

```text
Tier: frontier | mid | cheap
Tier reason: <one line: why this tier can do it>
```

What each tier's plan must hold is in `plans/README.md` (Tier). For `cheap`, copy
`plans/_template-cheap.md`; the `plan-tier` gate fails a cheap plan without Facts, Allowed files,
Forbidden, Stop conditions and Completion report, or with a step that lacks a Test first line or a Done when line
that runs `cargo clippy`, `cargo check` or the gate.

Re-tier when cheap doesn't fit, even if cheap was asked for: new behavior and the replacement of
the example domain are frontier or mid work, and a cheap plan whose steps exceed about 150 diff
lines, or that carries whole files' contents, becomes `Tier: mid` with that reason
(`plans/README.md`, Re-tier instead of stretching).

## 3. Write it

Write `plans/<issue>-<slug>.md` in the ExecPlan sections of `plans/README.md`. For mid and cheap
plans, apply these rules, each because a smaller model follows the plan literally:

1. **Verify facts before writing.** Read the signatures, types, test names and commands you
   name, and record them under Facts; mark anything unchecked UNVERIFIED and make step 1 check
   it. A wrong fact forces improvisation.
2. **Test first, per step.** Each step opens with the exact test (file, name, assertions). Never
   collect the tests in a final step: a trimmed last step hides every gap before it.
3. **A Done-when command per step** with its expected output, and it includes a type check:
   `cargo clippy --workspace --all-targets -- -D warnings` passes and
   `cargo nextest run -p domain -E 'test(/<test name>/)'` prints `0 failed`, or `cargo xtask ci`.
   Select tests by name and expect `0 failed`, never a count such as `3 passed`: a count breaks
   as soon as the crate holds a test the planner didn't count. Scope a step's format and test
   checks to the step's crate (`cargo fmt -p <crate> --check`), since other crates may hold
   someone else's uncommitted work.
   `cargo nextest run` builds only the tests it runs and runs no clippy, so a step finished on it
   alone can leave the next step red; `plan-tier` fails a cheap step whose Done when line has none.
   Order the steps so the workspace builds after each one. Put `DATABASE_URL=...` and
   `--run-ignored all` in every command whose tests need PostgreSQL; without them those tests are
   skipped and pass.
4. **Exact code for fragile logic** (parsing, ids, retries, state transitions, the store's
   version check). Prose is fine for wiring.
5. **A reason for every non-obvious rule**, in one clause, so conflicts are resolved by reason
   and not by guess.
6. **Interfaces per step:** what the step consumes (functions, types, events it calls or reads)
   and what it produces (functions, events, types) for later steps.
7. **No soft words** in step bodies: "about", "similar", "as needed", "etc.", "something like".
   Name the function, file, test and command.
8. **Small steps:** at most about 150 diff lines each.
9. **Creates and Deletes:** list every file a step creates under `## Creates` and every file it
   deletes under `## Deletes`, one backticked path per bullet, so `cargo xtask tidy` accepts them.
   A file a command regenerates (the OpenAPI document, the `.sqlx/` cache) goes in Allowed files
   and is committed.
10. **Deviation protocol:** the plan's Stop conditions and Deviations section (in the cheap
    template) say what to do when a step is wrong; never silently simplify, rename, reorder or skip.
11. **Review focus:** end with up to five inputs the tests don't cover that are most likely to
    bite (the largest amount, an empty history, a retry after a conflict, a closed account), so
    the reviewer knows where to look.
12. **One owner per file and per rule** when plans run in parallel: Allowed files of two live
    plans never overlap, and each rule (a validation, a fold, a mapping) has exactly one plan that
    writes its one copy; the others call it. Two lanes told to make "the one copy" of a rule
    each made one, in different places.

Frontier plans hold only the goal, spec ids, area and the gate command: no step list, no emphasis
words, no rules the spec already states.

## 4. Check before handing off

- [ ] `cargo xtask tidy` passes: every path in the plan exists, except the files listed in its
      `## Creates` and `## Deletes` sections (one backticked path per bullet). `cargo xtask
      plan-tier` passes (a cheap plan is complete).
- [ ] Every old snippet a Replace or Change quotes was copied from the file and matches it byte
      for byte, line breaks included; replay the plan on a clean checkout if you can.
- [ ] A step's prose and its Change agree (a step that says "docs only" doesn't replace the
      whole file).
- [ ] No two instructions conflict; where they could, the plan says which wins.
- [ ] The completion report asks for each step's Done-when output, each deviation and each test
      weakened or skipped, and goes in the implementer's reply, not the plan file.
