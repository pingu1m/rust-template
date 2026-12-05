# Operations

**Status:** built: telemetry in the HTTP shell (`crates/http-api/src/telemetry.rs`), the
error-code table below with its test, and `replay-check` (in the gate on the scenarios and the
golden corpus, and against a Postgres store from `ledger-http`). Not built: a deployed service, so
alerts, paging and the error-budget freeze below are rules to apply when one exists
([release.md](release.md)). SLOs and alerts: [slo.md](slo.md) and `ops/slo.yaml`. Postmortems:
[postmortem-template.md](postmortem-template.md).

## Telemetry lives in the shell

The core stays pure and `no_std` and returns typed errors; instrumentation never enters it.

| Signal | Rust, late 2026 | Use |
|---|---|---|
| Traces | Beta | OTLP from the shell |
| Metrics | Stable | OTLP from the shell |
| Logs | Stable | `tracing` as the logging API, JSON to stdout with `trace_id`; OTLP export optional |

(official: OpenTelemetry status page and the opentelemetry-rust README, which recommends `tracing`
as the logging API for new code.)

**Built:** `tracing` and `tracing-subscriber` (JSON lines to stdout, with `trace_id`) for logs;
`opentelemetry`, `opentelemetry_sdk`, `opentelemetry-otlp` (OTLP over HTTP) and
`tracing-opentelemetry` 0.34 for traces and metrics, pinned as a matched set in the workspace
`Cargo.toml`. `telemetry::init` runs in `ledger-http`'s `main` before the runtime starts and does
nothing unless `OTEL_EXPORTER_OTLP_ENDPOINT` is set, so the gate and tests need no collector. The
exporters read the endpoint and the other `OTEL_*` variables themselves. `xtask/layers.toml` forbids
`tracing`, `opentelemetry` and the HTTP and database crates in `domain`, and keeps database, HTTP and
telemetry crates out of `app`.

## One error-code convention

OpenTelemetry's `error.type` is stable and asks for predictable, low-cardinality, documented values,
never set on success (official). The core's `DomainError::code()` values are exactly that, so they
key everything (`http_api::telemetry::handle_recorded`):

- A rejected command sets `error.type` to the core's code on its `ledger.command` span; a shell
  failure sets the shell's code and marks the span as an error.
- The counter `ledger.commands` carries `command`, `outcome` (`accepted`, `rejected` or `failed`)
  and `error.type`.
- One JSON log line per command that was not accepted: `code`, `command`, `stream_id`, `trace_id`.

## Error codes

Every code the service can return or record, and the HTTP status it gets (as the shared OpenAPI
contract has them). `the_documented_error_codes_match_the_code` (`crates/http-api/tests/it/error_codes.rs`)
fails when this table and the code disagree, statuses included, so a new code can't ship without a
row. Codes are a contract: add new ones, never rename or reuse one. The body of every error is an
`ErrorBody`: the stable `code` and a `message` for people.

| Code | Source | Meaning | HTTP status |
|---|---|---|---|
| `already-open` | core | the account is already open | 422 |
| `not-open` | core | the account has not been opened | 422 |
| `account-closed` | core | the account is closed | 422 |
| `zero-amount` | core | a deposit or withdrawal of zero | 422 |
| `insufficient-funds` | core | the withdrawal is more than the balance | 422 |
| `balance-overflow` | core | the deposit would overflow the balance | 422 |
| `non-zero-balance` | core | closing an account that still holds money | 422 |
| `conflict` | shell | another writer appended first; retry the command | 409 |
| `corrupt-history` | shell | the stored history does not replay | 500 |
| `unreadable-event` | shell | a stored event has a type or version this core can't read | 500 |
| `store-unavailable` | shell | the database failed or can't be reached | 500 |
| `invalid-request` | http | the path or body is malformed; no command was decided | 400 |

## Invariant monitor by replay (`replay-check`)

Datadog turns TLA+ specs into runtime monitors; one found a data bug in under 0.01% of placements
that tests had missed, at about 2% p90 CPU (study, self-reported). The template's simpler version:

- The spec's invariants are plain predicates in `crates/domain/src/invariants.rs`; the property
  tests call them, and so does `replay-check`, so the production check is the one the gate runs.
- `cargo run -p cli -- replay-check PATH...` folds scenario files and golden-corpus streams through
  `evolve` from the initial state and re-checks `conservation`, `closed-is-final` and the projection
  rule; it exits non-zero on any disagreement. The gate runs it on `contracts/ledger/` and
  `contracts/events/ledger/v1/` (the `replay-check` gate).
- `ledger-http replay-check --database-url URL` does the same for every stream in a Postgres store
  and compares each stored `account_summaries` row with a fresh fold. The `store-integration` CI
  job runs it after the store tests.
- In production, run it on a schedule and emit `ledger.invariant.violations` (alert on > 0). Not
  built: there is no deployment to schedule it in.

## What pages

- Page only for symptoms that are urgent, actionable and user-visible; every page actionable
  (official: Google SRE Book).
- Every alert has a runbook entry below; run a new alert non-paging for about a week first; aim
  for at most two incidents per shift (official: SRE Workbook).
- Burn-rate rules and the low-traffic caveat: [slo.md](slo.md).

## Runbooks

One entry per alert, each also readable by agents through the `incident-rca` skill
(`.claude/skills/incident-rca/`):

| Alert | First check | Mitigation |
|---|---|---|
| Availability burn (fast) | the last deploy's evidence bundle and `Agent:` trailer | roll back first |
| Latency burn | traces of the slowest commands | roll back, or turn the newest flag off |
| `ledger.invariant.violations` > 0 | `replay-check` output for the stream | freeze writes to the stream; a person decides |

## On-call context, in order

Alert → runbook entry → trace for the failing `trace_id` → `replay-check` output → the last
deploy's PR and evidence bundle → `git log` trailers (`Agent:`). The owner of a service's `specs/`
is its paging owner until [team.md](team.md#on-call) assigns a rotation; no code path is unowned
because an agent wrote it.

## Ops agents and the kill switch

Ops agents propose; people decide. Each tool an agent can call has its own least-privilege
identity, a `--dry-run` default, a rate limit, one safety check before any production change, and
a pause that stops every agent action ([trusted-merge.md](trusted-merge.md#ops-agents)). AI
incident tools are unproven: vendors give "up to 95%" faster resolution with no baseline (vendor
⚠); the newest independent benchmark tops out at 0.68–0.78 joint root-cause accuracy, and about
30% of a strong model's correct answers lacked the evidence (study: Cloud-OpsBench). The
postmortem template records whether the agent's first hypothesis was right, so you measure your
own tool.

## Error-budget freeze

When the 4-week error budget is spent, halt every change except P0 and security fixes until the
service is back within its SLO (official: SRE Workbook's example policy). In lane terms (opinion
on the mapping): only reverts, P0 fixes and security fixes merge; every other lane waits. Until a
merge controller exists ([trusted-merge.md](trusted-merge.md)), this is a manual rule the owner
applies. A single incident using more than 20% of the budget gets a postmortem with at least one
P0 action item (official).
