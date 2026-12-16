---
name: move-rule
description: Move a rule from the shell into the pure core (or merge two copies of one rule) with no behavior change - freeze the old code verbatim in a test, compare old and new with property-based differential tests and replay parity, walk the no-behavior-change checklist, then delete the old copy. Use for equivalence work that moves decisions into crates/domain or removes a duplicate rule.
---

# move-rule

A move is an equivalence change: nothing a caller can observe may change. In the Vela adoption
(December 2026) moves succeeded when the lane first froze the old function and compared it with
the new one, and failed when a lane skipped that, compared the frozen copy with a hand-written
table, or froze fields nobody reads. The full recipe is in `docs/large-scale-change.md`
("Moving rules without changing behavior").

## 1. Freeze the oracle

- Copy the old function verbatim into a test file (`tests/it/<rule>_oracle.rs`), with only the
  edits needed to compile there. Don't fix it, tidy it or narrow it.
- Keep only the inputs and outputs the old code reads or writes. A frozen field nobody reads
  needs a dead-code exception and proves nothing: leave it out.
- Never compare the frozen copy with a hand-written table of expected results: that tests test
  code. Compare it with the new code.

## 2. Write the new rule

- Pure, in `crates/domain`: time, ids and permissions come in as arguments; one clock read per
  command stays in the shell and is passed down.
- The shell keeps I/O and loads the same facts in the same order, then calls the core.
- If the rule has two live copies, this lane owns the one copy only if its brief says so.

## 3. Prove parity

- **Differential property:** generate inputs (proptest), run old and new, assert equal results,
  including the error value, not only "both failed".
- **Replay parity:** fold the same recorded or generated event histories through old and new and
  compare every state, including corrupt events that must still be refused.
- Make the generator reach every branch of the old code; a `prop_assert!` that only sees the happy
  path proves the happy path.

## 4. Walk the checklist

Each item below caught a real drift in the adoption. Tick it or say why it does not apply:

- [ ] Error codes, details and precedence (which error wins when two apply).
- [ ] Which checks run on which route (a check that ran on one entry point still runs only there).
- [ ] One clock read per command; ids drawn once.
- [ ] Events: types, order, actor and causation.
- [ ] Receipts and responses, every branch (keyed on the same field as before).
- [ ] Wake or notification targets.
- [ ] Projection rows, including the fields the command does not touch.
- [ ] Store errors propagate as before (none dropped or mapped to success).
- [ ] Replay, including corrupt-event refusals.

## 5. Delete and hand back

Delete the old copy only after parity passes, and keep the oracle test until the next release
proves the move in use. Report as `build-lane` says, with the differential and replay tests in
the claims table. If parity fails, or the move is far bigger than the brief said, stop and report
BLOCKED with the failing input; never adjust the oracle to match.
