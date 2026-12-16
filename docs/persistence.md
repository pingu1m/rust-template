# Persistence and data

**Status:** built: a PostgreSQL store (`crates/store-pg/`) behind the same `EventStore` trait as
`InMemoryStore` (`crates/app/src/lib.rs`), one migration (`migrations/0001_events.sql`), event
versions with a pure upcaster (`crates/domain/src/upcasting.rs`), a golden corpus
(`contracts/events/ledger/v1/`), the account summary projection with its checkpoint, one store-law
suite for both stores (`crates/store-laws/`), and the `store-integration` CI job. **Next step, not
built:** backups and the restore drill, a projection rebuild command, the API fixture set, oasdiff,
and the `no-pii-in-events` check. The new paths (`migrations/`, `contracts/events/`,
`contracts/api/`, `crates/domain/src/upcasting.rs`) are lane D
([trusted-merge.md](trusted-merge.md#lane-d-paths)). Where the parts that are not event-sourced go:
[ARCHITECTURE.md](../ARCHITECTURE.md#where-non-event-sourced-code-goes).

Evidence caveat: the only empirical study of event-sourced systems (Overeem et al., 2021) covers 19
systems on .NET, JVM, PHP, Ruby, Go and Scala; none in Python, Rust or Node, and nothing newer
(study).

## The store

- **Postgres, behind the `EventStore` trait, with a hand-written adapter**: `PgStore` in
  `crates/store-pg/`, using `sqlx` 0.9.1 (`postgres`, `runtime-tokio`, `macros`, `migrate`). One
  instance is one account's stream; the trait is synchronous, so `PgStore` runs its queries on a
  Tokio runtime handle. Every query is a `sqlx::query!` macro checked against the schema; the
  `.sqlx/` cache is committed so builds need no database, and the `store-integration` job runs
  `cargo sqlx prepare --workspace --check`, which fails when the cache is stale (official). After
  changing a query, run `cargo sqlx prepare --workspace` against a migrated database and commit
  `.sqlx/`. No event-sourcing framework (disintegrate, esrs, cqrs-es, KurrentDB): the core is
  already a decider, and a framework would replace the shape this template teaches (opinion). They
  are the options for when you outgrow the adapter.
- **Schema** (`migrations/0001_events.sql`, byte-identical in the Python template): one `events`
  table with `global_position` (identity), `transaction_id xid8 DEFAULT pg_current_xact_id()`,
  `stream_id`, `stream_version`, `event_type`, `event_version`, `payload jsonb`, `recorded_at`, and
  `UNIQUE (stream_id, stream_version)`; an index on `(transaction_id, global_position)`.
- **Append:** in one transaction, check the stream's length, then insert with
  `stream_version = expected + i`. A concurrent writer that inserts the same version first makes
  the insert fail with a unique violation (SQLSTATE `23505`), which maps to the same
  `StoreError::Conflict` the in-memory store returns, so `append(expected_len, events)` keeps its
  meaning. Any other database error is `StoreError::Unavailable`, never a conflict. Command-id
  idempotency stays in the pure core.
- **SQLite** only for a single-process service: one writer at a time, and WAL does not work over a
  network filesystem (official).

## The read rule: `xid8`, not the position

Sequence values are taken before commit and never reused, so gaps appear and rows commit out of
order (official: PostgreSQL docs). A poller reading by `global_position` silently skips a row that
commits late. Marten shipped exactly this bug, fixed in July 2026: a projection reported "caught
up" while committed events were unprojected (official, maintainer thread).

**Rule:** projections read in `(transaction_id, global_position)` order and only rows with
`transaction_id < pg_snapshot_xmin(pg_current_snapshot())` (guideline: Dudycz, Emmett's author).
`store_pg::projection::catch_up_summaries` does exactly this, and
`the_projection_never_skips_an_event_that_commits_late` holds one transaction open while a later
one commits to show it. The simpler alternative, a table lock on insert as Python's
`eventsourcing` library does, serialises writers (official).

## Event versioning and upcasters

Start with a weak schema plus an explicit version, then pure upcasters: the study's advice, and
what 11 and 12 of its 25 engineers used (study).

- The stored envelope carries `event_version` (an int, starting at 1) beside `event_type`; domain
  events stay unversioned.
- `crates/domain/src/upcasting.rs` holds `encode` (domain event to the current `StoredEvent`) and
  `upcast` (any known stored version to the domain `Event`, or `UpcastError`): pure, total, and in
  the `no_std` core. The payload is a map of unsigned integers; the shell's JSON decoder
  (`crates/app/src/codec.rs`) keeps only those fields, and fields a reader doesn't know are
  ignored, so a newer writer's additions don't break it.
- In-place changes are additions with defaults only; never rename (guideline: Young). A rename or
  removal is a new `event_version` with a new case in `upcast` (official: `eventsourcing`'s chained
  `upcast_vX_vY`).
- A new event type needs no version bump: `encode` writes it at `CURRENT_EVENT_VERSION` and
  `upcast` gains its case. Put its golden events in a new stream file in the existing version
  folder (`0003-<name>.json` in `v1/`), with a new key at the end of that folder's
  `expected-state.json` (it may only gain keys). Existing files stay as they are. replay-check,
  `crates/app/tests/it/corpus.rs` and `crates/cli/tests/it/replay_check.rs` find the new file
  themselves.
- A new summary (projection) field: the older entries of `expected-state.json` have no key for it
  and may not be edited, so `crates/app/tests/it/corpus.rs` reads it with a default when the key
  is absent (`summary.get("<field>").map_or(<default>, ...)`), the default being what replaying
  those streams gives. New entries carry the key.
- Copy-and-replace is the last resort and needs an ADR: copied events reach projections as new
  ones and can repeat side effects such as an email or a charge (guideline: Young).
- Snapshots: none while streams are short. A snapshot must carry the core's schema version and be
  discarded on mismatch.

## The golden corpus

A frozen set of old events every version must still read: `contracts/events/ledger/v1/*.json`,
one stream per file, identical to the Python template's, plus one `expected-state.json`
([contracts/events/README.md](../contracts/events/README.md)). Tests: every corpus file upcasts and
the replayed state and summary equal the expected ones (`crates/app/tests/it/corpus.rs`);
`upcast(encode(e)) == e` as a property (`crates/domain/tests/it/properties.rs`); and a tidy check
(`xtask/src/append_only.rs`) that fails if an existing corpus `.json` file or migration is
modified or deleted against `origin/main` (`expected-state.json` may only grow at its end; the
corpus README is prose and may change). A new project removes the example corpus once, through the
owner's allowance file ([repository-setup.md](repository-setup.md#starting-a-new-project)).
`replay-check` also runs on the corpus in the gate. Spec: an `old-events-replay` invariant naming those tests is for the
owner to add.

## Projections

Delivery is at-least-once, so handlers are idempotent; the checkpoint is written **in the same
transaction** as the read-model rows (official: Marten). `catch_up_summaries` locks the
`projection_checkpoints` row, folds new events into `account_summaries` through the core's
`domain::catch_up`, which skips any event at or below a summary's own position, and moves the
checkpoint in the same transaction. Rebuilding projections is the top operational pain the study
reports (10 engineers; study), so each projection rebuilds alone: truncate its tables and reset its
checkpoint, then catch up; no command does this yet. Lag = head `(transaction_id, global_position)`
minus the checkpoint; not exposed as a metric yet.

## Migrations

- **Names.** A new file is `YYYYMMDDHHMM_what_it_does.sql`, the UTC minute it was written
  (`date -u +%Y%m%d%H%M`), never "the next integer": two branches written in parallel cannot pick
  the same id. `scripts/dev/migrations-check` (in `just lint-fast` and `just test`) refuses a
  duplicate, a non-time or future id and an out-of-order name; `0001_events.sql` predates the rule
  (`MIGRATIONS_LEGACY` in `scripts/dev/project.sh`). `just deploy` migrates a release that carries a
  newer schema after a backup, and `just rollback` to an older schema needs `--restore`
  ([dev-flow.md](dev-flow.md)).
- Plain SQL files in `migrations/`, applied in file-name order by `store_pg::migrate`
  (`sqlx::migrate!`), each in one transaction. Forward only: no down scripts; roll back by rolling
  forward.
- `squawk --assume-in-transaction` (2.74.0) checks every migration in the `store-integration` job,
  and in `cargo xtask ci` when `squawk` is on your `PATH` (`uv tool install squawk-cli==2.74.0`); the
  gate says when it skipped it, so a green local gate without squawk can still fail CI's lint.
  Each file sets `lock_timeout` and `statement_timeout` before its DDL, so a migration waiting on a
  lock fails fast instead of queueing every query behind it (official: PostgreSQL docs).
- **Expand and contract** (guideline: Fowler): one PR is an expand or a contract, never both; a
  contract PR names its expand PR and merges after one deploy of it. Migration files are
  append-only, enforced by tidy like the corpus.
- One store-law suite (`crates/store-laws/`) runs against `InMemoryStore` in the gate
  (`crates/app/tests/it/store_laws.rs`) and against `PgStore` in the `store-integration` job
  (`crates/store-pg/tests/it/postgres.rs`): append then load in order; a stale expected length
  conflicts and writes nothing; two writers at the same length, exactly one wins; two concurrent
  appends, exactly one wins. On top of that, for PostgreSQL only: the migrations build the schema in
  an empty database, a database error is never a conflict, and the projection never skips an
  out-of-order commit or counts a redelivered event twice. The concurrency simulation
  (`store_laws::simulation`) runs against both stores. The job uses a Postgres service container,
  not testcontainers, so it needs no Docker-in-Docker. The gate skips the PostgreSQL tests (they
  are `#[ignore]`d; a skip is not a pass); the job is not a required check yet
  ([ci-budget.md](ci-budget.md)).

## Retiring a table

Squawk bans `DROP TABLE` (`ban-drop-table`), because a running deploy may still read the table. So
a table goes in two PRs, expand then contract:

1. **Expand:** the code stops reading and writing the table (and drops its checkpoint name from
   `PROJECTIONS` in `crates/store-pg/src/projection.rs`); nothing in the schema changes. Deploy it.
2. **Contract**, after one deploy of the expand: a new migration drops the table and its
   checkpoint row, with squawk's ignore comment on the line before the statement and a reason:

```sql
SET lock_timeout = '1s';
SET statement_timeout = '5s';
-- account_summaries is unread since the expand PR (#<number>), deployed on <date>.
-- squawk-ignore ban-drop-table
DROP TABLE account_summaries;
DELETE FROM projection_checkpoints WHERE name = 'account_summaries';
```

That is how a project built from the template retires the example's `account_summaries` table if
it keeps `0001_events.sql`. A project that has never deployed can instead delete the example
migration through the allowance and write its own `0001`
([repository-setup.md](repository-setup.md#starting-a-new-project)).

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

The HTTP shell (`crates/http-api/`, axum 0.8.9 with utoipa 6.0 and utoipa-axum 0.3; handlers call
`app::handle` and hold no logic) generates `contracts/api/ledger.openapi.json`: one command
endpoint (`POST /accounts/{account_id}/commands`) and one read endpoint
(`GET /accounts/{account_id}`), errors as an `ErrorBody` with the core's stable `code`. The
document is byte for byte the one the Python template generates. A gate test
(`crates/http-api/tests/it/contract.rs`) regenerates it and fails on any difference; regenerate the
file with `cargo run -p http-api -- openapi > contracts/api/ledger.openapi.json`. The TypeScript template generates its types from
this file with `openapi-typescript` pinned to 7.13.0, which is in maintenance mode (official);
orval is the replacement path. A change to the file is lane D. **Not built:** oasdiff's
breaking-change check against `main` (check the CLI flag first; it was not confirmed) and a shared
fixture set (*contracts/api/fixtures/*: integers over 2^53, missing against null, unknown enum
values, timestamps, error shapes). No protobuf until there is service-to-service RPC.

### Calling the backend from the browser

The service sends no CORS headers and the template ships no CORS setting: a browser page on
another origin can't call it until you add one. When a frontend (for example one made from
typescript-frontend-template) calls this service:

- **The URL** is the frontend's build-time setting, read in the one place it builds services
  (`VITE_API_URL` in the TypeScript template); it ships in the bundle, so it is never a secret.
  This service only needs to listen where that URL points (`LEDGER_LISTEN`).
- **One origin is the default.** Serve the built app and the API under the same origin (a reverse
  proxy routes `/api/` to this service), so the browser sends no preflight and the service needs
  no CORS rule; the frontend's URL is then the path prefix (`/api`).
- **Two origins** need CORS headers for an allow-list of exact frontend origins, never `*` with
  credentials (official: MDN, Fetch standard). Add it in `crates/http-api` as a layer on the
  router, reading the allow-list from an environment variable that is empty by default, so a
  service nobody configured still answers no cross-origin page. It is not built here: axum has no
  CORS layer of its own, and `tower-http`'s would be a new dependency (an owner decision).
- Calls from outside a browser (curl, a script, the tests) skip CORS entirely, so a working call
  from them says nothing about the page; check it once from the built app in a browser.
