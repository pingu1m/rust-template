# Spec package: <domain>

<!-- Copy to specs/<domain>.md. `cargo xtask spec-evidence` skips files whose name starts with "_". -->

- **Owner:** <!-- @team or @person; set it in one place, like .github/CODEOWNERS -->
- **Status:** draft | approved
- **Version:** 1 (YYYY-MM-DD): <one-line reason>
- **Implemented by:** <!-- paths -->

## Purpose

## Contract

<!-- Decider domains: the command table (command / allowed when / effect / rejected with). Every
error code in it should appear in at least one contracts/ scenario. -->

## Requirements

| Id | Requirement (EARS) | Evidence |
|---|---|---|
| `R1` | WHEN <trigger> THE SYSTEM SHALL <response> | property `fn_name` / Kani harness `fn_name` / contract `contracts/<domain>/<name>.scenario` |

## Invariants and the evidence for each

| Id | Invariant | Evidence |
|---|---|---|
| `replay-matches` | replaying the stored events reproduces the live state | property `fn_name` |

## Interfaces

<!-- Links to the API schema, event schema or statechart this domain publishes; each checked by the gate. -->

## Non-functional

<!-- Each with a number and a check: latency budget, availability (docs/slo.md). -->

## Examples and counterexamples

## Assumptions

## Changes

<!-- Per version: ADDED / MODIFIED / REMOVED requirement ids, and why. Never rewrite an accepted
version; write a new one. -->
