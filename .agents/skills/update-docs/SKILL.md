---
name: update-docs
description: Use before committing changes to OpenAPI contracts, database migrations and storage code, telemetry, service objectives, packaging or the dev-flow scripts, or when the Stop hook names missing guides.
---

# Update the affected guides

1. Inspect `git status --short`, `git diff HEAD` and the contents of new files in this checkout.
   Read each guide named by the hook and find the specific claim or example the change affects.
2. Follow the matching row below. Check every affected guide when the change spans several areas.

| Guide | What a reader needs |
| --- | --- |
| [Persistence](../../../docs/persistence.md) | Describe old records, migration order, compatibility and recovery. Never rewrite an applied migration. |
| [Operations](../../../docs/operations.md) | Give the signal name, units and labels. Show how to interpret a change in the signal. |
| [Service objectives](../../../docs/slo.md) | Reconcile the indicator, target and time window with the configuration. Distinguish example values from live alerts. |
| [Release](../../../docs/release.md) | Describe build inputs, runtime changes and how to verify the released image. |
| [Dev flow](../../../docs/dev-flow.md) | Keep each `just` command's row, the rules, the exit codes and the host-profile keys true to `scripts/dev/`. |

For OpenAPI changes, check the API contract section of the persistence guide. Describe client
compatibility and regeneration steps. Leave generated clients to the project generator.

3. Edit the relevant passage in place. Check examples against the implementation and run the
   smallest applicable local check. Respect existing edits and owner review boundaries.
4. Review the final diff with the code. Report which claim changed and how you verified it.
   If the guide already describes the behavior, explain why in the handoff and propose a narrower
   rule. Never add filler, touch timestamps, change the hook to pass or invent operational results.
