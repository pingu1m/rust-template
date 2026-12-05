# Large-scale change

**Status:** documented only: no codemod lane, ban rules or sharding tool is built. This is the
process to follow when one change must touch many files or many repositories.

A large-scale change is "any set of changes that are logically related but cannot practically be
submitted as a single atomic unit" (guideline: Google, *Software Engineering at Google*).

## Done means zero old usages, not green CI

An agent migrating SQLAlchemy 1 to 2 across 10 repositories moved 45% of the usages, and only 2 of
10 repositories passed all tests afterwards (study). Google reports 80% AI-authored edits and about
half the time on one migration, but engineers still reverted some edits and review speed was the
bottleneck (study, self-reported). Airbnb moved about 3,500 test files in 6 weeks and finished the
last 3% by hand (study, self-reported).

So every migration commits a **ban rule** on its first day: a `disallowed-methods` or
`disallowed-types` entry in `clippy.toml`, a forbidden edge in `xtask/layers.toml`, or an ast-grep
rule, that fails the gate on any new or remaining use of the old API. The ban rule is the progress counter and the done
check in one (Google's "prevent new uses"; guideline).

## Lanes

| Change source | Lane |
|---|---|
| A deterministic rule committed under a `codemods/<name>/` folder with input and output fixtures and its own test (ast-grep with `ast-grep test`), or a `cargo clippy --fix` lint | A: Meta auto-accepts diffs from deterministic codemods (study, self-reported) |
| An LLM-driven migration | B or C per shard, never A: Meta reviews every LLM codemod diff |
| A shard touching a lane-D path | D |

LLM migrations follow Airbnb's shape: a per-file state machine, validation after every step (types,
clippy, tests), retry with the errors in the prompt, a cap on retries, and a person finishing the
tail (study, self-reported).

## Sharding and rollout

- One PR per owner area, at most about 20 files or 400 changed lines (opinion; matches the
  review-capacity rule in [team.md](team.md#review-capacity)).
- Roll out in cohorts: one crate or repository first, then the rest. Automerge only in the
  owner's working hours (Spotify's rule; study, self-reported).
- Stop the rollout when the shard failure rate passes a set limit (start at 10%; opinion).
- Size the shard rate to what reviewers can clear, not to what the agent can produce.

## Deprecation

Advisory deprecation with no deadline "rarely leads to teams actively migrating" (guideline:
Google). Every deprecation here has an owner, a removal date and a ban rule from day one.
