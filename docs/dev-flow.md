# Dev flow

Every project made from Felipe's templates builds, checks, ships and runs through the same `just`
commands, with no external CI and no external review service: whoever did the work checks it,
ships it, deploys it and proves it runs. Fix forward. The checks are `cargo xtask` (AGENTS.md); the
recipes wrap them. The scripts are in `scripts/dev/`: `project.sh` is this project's part (the
gate, the slow lane, how the server is built and started), the rest is the same in every project.

| Command | What it does here |
|---|---|
| `just` | Lists the recipes |
| `just lint-fast` | `cargo fmt --check`, `typos`, `cargo xtask tidy`, and the dev-flow scripts parse and pass their self-test. Builds nothing of the project, works on a dirty tree, never stamps. Run it before a commit |
| `just test` | The full gate on a clean, committed tree (tracked and untracked): tool preflight, gitleaks on the commits not yet on the release remote's main, `cargo xtask ci`, then a check that HEAD and the tree did not change during the run. On success it writes HEAD's SHA to `<git common dir>/<project>-tested` |
| `just test-slow` | The slow lane on the Linux build host: sends HEAD to `git config <project>.linuxHost` (default `ws2`) as a git bundle over ssh and runs `cargo xtask ci` and `cargo xtask kani` in `~/ci/<project>` there. `--here` runs it on this machine. Never stamps |
| `just review [task]` | Advisory self-review by one Codex model (`CODEX_MODEL`, default `gpt-6-luna`, read-only) of `git diff origin/main...HEAD` against the task's definition of done: a file, `task-N` (a Vela task) or text. The author reads it and fixes what is real; nobody waits for it |
| `just release` | Ships the tested HEAD: refuses a dirty tree or a HEAD that is not the stamped SHA, pushes `main` fast-forward-only to every release remote, tags the next `vX.Y.Z`, pushes the tag, then deploys to every host in the fleet and reports |
| `just deploy [server]` | Puts the release tag on HEAD on this machine: builds it from `git archive` (never the working tree), writes and verifies `SHA256SUMS`, backs up the role's `data_dir`, swaps the `current` link, restarts the service, health-checks it and rolls back by itself if it is unhealthy; writes a receipt. Run it after `ssh host && cd repo && git pull` |
| `just status` | What runs here: the checkout's commit and tag (and whether it is tested), then per role the runtime, release, commit, running, health, previous release, last backup and last receipt. `--json` for machines |
| `just logs [server]` | Follows this machine's logs (`LOGS_FOLLOW=0` prints the last lines) |
| `just rollback [server]` | Puts the previous release back on this machine and health-checks it; a second rollback goes forward again. It never rewinds data |
| `just host init` | Writes this machine's host profile and, if there is none, a fleet file with `local` |
| `just nightly` | There is no nightly timer in this project: it says so and exits 0 |

`[server]` defaults to every role the host profile lists. This project has one role, `server`:
the ledger HTTP service (`ledger-http serve`, in memory unless `LEDGER_DATABASE_URL` comes from a
cofre key).

## Rules

- **Tested means stamped.** Only `just test` writes the stamp; `just release` refuses any other
  HEAD. A change after the run (a new commit, a rebase) needs `just test` again.
- **Clean means clean.** `test` and `release` refuse tracked changes and untracked files.
- **Main moves only through `just release`** (prototype delivery): fast-forward only; when main
  moved, rebase and test again. A gated project (`delivery: gated`) merges through pull requests
  and CI instead; there `just release` refuses a HEAD that is not every remote's main, and only tags
  and deploys.
- **Every release is a tag**, `vX.Y.Z`, the next patch. Tags are the rollback points; never move
  or delete one.
- **Secrets only through cofre.** A role's `cofre_keys` are injected by
  `cofre run --scope personal --only KEY,...` around the service; no value is ever written or
  printed.
- **No external CI** in a prototype project, and **no feature flags** unless the owner asks.

## Exit codes

| Code | Meaning | Next step |
|---|---|---|
| 0 | ok | |
| 1 | a check failed | fix it |
| 2 | bad usage | read the recipe's usage line |
| 10 | host profile, fleet file or a tool missing | `just host init`, or install the tool |
| 11 | untested or dirty tree, or HEAD is not a release tag (deploy) | commit, `just test` |
| 12 | main moved | rebase on it, `just test`, `just release` |
| 13 | deployed but unhealthy, rolled back | fix forward, release again |

`just review` also exits 3 when the model gave no verdict or timed out: run it again.

## Host profile

`just host init` writes `~/.config/<project>/host.toml` (outside git: it describes this machine):

```toml
project = "rust-template"
roles = ["server"]

[server]
runtime = "launchd"        # process | launchd | systemd | compose
port = 18080
health_url = "http://127.0.0.1:18080/accounts/health-probe"
version_url = "http://127.0.0.1:18080/version"   # must name the deployed commit
health_timeout = 30
data_dir = ""              # backed up before every deploy
cofre_keys = []            # e.g. ["LEDGER_DATABASE_URL"]
```

The health check needs `health_url` to answer 2xx and `version_url`, the service's `GET /version`,
to name the commit `just deploy` built: deploy passes it as `LEDGER_COMMIT` and `LEDGER_TAG`
(`RELEASE_COMMIT` and `RELEASE_TAG` in `scripts/dev/project.sh`), so an old process still answering
counts as unhealthy and is rolled back.

`runtime` is how the role runs: `launchd` (a macOS user agent, `dev.<project>.<role>`), `systemd` (a
Linux user unit, `<project>-<role>.service`), `compose` (a docker compose project `<project>-<role>`
running the image `just deploy` builds from the `Dockerfile` as `<project>-<role>:<tag>`, published
on `127.0.0.1:<port>`, `data_dir` mounted at `/data`, cofre keys passed through; the image id is
kept with the release's checksums and checked before a swap or a rollback) or `process` (a
background process with a pid file, for a quick test; it does not survive a reboot). Releases,
backups, receipts, logs and the `current-<role>` and `previous-<role>` links live in
`~/.local/share/<project>/`.

The fleet, `~/.config/<project>/fleet`, lists the hosts `just release` deploys to, one per line:
`local` for this machine, or `SSH_HOST /path/to/checkout` (that checkout is on `main`; release runs
`git pull --ff-only --tags && just deploy` there). Release remotes are every git remote, or
`git config <project>.releaseRemotes "origin homelab"`.

## One change, start to end

```bash
just lint-fast                 # while working
git commit ...                 # everything: test and release refuse a dirty tree
just review task-123           # optional second look; fix what is real
just test                      # the gate; stamps HEAD
cargo run -p cli               # use the dev build once for real
just release                   # push main, tag, deploy to the fleet
just status                    # the new tag runs and is healthy; use it once for real
```

If the deployed version misbehaves, fix forward (commit, `just test`, `just release`) or
`just rollback`, whichever restores service sooner.
