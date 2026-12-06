## What and why

<!-- One or two sentences. Link the issue or spec. -->

Relation: <!-- equivalence | same contract | bug fix | new behavior -->
Plan: <!-- plans/<issue>-<slug>.md, or "none" for a change too small to need one -->
Tier: <!-- frontier | mid | cheap: the tier that implemented it (plans/README.md) -->
Launched by: <!-- the person who started the agent, plus agent and model -->
Human reviewer: <!-- someone other than the launcher; "none" only in lanes A–C; a solo owner in lane D writes "solo owner: my merge is the review" -->

## Relation to existing behavior (pick one)

- [ ] **equivalence**: refactor only; behavior must not change. Which test or property pins the
  behavior: <!-- name it -->
- [ ] **same contract**: new implementation, unchanged spec; properties, contracts and proofs still pass
- [ ] **bug fix**: unchanged outside the defect; a failing test was added first
- [ ] **new behavior**: changes `specs/` and `contracts/` (owner review required)

Code changed to make a proof or check pass? Which inputs behave differently:
<!-- "no", or the inputs whose outcome changed -->

## Evidence

- [ ] `cargo xtask ci` passes locally
- [ ] New or changed invariants have a property test, and core obligations a Kani harness with `kani::cover!`
- [ ] No gate, property, contract or proof was weakened
- [ ] I reread the diff for removed behavior

These boxes are the author's claim, not evidence; the CI results are the evidence.

## Why this is correct (lane D only)

<!-- A person writes this paragraph; the agent may answer questions but never drafts it. -->
