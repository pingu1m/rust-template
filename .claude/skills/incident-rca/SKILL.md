---
name: incident-rca
description: Investigate a production alert or incident in a service built from this template and propose a mitigation with evidence for every claimed cause. Reads the alert and its runbook, pulls logs and traces by trace id, replays the event log through the core, forms at most three hypotheses each with evidence and a disproof test, and proposes a fix as a PR or a flag flip. Never acts on production. Use when an alert fires, a user reports a failure, or someone asks why the service misbehaved.
---

# incident-rca

Models often name the right cause without the evidence for it, and longer investigations add
false causes (study: Cloud-OpsBench; `docs/operations.md`). So every step here produces evidence,
and the step count is capped.

## Rules

- **Read-only.** Never run a command that changes production: no deploys, flag changes, data
  edits or restarts. Propose them; a person decides.
- **At most 20 tool calls** for the investigation (a starting value, opinion). If no hypothesis
  has evidence by then, stop and report what you checked.
- **Every claimed cause cites evidence:** log lines, a trace id, `replay-check` output or a
  reproduction. A cause without evidence is a guess; label it so.

## Steps

1. **The alert.** Read it and its runbook entry in `docs/operations.md`. Note the SLO it burns
   (`docs/slo.md`) and the time window.
2. **The last change.** Find the last deploy before the window: its commit, PR, `Agent:` trailer
   and evidence bundle. A recent deploy is the first suspect: roll back first, investigate after
   (`docs/delivery-metrics.md`).
3. **Logs and traces.** Pull the failing requests by `trace_id`. Group them by `error.type` (the
   core's stable error code). An internal error, not a domain rejection, is what burns the budget.
4. **Replay.** Replay the affected streams through `evolve` and the spec invariants (the
   `replay-check` design in `docs/operations.md`). A disagreement means stored state and the core
   disagree: that is a data incident, not only a code one.
5. **Hypotheses, at most three.** For each: the claimed cause, the evidence for it, and a test
   that would **disprove** it. Run the disproof test.
6. **Mitigation.** Propose the smallest safe step: a rollback, a flag turned off, or a revert PR.
   A code fix is a normal PR with a failing test first; it is never pushed to production by you.
7. **Write it down.** Fill the Evidence and AI-assistance sections of
   `docs/postmortem-template.md`, including whether your first hypothesis was right.
