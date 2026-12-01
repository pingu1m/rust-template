## What and why

<!-- One or two sentences. Link the issue or spec. -->

## Relation to existing behavior (pick one)

- [ ] **equivalence**: refactor only; behavior must not change
- [ ] **same contract**: new implementation, unchanged spec; properties, contracts and proofs still pass
- [ ] **bug fix**: unchanged outside the defect; a failing test was added first
- [ ] **new behavior**: changes `specs/` and `contracts/` (owner review required)

## Evidence

- [ ] `cargo xtask ci` passes locally
- [ ] New or changed invariants have a property test, and core obligations a Kani harness with `kani::cover!`
- [ ] No gate, property, contract or proof was weakened
