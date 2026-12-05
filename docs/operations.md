# Operations

**Status:** documented only. The template is a CLI with an in-memory store, so nothing here runs
yet; the core's stable error codes, the `incident-rca` skill and the postmortem template are in
place for when it becomes a service ([persistence.md](persistence.md), [release.md](release.md)).
SLOs and alerts: [slo.md](slo.md). Postmortems: [postmortem-template.md](postmortem-template.md).

## Telemetry lives in the shell

The core stays pure and `no_std` and returns typed errors; instrumentation never enters it.

| Signal | Rust, late 2026 | Use |
|---|---|---|
| Traces | Beta | OTLP from the shell |
| Metrics | Stable | OTLP from the shell |
| Logs | Stable | `tracing` as the logging API, JSON to stdout with `trace_id`; OTLP export optional |

(official: OpenTelemetry status page and the opentelemetry-rust README, which recommends `tracing`
as the logging API for new code.)

**Recommended next step:** `tracing` and `tracing-subscriber` (JSON to stdout) for logs;
`opentelemetry`, `opentelemetry_sdk`, `opentelemetry-otlp` and `tracing-opentelemetry` 0.34 for
traces and metrics, pinned as a matched set in the workspace `Cargo.toml`; an `init_telemetry()` in
`crates/app` called from `main`, a no-op unless `OTEL_EXPORTER_OTLP_ENDPOINT` is set (so the gate
and tests need no collector). Add a rule to `xtask/layers.toml` that `domain` may not depend on
`tracing` or `opentelemetry`. New dependencies, so lane D, and `deny.toml` must accept their
licences.

## One error-code convention

OpenTelemetry's `error.type` is stable and asks for predictable, low-cardinality, documented values,
never set on success (official). The core's `DomainError::code()` values (`account-closed`,
`insufficient-funds`, ...) are exactly that, so they key everything:

- A rejected command sets `error.type` to the core's code on its span.
- The counter `ledger.commands` carries `command`, `outcome` (`accepted` or `rejected`) and
  `error.type`.
- One log line per rejection: `code`, `command`, `stream_id`, `trace_id`.
- Next step: an xtask test that the documented code list equals `DomainError`'s variants, so a new
  code can't ship without a row here.

## Invariant monitor by replay (`replay-check`, not built)

Datadog turns TLA+ specs into runtime monitors; one found a data bug in under 0.01% of placements
that tests had missed, at about 2% p90 CPU (study, self-reported). The template's simpler version:
a `replay-check` command reads stored events, folds them through `evolve` from the initial state,
re-checks every invariant in `specs/ledger.md` and compares with any stored projection, and exits
non-zero on disagreement.

Not built in this template, because the invariant predicates are written inline in the property
tests (`crates/domain/tests/it/properties.rs`), not as functions a shipped command could reuse,
and copying them would give two definitions to keep in step. Build it when a real store arrives:
move each predicate into `domain` as a plain function, have the property tests call it, add
`cargo run -p cli -- replay-check`, and run it (a) in the gate on `contracts/ledger/basic.scenario`,
(b) on a schedule against a stored-events fixture, (c) in production as a periodic job emitting
`ledger.invariant.violations` (alert on > 0). Today the contract test runs the shared scenario
through `decide` and `evolve` on every gate run, and `replaying_the_log_reproduces_the_state`
checks replay.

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
