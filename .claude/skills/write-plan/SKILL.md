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
`plans/_template-cheap.md`; the `plan-tier` gate fails a cheap plan without Allowed files, Stop
conditions and a Done when line in every step.

## 3. Write it

Write `plans/<issue>-<slug>.md` in the ExecPlan sections of `plans/README.md`. For mid and cheap
plans, apply these rules, each because a smaller model follows the plan literally:

1. **Verify facts before writing.** Read the signatures, types, test names and commands you
   name, and record them under Facts; mark anything unchecked UNVERIFIED and make step 1 check
   it. A wrong fact forces improvisation.
2. **Test first, per step.** Each step opens with the exact test (file, name, assertions). Never
   collect the tests in a final step: a trimmed last step hides every gap before it.
3. **A Done-when command per step** with its expected output, e.g. `cargo nextest run -p domain <test name>`
   prints `3 passed`.
4. **Exact code for fragile logic** (parsing, ids, retries, state transitions, the store's
   version check). Prose is fine for wiring.
5. **A reason for every non-obvious rule**, in one clause, so conflicts are resolved by reason
   and not by guess.
6. **Interfaces per step:** what the step consumes (functions, types, events it calls or reads)
   and what it produces (functions, events, types) for later steps.
7. **No soft words** in step bodies: "about", "similar", "as needed", "etc.", "something like".
   Name the function, file, test and command.
8. **Small steps:** at most about 150 diff lines each.
9. **Deviation protocol:** the plan's Stop conditions and Deviations section (in the cheap
   template) say what to do when a step is wrong; never silently simplify, rename, reorder or skip.
10. **Review focus:** end with up to five inputs the tests don't cover that are most likely to
    bite (the largest amount, an empty history, a retry after a conflict, a closed account), so
    the reviewer knows where to look.

Frontier plans hold only the goal, spec ids, area and the gate command: no step list, no emphasis
words, no rules the spec already states.

## 4. Check before handing off

- [ ] `cargo xtask tidy` passes (paths in the plan exist) and `cargo xtask plan-tier` passes (a
      cheap plan is complete).
- [ ] No two instructions conflict; where they could, the plan says which wins.
- [ ] The completion report asks for each step's Done-when output, each deviation and each test
      weakened or skipped.
