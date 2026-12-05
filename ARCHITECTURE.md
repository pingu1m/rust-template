# Architecture

## Codemap

| Crate | Layer | Job (one sentence) | Must not depend on |
|---|---:|---|---|
| `crates/domain` | 1 | The pure decision core: commands in, events out, state folded from events. | Any other workspace crate; any I/O, runtime, clock, randomness or storage crate |
| `crates/app` | 2 | The imperative shell: load history, ask the core, append events. Owns every effect. | `cli` |
| `crates/cli` | 3 | A thin binary (`ledger`) over `app`. | — |
| `xtask` | — | The project's tooling: gates, layer and tidy checks, evidence. | Anything outside std |

Layers are enforced by `cargo xtask layers` from `xtask/layers.toml`.

## Invariants

The approved invariants live in [`specs/ledger.md`](specs/ledger.md). Each one names the
evidence that checks it: a property test, a contract scenario or a Kani harness.

## Why this shape

See [ADR 0001](docs/adr/0001-functional-core.md) and
[the functional patterns](docs/functional-patterns.md). In short: when decisions live in pure, total
functions over small types, most changes can be checked by machines (types, properties, contracts,
proofs), so humans review specifications instead of diffs.

## Evidence

`cargo xtask evidence` writes `target/evidence/evidence.json`: the commit and tree, toolchain,
lockfile, the git ids of the human-owned policy files, and every gate's result. In CI, the last job
runs `cargo xtask evidence-bundle` to merge that file with the results of `kani`, `lean`, `fuzz` and
`mutants` into `target/evidence/bundle.json`. CI uploads both and signs them with GitHub artifact
attestations.
