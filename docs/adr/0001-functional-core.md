# ADR 0001: A pure functional core, an imperative shell, and human-owned contracts

- **Status:** accepted
- **Date:** 2026-12-01

## Context

Most changes to this codebase are written by AI agents, at a volume where a human cannot read every
diff. Review has to move from reading code to checking evidence, and the codebase has to make that
evidence cheap to produce.

## Decision

1. **Decider core.** Business decisions live in `crates/domain` as pure, total functions:
   `decide(state, command) -> Result<events, error>` and `evolve(state, event) -> Result<state>`.
   The core has no dependencies on I/O, clocks, randomness or runtimes.
2. **Imperative shell.** `crates/app` owns every effect behind traits, so tests and simulations run
   the real logic with in-memory backends.
3. **Types make wrong states unrepresentable:** enums for lifecycle states, newtypes for ids and
   money, checked arithmetic only.
4. **Human-owned intent.** `specs/` holds approved specifications and `contracts/` holds executable
   acceptance scenarios. Agents read both and never change them.
5. **Evidence per change:** properties (proptest) and contracts on every PR; Kani proofs for the
   core's per-command obligations; diff-scoped mutation testing on PRs (moved after the merge, [ADR 0004](0004-lighter-landing.md)); an evidence file bound to
   the commit.

## Consequences

- Agents can change implementations freely inside the approved contracts; changing behavior means a
  spec change a human approves.
- The core is small and dependency-free, so it stays within what Kani (and later Verus or
  Aeneas → Lean) can prove.
- Some code is more verbose than an effectful design would be. That is the price of checkability.
