# Persistence and data

**Status:** not built. The store is `InMemoryStore` behind the `EventStore` trait
(`crates/app/src/lib.rs`), with an optimistic length check and a concurrency simulation
(`crates/app/tests/it/simulation.rs`). Everything below is the **recommended next step**. Its paths
(*migrations/*, *contracts/events/*, *contracts/api/*, the upcaster module) join the lane-D list in
[trusted-merge.md](trusted-merge.md#lane-d-paths) when they are created. Where the parts that are
not event-sourced go: [ARCHITECTURE.md](../ARCHITECTURE.md#where-non-event-sourced-code-goes).

Evidence caveat: the only empirical study of event-sourced systems (Overeem et al., 2021) covers 19
systems on .NET, JVM, PHP, Ruby, Go and Scala; none in Python, Rust or Node, and nothing newer
(study).

## The store

- **Postgres, behind the existing `EventStore` trait, with a hand-written adapter**: a new
  *crates/store-pg/* crate with `PgStore`, using `sqlx` 0.9.1 (`postgres` and `runtime-tokio`
  features) and `sqlx::migrate!`. Commit the `.sqlx/` query cache and add
  `cargo sqlx prepare --workspace --check` to the gate; it exits non-zero when the cache is stale
  (official). Don't adopt an event-sourcing framework (disintegrate, esrs, cqrs-es, KurrentDB) as
  the default: the core is already a decider, and a framework would replace the shape this
  template teaches (opinion). List them as "when you outgrow the adapter".
- **Schema** (one migration, *migrations/0001_events.sql*): an `events` table with
  `global_position` (identity), `transaction_id xid8 DEFAULT pg_current_xact_id()`, `stream_id`,
  `stream_version`, `event_type`, `event_version`, `payload jsonb`, `recorded_at`, and
  `UNIQUE (stream_id, stream_version)`; an index on `(transaction_id, global_position)`.
- **Append:** insert with `stream_version = expected + i` in one transaction. A unique violation
  (SQLSTATE `23505`) maps to today's `StoreError::Conflict`, so `append(expected_len, events)` keeps
  its meaning. Command-id idempotency stays in the pure core.
- **SQLite** only for a single-process service: one writer at a time, and WAL does not work over a
  network filesystem (official).

## The read rule: `xid8`, not the position

Sequence values are taken before commit and never reused, so gaps appear and rows commit out of
order (official: PostgreSQL docs). A poller reading by `global_position` silently skips a row that
commits late. Marten shipped exactly this bug, fixed in July 2026: a projection reported "caught
up" while committed events were unprojected (official, maintainer thread).

**Rule:** projections read in `(transaction_id, global_position)` order and only rows with
`transaction_id < pg_snapshot_xmin(pg_current_snapshot())` (guideline: Dudycz, Emmett's author).
The simpler alternative, a table lock on insert as Python's `eventsourcing` library does,
serialises writers (official).

## Event versioning and upcasters

Start with a weak schema plus an explicit version, then pure upcasters: the study's advice, and
what 11 and 12 of its 25 engineers used (study). The Rust shape is in
[functional-patterns.md](functional-patterns.md#not-in-the-template-yet) (a versioned wire enum
per event, decoded at the store boundary).

- The stored envelope gets `event_version` (an int, starting at 1) beside `event_type`; domain
  events stay unversioned.
- Upcasting is one pure, total function in the core, `domain::upcast(StoredEvent) -> Result<Event,
  UpcastError>`.
- In-place changes are additions with defaults only; never rename (guideline: Young). A rename or
  removal is a new `event_version` with an upcaster (official: `eventsourcing`'s chained
  `upcast_vX_vY`).
- Copy-and-replace is the last resort and needs an ADR: copied events reach projections as new
  ones and can repeat side effects such as an email or a charge (guideline: Young).
- Snapshots: none while streams are short. A snapshot must carry the core's schema version and be
  discarded on mismatch.

## The golden corpus

A frozen set of old events every version must still read: *contracts/events/ledger/v1/*, shared
with the sibling templates, plus one `expected-state.json`. Tests: every corpus file upcasts and
the replayed state equals the expected state; `upcast(encode(e)) == e` as a property; and a tidy
check that fails if an existing corpus file is modified or deleted (`git diff --diff-filter=MD`
against `main`). Spec: an `old-events-replay` invariant naming those tests, added by the owner.

## Projections

Delivery is at-least-once, so handlers are idempotent; the checkpoint is written **in the same
transaction** as the read-model rows (official: Marten). Rebuilding projections is the top
operational pain the study reports (10 engineers; study), so each projection rebuilds alone:
truncate its tables and checkpoint, then catch up (a `ledger projections rebuild <name>`
subcommand). The Python sibling's account summary (a separate fold with its own position) is the
shape to port. Lag = head position minus checkpoint.

## Migrations

- Plain SQL files under *migrations/*, applied by `sqlx::migrate!`. Forward-only: no down scripts
  in production; roll back by rolling forward.
- `squawk` 2.74 on every new `.sql` file, with `require-timeout-settings` (`lock_timeout` and
  `statement_timeout` before DDL) (official).
- **Expand and contract** (guideline: Fowler): one PR is an expand or a contract, never both; a
  contract PR names its expand PR and merges after one deploy of it. Migration files are
  append-only, enforced like the corpus.
- A `store-integration` job applies every migration to a fresh Postgres container
  (`testcontainers` 0.28 with `testcontainers-modules` 0.15, `postgres` feature) and runs one
  store-law suite against both `InMemoryStore` and `PgStore`: append then load in order; a stale
  expected length conflicts and writes nothing; two concurrent appends, exactly one wins; reading
  by `(transaction_id, position)` never skips an out-of-order commit. The existing concurrency
  simulation runs against both. A new required job, so it needs the owner and a row in
  [ci-budget.md](ci-budget.md) (budget: p50 2 min, p95 3 min).

## Backup and restore

Point-in-time recovery needs WAL archiving; `pg_dump` cannot be part of it (official). Verify
backups on a schedule (pgBackRest `verify`), and run a **monthly restore drill**: restore to a
time target on a scratch instance, run `replay-check` ([operations.md](operations.md)), record the
result. A verify tool alone doesn't prove a backup; only a test restore does (official:
`pg_verifybackup` docs). Projections are rebuilt, not backed up.

## Personal data

Events carry subject ids, never personal data; personal data lives in a mutable, deletable
`subjects` table (one of the study's systems kept the two in separate stores; study).
Crypto-shredding (a key per subject, deleted to forget) only with an ADR: it is only as good as the
key management, and its GDPR status is disputed (guideline). A `no-pii-in-events` invariant with a
schema test is a suggestion, not evidence-backed (opinion).

## API contract

An HTTP shell, a new *crates/http/* crate with axum 0.8.9, utoipa 6.0 and utoipa-axum 0.3;
handlers call `app::handle` and hold no logic. It generates *contracts/api/ledger.openapi.json*.
The gate regenerates it and fails on a diff, then runs oasdiff's breaking-change check against
`main` (check the CLI flag first; it was not confirmed). A breaking change is lane D. The
TypeScript template generates its types from that file with `openapi-typescript` pinned to 7.13.0,
which is in maintenance mode (official); orval is the replacement path. A shared fixture set
(*contracts/api/fixtures/*: integers over 2^53, missing against null, unknown enum values,
timestamps, error shapes) that the backend serves and the frontend parses. No protobuf until there
is service-to-service RPC.
