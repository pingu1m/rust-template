# Prototype flow

**Status:** built: a project generated with Copier's `delivery` answer `prototype` gets this page,
no `.github/workflows/` and no pull-request form, and its `AGENTS.md`, README and pre-push hook
follow this flow. A gated project (the default) doesn't get this page; in the template it is the
reference. The release recipe below is documented only; the deploy step is yours to write.

The prototype flow is for software that has not proven its value yet and has to move fast. It
drops three things the gated flow has: external CI, reviewers other than the author, and the wait
for a pull request. What proves a change is running it, twice: the dev build, then the deployed
version. The local gate stays and checks exactly what it checks in a gated project; only who
reviews and where the gate runs change.

```text
build -> review it yourself against the definition of done -> commit -> cargo xtask ci (clean HEAD)
      -> use the dev build once for real -> push main, tag, deploy -> use the deployed version once
      -> record both runs              (a failure at any step: fix forward, or roll back)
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
There is no second reviewer, no LLM review pass and no review round. The `review-bar` skill and
the `review` subagent belong to the gated flow; don't wait for them.

## The gate on a clean, committed tree

```bash
git status --porcelain      # must print nothing: what is gated is the commit you ship
cargo xtask ci
```

The pre-push hook runs `cargo xtask ci` too (install the hooks once per clone with
`cargo xtask hooks`). Nothing else runs the checks a gated project's CI runs, so run the ones your
change touches:

| Your change touches | Run |
|---|---|
| `crates/domain` | `cargo xtask kani` |
| any Rust code | the diff-scoped `cargo mutants` command in `AGENTS.md` |
| `crates/cli`'s parser | `cd fuzz && cargo +nightly fuzz run parse_command -- -max_total_time=60` |
| `crates/store-pg`, `crates/http-api` or `migrations/` | against a migrated database: `cargo sqlx prepare --workspace --check`, then `cargo nextest run -p store-pg -p http-api --run-ignored only --test-threads 1` ([persistence.md](persistence.md)) |
| the Lean model, with `formal_model` | the commands in [deeper-verification.md](deeper-verification.md#running-examples) |

## Use the dev build once for real

Start the changed program the way a user would and use the changed behavior once: the CLI
(`cargo run -p cli`), a request to the HTTP API, the screen that changed. Look at what it does. A
passing test is not this run; this run catches what the tests never asked.

## Release

A release is a fast-forward push to `main`, a tag and a deploy, with no pull request to wait for.
Keep these steps as one script in the repository (under `ops/`), so every release runs the same
ones and stops at the first failure:

```bash
#!/usr/bin/env bash
# Ships the committed HEAD: run it after the dev-build check.
set -euo pipefail
test -z "$(git status --porcelain)" || { echo "commit everything first" >&2; exit 1; }
git fetch origin
git merge-base --is-ancestor origin/main HEAD \
  || { echo "main moved: rebase on origin/main, then run this again" >&2; exit 1; }
cargo xtask ci                                  # the gate, on exactly what ships
git push origin HEAD:refs/heads/main            # fast-forward only; never --force
last=$(git describe --tags --abbrev=0 --match 'v*' 2>/dev/null || echo v0.0.0)
next=$(echo "$last" | awk -F. -v OFS=. '{ $3 += 1; print }')
git tag -a "$next" -m "$next"
git push origin "$next"
# The deploy step plugs in here: one command that deploys the tagged commit "$next".
```

A rejected push means someone shipped first: rebase on `origin/main` and run the script again.
Never delete or move a tag.

The deploy step is the project's own: one command, kept in the repository, that builds the tagged
commit (the `Dockerfile` image, or a binary), rolls it out, and can roll back to the previous tag.

## Use the deployed version once for real

Repeat the dev-build check against the deployed version. If it fails, fix forward (a new
commit, the gate, a release) or roll back (deploy the previous tag), whichever restores service
sooner.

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
