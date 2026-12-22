# Prototype flow

**Status:** built: a project generated with Copier's `delivery` answer `prototype` (the default)
gets this page, no `.github/workflows/` and no pull-request form, and its `AGENTS.md`, README and
pre-push hook follow this flow. A gated project doesn't get this page; in the template it is the
reference. The commands (`just test`, `just release`, `just deploy`, `just rollback`) are in
[dev-flow.md](dev-flow.md).

The prototype flow is for software that has not proven its value yet and has to move fast. It
drops three things the gated flow has: external CI, reviewers other than the author, and the wait
for a pull request. What proves a change is running it, twice: the dev build, then the deployed
version. The local gate stays and checks exactly what it checks in a gated project; only who
reviews and where the gate runs change.

```text
build -> review it yourself against the definition of done -> commit -> just test (clean HEAD)
      -> use the dev build once for real -> just release (push main, tag, deploy)
      -> use the deployed version once -> record both runs  (a failure: fix forward, or roll back)
```

## When to use it, and when to leave it

Use it while nothing outside the team depends on the software: one owner (with any number of
agents), no real users, no money through it.

Leave it as soon as one of these is true:

- real users, or money, depend on it;
- a second person works on it.

Leaving means switching to the gated flow with Copier. The update brings the CI workflows and the
pull-request form back and takes this page away:

```bash
git switch -c gated-delivery
uvx --from 'copier==9.19.1' copier update --defaults --data delivery=gated --conflict rej
git status                                      # resolve every *.rej file, then delete it
cargo xtask ci
```

Then configure GitHub (branch protection, required checks, secrets) as in
[repository-setup.md](repository-setup.md#checklist-for-a-new-project), and ship that change as the
first pull request through CI.

## What stays the same

- The gate, `cargo xtask ci`: fmt, clippy, tests, cargo-deny, the spec, layer, tidy and skill
  checks. Never weaken it to ship faster.
- Specs before new behavior, the owner-approved zones and the no-go zones in `AGENTS.md`.
- Small commits, each naming its relation (equivalence, same contract, bug fix, new behavior).

## Build, then review it yourself

Work on a branch or on `main` in your clone. Whoever made the change, a person or an agent,
reviews it against the task's definition of done before shipping: read the whole diff once, check
each acceptance criterion against the code and the tests, and look for behavior the diff removed.
There is no second reviewer and no review round. `just review [task]` asks one Codex model for an
advisory second look; read it, fix what is real, and don't wait for anything else. The
`review-bar` skill and the `review` subagent belong to the gated flow. The exception is code that
can lose data, act without a clear yes, open access or corrupt stored formats: it gets an
independent review of the exact commit ([landing.md](landing.md#not-lighter)).

## The gate on a clean, committed tree

```bash
just test       # refuses a dirty tree; runs cargo xtask ci and a secret scan; stamps HEAD
```

The pre-push hook runs `cargo xtask fast` too (install the hooks once per clone with
`cargo xtask hooks`).

After the change has landed, run the slow lane: `just test-slow` runs every leg of
`scripts/dev/project.sh` on the Linux build host (the gate, the Kani proofs, mutation testing of
what changed, a five-minute fuzz run and, with the formal model, the Lean checks) and reports each.
What it finds is fixed forward. What it does not cover:

| Your change touches | Run |
|---|---|
| `crates/store-pg`, `crates/http-api` or `migrations/` | against a migrated database: `cargo sqlx prepare --workspace --check`, then `cargo nextest run -p store-pg -p http-api --run-ignored only --test-threads 1` ([persistence.md](persistence.md)) |

## Use the dev build once for real

Start the changed program the way a user would and use the changed behavior once: the CLI
(`cargo run -p cli`), a request to the HTTP API, the screen that changed. Look at what it does. A
passing test is not this run; this run catches what the tests never asked.

## Release

A release is a fast-forward push to `main`, a tag and a deploy, with no pull request to wait for:

```bash
just release
```

It refuses a dirty tree or a HEAD that `just test` did not stamp, pushes `main` (fast-forward
only: a rejected push means someone shipped first, so rebase, `just test` and release again), tags
the next `vX.Y.Z`, and runs `just deploy` on every host in the fleet. `just deploy` builds the tag,
verifies its checksums, backs up the data, swaps the service to it and health-checks it, rolling
back by itself when it is unhealthy ([dev-flow.md](dev-flow.md)). Never delete or move a tag.

## Use the deployed version once for real

Repeat the dev-build check against the deployed version (`just status` says which tag runs). If
it fails, fix forward (a new commit, `just test`, `just release`) or `just rollback`, whichever
restores service sooner.

## Record both runs

Write both runs briefly where the change is tracked: the task or issue, a pull request if you
opened one, or the commit message for the dev run. Say what you ran and what you saw:

```text
dev: cargo run -p cli; `1 open`, `2 deposit 100`, `3 withdraw 150` -> rejected: insufficient-funds
deployed v0.1.4: the same three commands -> the same answers
```

## What the gated docs describe

These pages and files describe the gated flow. In a prototype project they are reference for the
day it leaves this flow:

- `docs/trusted-merge.md` (lanes, merge controller, reviewers), `docs/ci-budget.md` and
  `docs/delivery-metrics.md`;
- the branch protection and required checks in `docs/repository-setup.md`, and the verified
  watermark in `docs/release.md`;
- the CI jobs named in `docs/verification-stack.md`: here each is a command you run (the table
  above);
- `.github/CODEOWNERS`: it still names the owner of each path, but with no pull request nobody is
  asked to review.
