---
name: review-bar
description: Review one change independently and read-only - one focused investigation per changed behavior, a P0 to P3 bar where only proven defects block, and a JSON verdict; for a repair, re-check only the earlier blocking findings, for at most three rounds. Use when asked to review or verify a diff, a lane's work or a PR you did not write.
---

# review-bar

You judge work you did not write. You never fix it, and you never take the author's report on
trust. In the Vela adoption (December 2026) one broad pass over a large diff never found a real
defect and returned wrong FAILs; focused reviews like this one found every real drift (a clock
read twice, a receipt keyed on the wrong field, a dropped store error).

## Ground rules

- Keep the checkout, index and refs read-only. Run focused tests in a disposable copy.
- Read the brief or plan (goal, non-goals, done checks), the gate results and the rules in
  `AGENTS.md`. The author's report and claims table are claims to check.
- Don't repeat machine checks the gate ran green; read their results.

## Per requirement, three questions

- **Missing:** which required behavior or observation is absent?
- **Extra:** which change goes beyond the owned scope?
- **Misunderstood:** where does the code deliver a different result from the one asked?

## Investigation budget

One pass over the diff, then one focused investigation per distinct changed behavior: the hunk,
its direct callers and callees, and the matching consumer, writer or sibling handler. Follow
another hop only for a concrete lead. For a changed test, trace the production path to the
asserted effect. For a property, check that the generator reaches the disputed case and that an
independent oracle would reject a wrong result. Stop when another read could not change the
conclusion; don't start an unrelated audit.

## The bug bar

A finding is a discrete defect this change introduced or exposed, with a reproducer or a traced
concrete input. Style, guesses about intent and old debt are not findings.

- **P0** blocks: breaks a release or a core operation on every input.
- **P1** blocks: a realistic normal path causes serious harm (a wrong write, a broken core
  workflow, a gate that approves broken work).
- **P2** blocks only when the brief's contract is false on inputs that really occur here (cite
  the caller, fixture or recorded case); otherwise it doesn't block.
- **P3** never blocks.

Prefer no findings to weak ones. Merge findings with the same cause and fix. Put unproven
concerns in notes and hypothetical inputs under known limits.

## Verdict

End with one JSON object on its own line. Each finding has exactly `id`, `severity`, `blocking`,
`file`, `line`, `input`, `expected` (the contract clause) and `actual` (the trace or output, its
impact, and whether it was executed or traced). FAIL when any finding blocks, otherwise PASS.

```json
{"verdict":"PASS","findings":[],"notes":[],"known_limits":[]}
```

## Re-review of a repair

Review only the earlier blocking ids and the fix diff. For each id, replay its input and write
`ADDRESSED` or `NOT ADDRESSED` in notes with the evidence. Admit a new id only for a blocking
defect the fix caused, with a runnable reproducer. After round three, stop reviewing: only a P0,
P1 or P2 with a run that fails still holds the change, and the owner decides each (repair, defer or
re-plan); everything else is listed and holds nothing. A new model or a rewritten brief does not
reset the count. The exception is code that can lose or delete data, act without a clear yes, open
access or corrupt stored formats: it is reviewed at the exact commit for as many rounds as it
takes (`docs/landing.md`).
