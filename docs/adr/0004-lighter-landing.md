# ADR 0004: Proofs and mutation testing run after landing

- **Status:** accepted
- **Date:** 2026-12-22
- **Deciders:** the owner
- **Enforced by:** `.github/workflows/ci.yml` and `verify-main.yml` (what runs when),
  `scripts/dev/` (the slow lane, the quick checks after a rebase, the second OS), and
  [landing.md](../landing.md) for review

## Context

Every check ran while a change waited to land. Mutation testing and proofs took most of the time,
a second full run followed every rebase, and review could go on over small findings. Where the
friction cost more than it found, the rules are adjusted; what protects data, consent, access and
stored formats is not.

## Decision

The landing rules are in [landing.md](../landing.md). In CI, a pull request's `kani` job compiles
the harnesses and its `mutants` job lists the mutants; the proofs, the Lean spec mutation and
mutation testing run after the merge. The required check names are unchanged. `verified` moves when
`ci.yml` passes on main, without waiting for `mutants`.

## Consequences

- A change can land that a proof or a surviving mutant later rejects. It is fixed forward; a red
  `ci.yml` run on main still holds `verified`, and so every deploy.
- A surviving mutant no longer holds a deploy.
- The required `mutants` check proves only that the tool reads the change.
