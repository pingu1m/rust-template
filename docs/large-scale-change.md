# Large-scale change

**Status:** documented only: no codemod lane, ban rules, ratchet or sharding tool is built. The
`move-rule` and `build-lane` skills carry the parts agents run. This is the process to follow when
one change must touch many files or many repositories, including adopting this template in an
existing one ([template-sync.md](template-sync.md#adopting-the-template-in-an-existing-repository)).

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

## Ratchets for old debt

When a new rule meets old violations (an existing repository adopting the gate, a lint turned on
late), commit a baseline of the old ones and fail only on growth; each shard shrinks the baseline,
and the migration is done when it is empty. Vela ratcheted about 3,500 sites this way in
December 2026, and two designs failed before one held:

- **Count per area, not per file.** A per-file baseline reads a file split or a moved function as
  new debt in the new file. Count per module or directory, so moving code inside an area is
  neutral and moving it out of the area is visible.
- **Measure growth against the accepted tree, not the stored count.** Vela's first ratchet read the
  baseline file at the merge base and compared today's count with it, so when the counter itself
  got more accurate (it learned to follow re-exports through `super::`), the gate read the better
  measurement as growth with no code change. The fix: run *today's* counter over the merge base's
  files (`git ls-tree` and `git show`, nothing written to disk) and fail only when the current
  tree counts more than that, per area. The committed baseline stays as the readable record and
  must equal the current count, so it can only shrink.
- **Test the ratchet, not only the code it counts:** a counter-only change is not growth, real new
  use is, moving code within an area is neutral (Vela commit `3da8927f`).
- **Only a person raises a baseline,** in its own commit; an agent that can't pass a ratchet
  reports BLOCKED.

## Moving rules without changing behavior

Moving a decision from the shell into the pure core, or merging two copies of one rule, is an
equivalence change. In Vela's adoption about 40 such moves were built by cheap models; this recipe
is what made them safe (the `move-rule` skill carries it):

1. **Freeze the old code as an oracle.** Copy the old function verbatim into a test file, with
   only the edits needed to compile there.
2. **Compare old and new, not new and a table.** A property-based differential test runs both on
   generated inputs and compares results, errors included; a replay test folds the same event
   histories through both and compares every state. A lane that compared its frozen copy with a
   hand-written table tested test code, and one that skipped the oracle shipped a move nobody
   proved (a later check found no difference, by luck).
3. **Freeze only what is read.** A frozen copy that carries fields nobody reads needs dead-code
   exceptions and proves nothing about them.
4. **Walk the checklist.** Each item caught a real drift: error codes, details and precedence;
   which checks run on which route; one clock read per command; event types, order, actor and
   causation; receipts on every branch; wake or notification targets; projection rows, including
   the fields the command doesn't touch; store errors still propagated; replay, including the
   refusal of corrupt events.
5. **Delete the old copy last,** once parity passes.

## Parallel lanes

- **One owner per file and per rule.** Two lanes each told to make "the one copy" of a rule made
  one each, in different places. The plan names, for every rule, the one lane that writes it.
- **Append, don't edit, shared registries.** A module list, a big `match` over every event, or a
  table every lane extends caused most merge conflicts. Prefer one file per command or per event
  arm, registered by a line each lane appends, and give the registry's other edits to the
  integrator.
- **A file split repoints every reference:** spec Evidence cells, error-code tables, path
  allow-lists, test filters and rustdoc intra-doc links. The gate's `rustdoc` step
  (`RUSTDOCFLAGS="-D warnings"`) catches the links; `cargo xtask spec-evidence` the citations.
- **One heavy build per machine.** Gate tests that took 7 s alone timed out at 120 s next to
  another lane's build at load 13. Queue the gates, or give each machine one.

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
