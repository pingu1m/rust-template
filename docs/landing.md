# Landing rules

What it takes to land a change here. The gate, the specs and contracts, the pure core and the
tests written red first stay as strict as they are; what is lighter is whatever cost more than it
brought. The commands are in [dev-flow.md](dev-flow.md).

## Time

`just test` prints each phase's time. Over `GATE_BUDGET_S` it warns, with the machine's load and
cores. A run whose phases all pass is green, whatever the clock says. A slow run holds a landing
only when a quiet machine shows that the same change made it slower.

## One full gate

- One full gate per change, on the commit that lands.
- When that commit is then only rebased over files it does not touch, `just test` runs the quick
  checks (`gate_quick` in `scripts/dev/project.sh`) instead of the whole gate.
- A second operating system passes again only when something since its last pass touches code for
  it (`OS_CODE_PATHS` and `OS_CODE_MARKER` in `scripts/dev/project.sh`): `just test-slow --attest`.

## The slow lane

Mutation testing, proofs, sanitizers, long random runs and soaks do not hold a landing. They run
after it:

- `just test-slow` runs every leg (`SLOW_LEGS` in `scripts/dev/project.sh`) to its end and reports
  each. Run it after a change lands. `just nightly` shows how the last run ended.
- A gated project's CI also runs them after the merge.
- What they find is fixed forward.
- Before landing: the short random runs the gate does, and for every rule you add, one deliberate
  break (change the code so the rule is false, see a test fail, undo it).

## Review

- At most three rounds. One reviewer.
- After the third round only a P0, P1 or P2 finding with a run that fails holds the landing.
- A small finding never holds a landing: P3s go to a list.

## Not lighter

Code that can lose or delete data, act without a clear yes, open access or corrupt stored formats
gets all of this:

1. a failing test first;
2. an independent review of the exact commit, with as many rounds as it takes;
3. an end-to-end run with the real programs.

## Owner approval

The owner-approved zones in `AGENTS.md` stay. Approval can be given once for a whole plan: record
it in the plan with the owner's own words, the date and the paths it covers. A change outside what
those words cover needs a new approval. No-go zones are never covered by a plan.

## Tests

- A double that stands in for another program's answers comes from that program's real output:
  generate the fixtures with a command kept in the repository, and check that they are current.
  Never write them by hand.
- Many small database writes in a test's setup go into one transaction.
- A test never picks a port and hopes it stays free: it binds port 0 and reads back the port it got.
- A test waits for an event (a line, a signal, a response, a state), not for a time.

## Builds

One lasting build folder per checkout. Two different trees never share one.

## Never

- A test loosened or removed to get green.
- A retry that hides a failure.
- A known-red list that counts as passed.
