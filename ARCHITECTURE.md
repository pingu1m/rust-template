# Architecture

## Codemap

| Crate | Layer | Job (one sentence) | Must not depend on |
|---|---:|---|---|
| `crates/domain` | 1 | The pure decision core: commands in, events out, state folded from events. | Any other workspace crate; any I/O, runtime, clock, randomness or storage crate |
| `crates/app` | 2 | The imperative shell: the `EventStore` port, the in-memory store, and `handle` (load history, ask the core, append events). | Any database, HTTP or telemetry crate |
| `crates/store-laws` | 3 | The laws every `EventStore` obeys and the concurrency simulation, as functions any store's tests call. | `store-pg`, `cli`, `http-api` |
| `crates/store-pg` | 3 | The PostgreSQL `EventStore` (`sqlx`) and the account summary projection with its checkpoint. | `cli`, `http-api` |
| `crates/cli` | 4 | A thin binary (`ledger`) over `app`, and `replay-check` on scenario and corpus files. | `store-pg` (the fuzz target builds `cli`) |
| `crates/http-api` | 4 | The HTTP service (`ledger-http`): two endpoints, the API contract, telemetry, and `replay-check` against Postgres. | — |
| `xtask` | — | The project's tooling: gates, layer and tidy checks, spec-evidence, spec-ears, plan-tier, skill-eval, the capped Kani runner, evidence. | Anything outside std |

Layers are enforced by `cargo xtask layers` from `xtask/layers.toml`. Contracts the code must keep:
`contracts/ledger/` (scenarios), `contracts/events/` (the golden event corpus) and
`contracts/api/ledger.openapi.json` (the HTTP API, shared with the Python and TypeScript
templates); the schema is `migrations/`.

## Where non-event-sourced code goes

Every domain with history or invariants that matter is a decider. The rest of a product is not,
and gets a plain shape in the shell (opinion, no study behind it; persistence details in
[docs/persistence.md](docs/persistence.md)):

| Concern | Shape |
|---|---|
| Auth | Shell middleware that produces an `Actor` value passed into commands. The core never sees tokens. |
| Integrations (payments, email) | A port (trait) and an adapter in the shell. Outbound calls go through an outbox table written in the same transaction as the events, read with the `xid8` rule; each call carries an idempotency key. |
| Admin CRUD and reference data | Plain relational tables, typed rows, migrations. No decider. |
| Reporting | Projections, or SQL views over projection tables. Never queries over the raw event table on a request path. |

Rule of thumb: use the decider when the history or the invariants matter, and a table otherwise.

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
runs `cargo xtask evidence-bundle` to merge that file with the results of `kani`, `lean` (formal
model only), `fuzz` and `mutants` into `target/evidence/bundle.json`. CI uploads both and signs them with GitHub artifact
attestations.
