# Spec package: <domain>

<!-- Copy to specs/<domain>.md. `cargo xtask spec-evidence` and `cargo xtask spec-ears` skip files
     whose name starts with "_" and check the copy: every Evidence cell names a test, Kani harness
     or path that exists, a `replay-matches` row is required, and every `R<n>` row is one EARS
     sentence.
     A spec says WHAT the domain does and WHY. No design, file layout, crate or algorithm choices:
     those go in plans/ or an ADR. Keep the prose under about 1,000 words (tables don't count); if
     it grows past that, split the domain. -->

- **Owner:** <!-- @team or @person; set it in one place, like .github/CODEOWNERS -->
- **Status:** draft | approved
- **Version:** 1 (YYYY-MM-DD): <one-line reason>
- **Implemented by:** <!-- paths -->

## Purpose

<!-- Two or three sentences: who uses this domain and what must never go wrong. -->

## Non-goals

<!-- What this domain deliberately does not do, so an agent doesn't build it. One line each. -->

## Terms

<!-- Optional. Only words a reader could take two ways. Define each once; use it the same way below. -->

| Term | Meaning |
|---|---|

## Contract

<!-- Decider domains: the command table (command / allowed when / effect / rejected with). Every
error code in it should appear in at least one contracts/ scenario. -->

## Requirements

<!-- EARS forms (use the one that fits):
     ubiquitous:  THE SYSTEM SHALL <response>
     event:       WHEN <trigger> THE SYSTEM SHALL <response>
     state:       WHILE <state> THE SYSTEM SHALL <response>
     unwanted:    IF <unwanted condition> THEN THE SYSTEM SHALL <response>
     optional:    WHERE <feature is present> THE SYSTEM SHALL <response>
     One behavior per row. Every command that can be rejected has at least one IF … THEN row.
     No vague words (fast, robust, appropriate, user-friendly, where possible): give a number or
     drop it. Every row names evidence that runs. spec-ears checks the form, the single SHALL and
     the weak words.
     A comma ends a clause; join a list with `or`.
     Prefix new evidence names with the domain noun, so they don't clash with the example's. -->

| Id | Requirement (EARS) | Evidence |
|---|---|---|
| `R1` | WHEN <trigger> THE SYSTEM SHALL <response> | property `fn_name` / Kani harness `fn_name` / contract `contracts/<domain>/<name>.scenario` |
| `R2` | IF <unwanted condition> THEN THE SYSTEM SHALL <reject with `code`> | contract `contracts/<domain>/<name>.scenario` |

## Invariants and the evidence for each

| Id | Invariant | Evidence |
|---|---|---|
| `replay-matches` | replaying the stored events reproduces the live state | property `fn_name` |

## Edge cases, examples and counterexamples

<!-- The concrete cases an implementer would otherwise guess: boundaries (0, max, empty),
     ties and ordering, retries and duplicates, what happens after a terminal state. Each names the
     scenario or test that pins it. Counterexamples are inputs that must stay rejected.
     `Pinned by` is checked like Evidence. -->

| Case | Expected | Pinned by |
|---|---|---|

## Interfaces

<!-- Links to the API schema, event schema or statechart this domain publishes; each checked by the gate.
     Name paths that don't exist yet without backticks. -->

## Non-functional

<!-- Each with a number and a check: latency budget, availability (docs/slo.md).
     Suggested table: `| Target | Number | Check |`; the `Check` cell is evidence, checked like
     Evidence. -->

## Assumptions

<!-- Mark each one: **boundary** (a deliberate limit) or **guess** (the author's best guess, to
     confirm). A draft spec may carry guesses; say who confirms them. -->

## Open questions

<!-- At most three, each written as [NEEDS CLARIFICATION: <question>]. A spec can't be approved
     while any remain: spec-ears fails. Resolve each into a requirement, a non-goal or an
     assumption. -->

## Changes

<!-- Per version: ADDED / MODIFIED / REMOVED requirement ids, and why. Never rewrite an accepted
version; write a new one. A change to an approved spec keeps it approved and marks new rows
`pending:` (docs/spec-governance.md#changing-an-approved-spec).
A changed contract row or term goes in as a `(pending)` row beside the old one. -->
