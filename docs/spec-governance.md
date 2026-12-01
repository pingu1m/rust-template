# Spec governance

**Status:** spec packages, contract scenarios, the owner-approval rule and the `spec-evidence` gate
are in the template. The spec-adequacy checks below are to **build** as the project grows.

## Why the spec is the thing humans own

Agents now write most proof text. AutoVerus solves over 90% of its benchmark tasks and VeruSAGE over
80% of 849 systems-proof tasks, but only *within a given specification*. Writing the right spec is
still weak: in one study only 35.6% of LLM-written specs that passed the verifier were actually
adequate, and 22.7% had no postcondition at all. Natural-language-to-TLA+ success was 16%. A
correct proof of a weakened spec proves nothing useful. So:

- **Humans approve meaning, once, and it is reused** across many PRs. Writing and reviewing a small
  spec takes about 40 minutes (CLEVER benchmark); spend that on durable contracts, never per PR.
- **Agents may draft spec changes only with the owner's approval,** and every spec change is a
  human-lane PR.
- **Even mature projects keep spec review human:** the Rust standard library's verification effort
  checks proofs in CI but relies on expert review to judge whether contracts are sufficient.

## The spec package

One file per domain in `specs/`. It holds: owner, status, version; the contract; every invariant
with the evidence that checks it; examples and counterexamples; assumptions. `contracts/` holds the
executable examples. `cargo xtask spec-evidence` fails if an invariant names evidence that doesn't
exist, or if the `replay-matches` invariant is missing.

Keep specs small. Write invariants only for rules that would actually hurt if broken; a handful per
domain is right, dozens is a burden.

## Two certificates

From the CLEVER benchmark design:

1. **The spec matches the approved intent** (equivalence to a trusted reference, or a human's
   approval).
2. **The implementation satisfies the spec.**

A PR that leaves approved specs unchanged needs only the second, and machines can check it. A PR
that changes a spec needs the first, which is a human decision.

## The spec-adequacy gate (to build)

Run on every spec change:

1. **No empty promises:** reject invariants with no postcondition, and specs written while the code
   was being changed by the same agent.
2. **Witnesses and reachability:** every precondition is satisfiable and every success and error
   path is reachable (`kani::cover!` in this template; `assert false` must fail).
3. **Behavioral probes:** approved valid runs are accepted; deliberately wrong outputs and forbidden
   transitions are rejected. Keep some probes hidden from the agent.
4. **Mutation:** mutate the implementation and check the spec rejects it; mutate the spec and check
   the test suite notices.
5. **Assumption inventory:** every `assume`, trusted function, axiom or stub; any growth is a
   trust-boundary change.

## How the reviewer sees a spec change

Show the changed clauses next to the inputs, outputs, errors and traces that are newly accepted or
rejected, and the requirement each clause comes from. Ask the reviewer to judge concrete scenarios,
not to approve prose.

## After approval

Approved specs still need production checks: turn the most important invariants into runtime
monitors, because implementations drift from models in ways tests miss.
