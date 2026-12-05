# SLOs and alerts

**Status:** the values below are written down in `ops/slo.yaml` as placeholders, with the two SLIs
over the telemetry the service emits ([operations.md](operations.md)). Nothing evaluates them yet:
the template is not a deployed service, so no alert exists. Copy Google's defaults; don't invent
your own (official: SRE Workbook).

## The SLO document

| Field | Starting value |
|---|---|
| SLIs (at most five types) | **Availability:** share of commands not failing with an internal error. Domain rejections (`insufficient-funds`, ...) are correct answers, so they count as successes. **Latency:** share of commands answered under a threshold you set from measurement |
| Target | 99.9% (a placeholder) |
| Window | 4 weeks, rolling |
| Authors, reviewers, approvers | names; the spec owner approves ([team.md](team.md)) |
| Approval date, next review | dates |
| Rationale | why this target; current performance is a starting point only if you have no other information |

It is plain YAML in `ops/slo.yaml` (OpenSLO is a vendor-neutral format if you want a schema; read
once).

## Burn-rate alerts (99.9% SLO)

| Severity | Burn rate | Long window | Short window | Budget spent |
|---|---|---|---|---|
| Page | 14.4× | 1 h | 5 min | 2% |
| Page | 6× | 6 h | 30 min | 5% |
| Ticket | 1× | 3 days | 6 h | 10% |

(official: SRE Workbook, "Alerting on SLOs".) Both windows must be burning for an alert to fire.

**Low traffic** (a new service's first months): one failure looks like a huge burn. Use synthetic
traffic, group services, add retries so single failures matter less, or lower the target or
lengthen the window (official).

## When the budget is spent

The freeze policy and how it maps to merge lanes: [operations.md](operations.md#error-budget-freeze).
