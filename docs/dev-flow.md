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
| `just test` | The full gate on a clean, committed tree (tracked and untracked): tool preflight, gitleaks on the commits not yet on the release remote's main, `cargo xtask ci`, then a check that HEAD and the tree did not change during the run. On success it writes the stamp, one line `SHA TREE GATE-VERSION OS`, to `<git dir>/<project>-tested` (each worktree its own). It refuses a disk under the host profile's `min_free_gb` (exit 10), waits for one of this machine's gate slots (`gate_slots`), checks the migration ids, prints each phase's time and, over `GATE_BUDGET_S` (default 600 s), warns with the load and the cores: time alone never fails it. When HEAD is the commit that passed here, only rebased over files it does not touch, `gate_quick` (`project.sh`) runs in place of the gate ([landing.md](landing.md#one-full-gate)). |
| `just test-slow` | The slow lane, what runs after landing ([landing.md](landing.md#the-slow-lane)): sends HEAD to `git config <project>.linuxHost` (default `ws2`) as a git bundle over ssh and runs every leg of `SLOW_LEGS` (`project.sh`: `slow_leg NAME`) there, each to its end and each reported, in `~/ci/<project>-slow` (a linked worktree has a tree of its own). `--here` runs it on this machine. A run is recorded in `<git common dir>/<project>-slow`; a leg that looks at what changed starts from the last passing run (`SLOW_BASE`). A leg that needs a Postgres (`with_postgres`) uses the database already named, else starts a throwaway one in Docker. Never stamps. `--attest` (on a clean tree) runs only the gate there, in `~/ci/<project>`, and records the pass in `<git dir>/<project>-attest-<OS>`, which `just release` needs for another OS. On the build host, `~/.local/toolchains/bin` (pinned go, node, pnpm, uv, golangci-lint and osv-scanner, installed user-level) comes first on PATH for these runs only. |
| `just review [task]` | Advisory self-review by one Codex model (`CODEX_MODEL`, default `gpt-6-luna`, read-only) of `git diff origin/main...HEAD` against the task's definition of done: a file, `task-N` (a Vela task) or text. The author reads it and fixes what is real; nobody waits for it. The diff is scanned with gitleaks first: a secret stops the review before anything is sent. |
| `just release` | Ships the tested HEAD: refuses a dirty tree, a HEAD that is not the stamped SHA, a disk under `min_free_gb`, or a fleet OS with no pass (`just test-slow --attest`) for HEAD, or for an earlier commit with no code for another system changed since (`OS_CODE_PATHS`, `OS_CODE_MARKER`); tags the next `vX.Y.Z` (or the version `Cargo.toml`, `pyproject.toml`, `package.json` or `project.sh`'s `project_version` declares, when it is ahead of the last tag) and pushes `main` (fast-forward only) and the tag in one atomic push to every release remote; then deploys in fleet-file order, building on this machine for every fleet host (a host only installs the build). The first host is the canary: if it rolls back or fails, no other host is touched. A host already running the tag, healthy, is skipped, so a rerun deploys only the rest; exit 14 names the hosts not on the tag. Its output is kept in `logs/release-*.log` and scanned with gitleaks; a receipt records the stamp and each host's result. A prototype release then says how the last slow-lane run ended |
| `just deploy [server]` | Puts the release tag on HEAD on this machine: builds it from `git archive` (never the working tree), writes and verifies `SHA256SUMS`, backs up the role's `data_dir`, swaps the `current` link, restarts the service, health-checks it and rolls back by itself if it is unhealthy; writes a receipt. Run it after `ssh host && cd repo && git pull`. It refuses a disk under `min_free_gb`, checks that cofre answers for the role's keys (exit 10 if not), proves the backup opens, and when the release carries a newer schema (its newest migration id) migrates the data before the swap; a release with an older schema is refused. It installs the tag's `scripts/dev` into `~/.local/share/<project>/ops` (checksum, atomic swap, `.prev` kept), records the schema before and after in the receipt, and keeps the newest `keep_backups` backups and releases. Its output is kept in `logs/deploy-*.log` and scanned with gitleaks. |
| `just status` | What runs here: the checkout's commit and tag (and whether it is tested), then per role the runtime, release, commit, running, health, previous release, last backup and last receipt. Health is the probe deploy uses, against the running release's commit: `health_url` answers 2xx and `version_url` (when set) names the commit, or, for a role with no `health_url`, `project.sh`'s `health_check ROLE COMMIT`; the parentheses name the probe when it is healthy and why it is not otherwise (not running, no release here, or the probe's last line of output). `--json` for machines (`health_detail` is that text). It also shows the schema each role's data is at and any drift of the files deploy installed (ops scripts, units): changed, missing, or from another tag than the one running. |
| `just logs [server]` | Follows this machine's logs on a terminal; piped or over ssh it prints the last lines (`LOGS_FOLLOW=1` or `0` overrides) |
| `just rollback [server]` | Puts the previous release back on this machine and health-checks it; a second rollback goes forward again. To a release with an older schema than the data it refuses (exit 10) and lists the backups from that schema; `just rollback ROLE --restore BACKUP` restores one into `data_dir` first (the data it replaces is kept beside it) and says that every change after the backup is lost. |
| `just host init` | Writes this machine's host profile and, if there is none, a fleet file with `local` A project with no roles (a library) gets a profile with none and a fleet with no host, so `just release` tags and pushes and deploys nothing. |
| `just nightly` | How the last slow-lane run ended and how far HEAD has moved since (no timer starts one: `just test-slow` does) |
| `just conform` | Checks this project keeps the dev flow's contract at `scripts/dev/VERSION`; exit 2 on a breach. `just test` runs it. `--update VERSION` copies another version of the reference ([Conformance](#conformance)) |

`[server]` defaults to every role the host profile lists. This project has one role, `server`:
the ledger HTTP service (`ledger-http serve`, in memory unless `LEDGER_DATABASE_URL` comes from a
cofre key).

## Rules

- **Tested means stamped.** Only `just test` writes the stamp; `just release` refuses any other
  HEAD. A change after the run (a new commit, a rebase) needs `just test` again; after a rebase
  over files the change does not touch, that run is the quick checks ([landing.md](landing.md)).
- **Clean means clean.** `test` and `release` refuse tracked changes and untracked files.
- **Main moves only through `just release`** (prototype delivery): fast-forward only; when main
  moved, rebase and test again. A gated project (`delivery: gated`) merges through pull requests
  and CI instead; there `just release` refuses a HEAD that is not every remote's main, and only tags
  and deploys.
- **The delivery mode** comes from `DELIVERY` (or a `delivery` function) in `project.sh`, then
  `delivery:` in `.copier-answers.yml`, then `gated`: a project Copier did not make sets it there.
- **Every release is a tag**, `vX.Y.Z`, the next patch. Tags are the rollback points; never move
  or delete one.
- **Secrets only through cofre.** A role's `cofre_keys` are injected by
  `cofre run --scope personal --only KEY,...` around the service; no value is ever written or
  printed.
- **Disk floor.** `test`, `release` and `deploy` refuse (exit 10) when the disk has less free
  space than the host profile's `min_free_gb`; deploy keeps the newest `keep_backups` backups and
  release folders per role.
- **One gate per machine, first come first served.** `just test` and `just test-slow --here`
  take one of the machine's `gate_slots` in the order they asked: a run that arrives later never
  jumps a waiting one. Every project on the machine shares the slots, so the setting is
  machine-wide, in `~/.config/dev-flow/host.toml` (else the project's host profile; default a
  quarter of the cores, at most one per 8 GB of memory), and a raised value frees waiting runs at
  once. A light run (`GATE_WEIGHT=light` in `project.sh`, or `DEV_FLOW_GATE_WEIGHT=light` for a
  toy or proof run) queues for `light_gate_slots` (default 2) instead. `DEV_FLOW_GATE_PRIORITY=high`
  (a P0 release) queues ahead of normal runs, first come first served among highs; it never stops
  a running gate. `just status` shows who holds each slot and since when.
  Each phase's time is printed, with a warning over `GATE_BUDGET_S`.
- **Migrations.** New files in `migrations/` are `YYYYMMDDHHMM_what.sql`, the UTC minute they were
  written, never "the next integer"; `scripts/dev/migrations-check` (in `lint-fast` and `test`)
  checks the ids are unique, real UTC times (no Feb 30, no Apr 31) and in order. A release only expands the schema; drops and
  renames ship at least one release later.
- **Backup, then migrate, then check.** A deploy backs up `data_dir`, only with twice its size
  free (exit 10), and proves the backup opens before it migrates; the receipt records the schema
  before and after and the proof. Where opening the data once more would not fit in the machine's
  free memory (`open_memory_mb` in `project.sh`, default three times the data plus 64 MiB), the
  proof is skipped and the receipt says so, and a `--restore` there refuses (exit 10). `just
  rollback` to an older schema needs `--restore BACKUP`; a backup restores only at exactly the
  schema of the release it goes back to, after the role is stopped and pointed at that release. A
  rollback never prunes, so a refused one loses no backup. Deploy and rollback first check the
  tools they need, the kit's and `DEPLOY_TOOLS` in `project.sh` (exit 10). A release that fails
  its health check after the data's schema changed since the backup (deploy migrated it, or the
  service did on start, even to exactly the new schema; `live_schema_of ROLE` in `project.sh`
  reads it from the data) has the backup restored, the data it replaces kept beside it, before the
  previous release starts again: the safe default, whatever the migrations promise. Optional `project.sh`
  hooks: `release_schema_of DIR` (a release's schema, when migrations are not named
  `YYYYMMDDHHMM_*.sql`), `health_check ROLE COMMIT` (health without a `health_url`, for deploy, rollback and `just status` alike), and
  `DEV_FLOW_DATA_HOME` moves the data home.
- **The build host's trees stay bounded.** `just test-slow` keeps each project's tree in
  `~/ci/<project>` on the Linux build host. Below `attest_min_free_gb` free (default 20, in that
  machine's `~/.config/dev-flow/host.toml`) it refuses to start (exit 10) and names the biggest trees;
  after a green run it deletes build-cache files (`target`, `node_modules/.cache`, `.pytest_cache`
  and the like) not modified in `cache_days` (default 7), or runs `cache_sweep DIR DAYS` from
  `project.sh`, and removes those caches when the tree is still over `attest_max_gb` (default 20).
  `just test-slow --sizes` shows the build host's free space and trees.
- **One release at a time per project.** `just release`, `deploy` and `rollback` take a lock per
  project under `~/.local/state/dev-flow/locks/`, shared by every checkout on the machine; while
  another holds it they exit 10 naming the holder (a deploy that release runs goes on).
- **Host scripts from the tag.** Deploy installs the tag's ops scripts and the service units with a
  checksum each; `just status` shows drift.
- **Secrets never on a command line or in a kept log.** Values reach a process through
  `cofre run`'s environment, never its arguments; release and deploy logs, and the diff
  `just review` sends out, are scanned with gitleaks, and a hit fails the step.
- **Every OS that gets a release has passed** its gate: this machine's stamp for the commit, and
  `just test-slow --attest` for another OS when something since its last pass touches code for it.
- **Break things on a throwaway instance.** Prove a broken deploy's automatic rollback, a refused
  rollback, `--restore` and new deploy logic on a scratch role (its own port, data directory and
  service), never on a production host; there run only `just status`, `just logs`, a real
  `just release` and `just rollback`.
- **One dev flow, as a contract.** Every project has the same verbs, exit codes, gate and release
  rules; rust-template's `scripts/dev/` is the reference implementation, which a project copies or
  matches with scripts of its own. `just conform` fails `just test` on a breach
  ([Conformance](#conformance)).
- **No external CI in the flow**: `just test` on the machine is the gate; a GitHub workflow, if a
  project keeps one, gates nothing the dev flow waits for. **No feature flags** unless the owner
  asks.
- **Builds only on the release machine.** A fleet host installs, restarts and health-checks the
  build it is sent; it runs no compiler or package manager.

## Exit codes

| Code | Meaning | Next step |
|---|---|---|
| 0 | ok | |
| 1 | a check failed | fix it |
| 2 | bad usage, or the project breaks the dev flow's contract | read the recipe's usage line; for a breach, `just conform` names it |
| 10 | host profile, fleet file or a tool missing, a disk under `min_free_gb` or without twice a backup's size, a secret store that does not answer, or a rollback this machine cannot check | `just host init`, or install the tool |
| 11 | untested or dirty tree, or HEAD is not a release tag (deploy) | commit, `just test` |
| 12 | main moved | rebase on it, `just test`, `just release` |
| 13 | deployed but unhealthy, rolled back | fix forward, release again |
| 14 | released, but some fleet hosts are not on the tag (named) | fix those hosts, `just release` again: it deploys only to them |

`just review` also exits 3 when the model gave no verdict or timed out: run it again.

## Host profile

`just host init` writes `~/.config/<project>/host.toml` (outside git: it describes this machine):

```toml
project = "rust-template"
profile_schema = 1         # the layout of this file; deploy and rollback refuse an older one
roles = ["server"]
min_free_gb = 2            # test, release and deploy refuse under this much free disk
keep_backups = 5           # backups and release folders kept per role

[server]
runtime = "launchd"        # process | launchd | systemd | compose | project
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

A role may also have to **settle**: with `settle = N` (seconds, per role; default 0) deploy keeps a
new release only if its health holds every second for N seconds after it first answers, and its
cgroup (its systemd unit's, else the container's) spends less than `max_memory_stall_pct` (default
25) of that time fully stalled on memory (Linux PSI); otherwise it rolls back, exit 13. It says the
memory peak and warns over 80% of the limit. It measures where the role runs: `project_memory_stall_us ROLE`
(microseconds fully stalled so far) and `project_memory_peak ROLE` (`PEAK MAX` in bytes) in
`project.sh` win when defined, for example over the ssh a `project` role is deployed with; a
`project` role without them is never measured on this machine. Where nothing can be measured
(macOS, no hook) it settles on health alone, and says so. A release that opens its data with more memory than the box has passes the first
health check, then stalls the box: settling catches it.

`runtime` is how the role runs: `launchd` (a macOS user agent, `dev.<project>.<role>`), `systemd` (a
Linux user unit, `<project>-<role>.service`), `compose` (a docker compose project `<project>-<role>`
running the image `just deploy` builds from the `Dockerfile` as `<project>-<role>:<tag>`, published
on `127.0.0.1:<port>`, `data_dir` mounted at `/data`, cofre keys passed through; the image id is
kept with the release's checksums and checked before a swap or a rollback) or `process` (a
background process with a pid file, for a quick test; it does not survive a reboot) or `project`
(the project runs the role itself, for example on another box as another user: `project.sh`
defines `project_start ROLE RELEASE`, `project_stop`, `project_running`, `project_logs ROLE FOLLOW`
and, for its data, `project_backup ROLE FILE` and `project_restore ROLE FILE`). Releases,
backups, receipts, logs and the `current-<role>` and `previous-<role>` links live in
`~/.local/share/<project>/`.

The fleet, `~/.config/<project>/fleet`, lists the hosts `just release` deploys to, one per line:
`local` for this machine, or `SSH_HOST /path/to/checkout [build_on=BUILDER]` (that checkout is on
`main`). No fleet host builds: the release machine builds the tag for that host's roles
(`just deploy --build-only`), sends the build over ssh, and the host only installs, restarts and
health-checks it (`git pull --ff-only --tags && just deploy --artifact`). A host of another platform
(`uname -sm`) than the release machine needs `build_on=BUILDER`, a fleet host of its platform that
builds in its own checkout; without one, release refuses that host (exit 10). Release remotes are
every git remote, or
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
just test-slow                 # after landing: every slow leg; fix forward what it finds
```

If the deployed version misbehaves, fix forward (commit, `just test`, `just release`) or
`just rollback`, whichever restores service sooner.

## Conformance

Every project keeps the same dev-flow contract: the same verbs and their arguments, the same exit
codes, the same gate (`just test` on a clean committed tree, the only gate: no external CI) and
release (fast-forward `main`, a `vX.Y.Z` tag, deploy with a health check and automatic rollback),
builds only on the release machine, and the same disk-floor and backup-before-migrate rules. The
reference implementation is `scripts/dev/` in
[pingu1m/rust-template](https://github.com/pingu1m/rust-template) at the version in
`scripts/dev/VERSION` (semver); the tag `dev-flow-vX.Y.Z` there is that version. A project copies
it and adds its hooks in `scripts/dev/project.sh`, or keeps scripts of its own that meet the
contract.

**Adopting the kit:** rewrite every fleet host's profile with `just host init --force` before the
first release. A profile another tool wrote (or one older than the kit's `profile_schema`) is
refused by deploy and rollback (exit 10; `just release` then exits 14 naming the host), so no host
deploys with a runtime its old profile names; `just conform` notes this machine's. A profile
written by hand in host init's layout (project, roles, a `[role]` table with its runtime) needs
only the line `profile_schema = 1` at its top level, before the first table: `just host init --check` says so, and
`just host init --check --fix` adds it once its roles and runtimes are checked. Paths `project.sh`
sets (`DEV_FLOW_DATA_HOME`, `DATA_HOME`, `XDG_*`) count: the kit derives its folders after loading it.

`just conform` (and so `just test`) fails with exit 2, naming every breach, when a standard recipe
(`lint-fast`, `test`, `test-slow`, `review`, `release`, `deploy`, `status`, `logs`, `rollback`,
`host`, `nightly`, `conform`) is missing or its line (name and arguments) differs from
`scripts/dev/STANDARD`, when this file's sections or exit-code rows differ from it, or when the
deploy script cannot install the release machine's build (`--artifact`). Scripts that differ from
the reference (`scripts/dev/MANIFEST`) and GitHub workflows on push or pull requests are listed as
notes. A project may add recipes and write its own text under these sections. Needs the reference leaves to a project's own scripts (a private CA for `health_url`, another
`version_url` shape, migration ids in another format) stay there; the contract still holds.

An improvement goes to rust-template first: change `scripts/dev/`, raise `VERSION`, run
`just conform --write` last (in rust-template a MANIFEST or STANDARD that no longer matches the kit
fails `just conform`, so a stale one is never tagged), release (the release tags `dev-flow-vX.Y.Z`). A project that copies the
reference runs `just conform --update X.Y.Z`, adjusts `project.sh` if the new version asks, and
releases. `just conform --remote` checks the copied `MANIFEST` and `STANDARD` against the tag.
