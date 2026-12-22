# Repository setup

The settings below live in GitHub and in your accounts, not in files, so the template can't apply
them. Do them when you create a project.

**A private repository on a free GitHub plan enforces none of the server-side rules below.**
Rulesets, branch protection, required checks, required code-owner review, the merge queue and a
protected `verified` branch all answer `HTTP 403 Upgrade to GitHub Pro or make this repository
public` there (seen on a test project). On such a repository anyone with write access can merge a
red PR, and `gh pr merge` needs no `--admin`; the human-ownership layer (CODEOWNERS) is advisory.
What still works: CI runs and reports, the agent's local permissions and hooks (`.claude/`), and
`verify-main`, which refuses to move `verified` past a red commit, so a deploy that reads `verified`
stays safe even when `main` goes red. The real options:

| Option | What you get |
|---|---|
| Make the repository public | Every rule below, free |
| A paid plan (GitHub Pro for a personal account, Team or Enterprise for an organization) | Every rule below on a private repository |
| Stay private and free | CI results are advisory: a bot or merge controller holds the only merge credential and merges only green PRs ([trusted-merge.md](trusted-merge.md#private-repositories-on-a-free-plan)); people agree not to merge red; `verify-main` is the alarm after merge. The free plan's 2,000 private Actions minutes last about 25 merges a month with this pipeline; after that no job starts until you set a spending limit, go public or trim jobs ([ci-budget.md](ci-budget.md#private-repositories-on-the-free-plan)) |

## Checklist for a new project

1. **Create from the template with Copier**, not GitHub's template button, so the project can
   receive template updates:

   ```bash
   uvx --from 'copier==9.19.1' copier copy --vcs-ref HEAD git@github.com:pingu1m/rust-template.git <dest>
   ```

   Without a terminal (an agent, a script, CI) Copier can't ask, so answer on the command line:

   ```bash
   uvx --from 'copier==9.19.1' copier copy --defaults --data owner=<you> --data formal_model=false \
     --vcs-ref HEAD git@github.com:pingu1m/rust-template.git <dest>
   ```

   Why the SSH URL and `HEAD`, and why never a local path:
   [template-sync.md](template-sync.md#creating-a-project). It asks for `project_name`, `owner`
   (no default: the template's author is never a project's owner), `formal_model` (default
   false: no Lean model, no Aeneas; Kani stays on) and `delivery` (default gated; `prototype` has
   no CI and needs none of the GitHub settings below: `docs/prototype-flow.md`), and fills in the
   CODEOWNERS, `LICENSE` and `ops/slo.yaml` owner lines and the project README. Answer `formal_model` true only for rules
   that pass [Should this be proved?](deeper-verification.md#should-this-be-proved); you can turn
   it on later ([deeper-verification.md](deeper-verification.md#the-formal-model-is-opt-in)).
2. **Set ownership:** the owner line of the example spec (the rename below keeps it; your own spec
   gets yours), and the opening paragraph of `AGENTS.md` (it describes the example domain). The
   crates carry no `repository` URL: they are never published (`publish = false`), so there is
   nothing to point at the template.
3. **Branch protection on `main`** (a ruleset):
   - Require a pull request before merging.
   - Require status checks: `gate`, `kani`, `fuzz` and `mutants`, plus `lean` in a project with
     the formal model (`aeneas (experimental)` stays advisory; add `store-integration` once its
     run time is known; `package` and `evidence-bundle` stay optional). On a pull request `kani`
     only compiles the harnesses and `mutants` only lists the mutants: both run in full after the
     merge ([landing.md](landing.md#the-slow-lane)).
   - Require review from code owners.
   - Block force pushes and branch deletion.
   - Enable the **merge queue**; the CI workflow already runs on `merge_group`. Starting values:
     build concurrency 10, group size (maximum PRs per merge) 5, minimum group size 1, status-check
     timeout 35 minutes (a little above `kani`'s 30-minute job limit, the slowest job the queue
     runs). Raise
     concurrency and group size as the queue grows, shrink groups when their failure rate rises
     ([ci-budget.md](ci-budget.md#merge-queue-and-revert-as-volume-grows); the values are opinion).
   - **Plan note:** on a free personal account, rulesets and branch protection only work on
     **public** repositories; see the top of this page for what that means and the options.
4. **Give agents their own identity:** a GitHub App or bot account for agent commits and PRs, with
   no admin rights and no merge rights. If agents push as the owner, "requires code-owner review"
   can't be enforced, because nobody can approve their own PR.
5. **Give the merge controller the only merge credential** (see [trusted-merge.md](trusted-merge.md)).
6. **Signed evidence:** GitHub artifact attestations work on public repositories or organization
   plans; on a private personal repository the CI steps skip and the evidence files
   (`evidence.json` from `gate`, `bundle.json` from `evidence-bundle`) are uploaded unsigned.
7. **Actions are pinned to full commit SHAs** with the release in a trailing comment
   (`actions/checkout@<sha> # v7.0.1`). Update them on purpose, in their own PR, to the latest
   release that is at least 3 days old (the cooldown rule below applies to actions too); the three
   sibling templates use the same action versions. In *Settings → Actions → General*, turn on
   "require actions to be pinned to a full-length commit SHA" (official, since August 2025), so an
   unpinned workflow fails.
8. **Secrets:** turn on **secret scanning and push protection** (free on public repositories; a
   private one needs GitHub Secret Protection, $19 per active committer per month). Agents push as
   the GitHub App, so a push-protection block stops the agent; only the owner bypasses, with a
   reason. CI also runs gitleaks on each change. Agents run without production credentials, with
   short-lived scoped tokens and the sandbox in [security.md](security.md#the-controls). Never put
   secrets in the repository.
9. **Dependency updates:** install the Renovate GitHub App on the repository; it reads
   `renovate.json`. Renovate's own automerge goes through the merge queue, so lane-A patch bumps
   still pass every required check.
10. **Protect the `verified` branch** with a ruleset: block force pushes and deletion, and allow
    updates only from GitHub Actions, so only `verify-main.yml` moves it. Deploys read `verified`,
    never `main` ([release.md](release.md#the-watermark-last-fully-verified)). On a free private
    repository this ruleset is refused too, so `verified` is an ordinary branch anyone with write
    access can push.
11. **Create the issue labels** the change-request form and triage use; a label that doesn't
    exist is not added (works on a free private repository):

    ```bash
    gh label create needs-triage --description "New request, not yet classified" --force
    gh label create needs-clarification --description "Waiting for answers before work starts" --force
    ```

**A solo project:** GitHub refuses `gh pr review --approve` on your own PR, so with one person
nobody can record an approval and "require review from code owners" can't be on. Until a second
person or an agent identity (step 4) exists, the owner's merge of a spec PR is the approval; say so
in the PR. The same holds in lane D (a migration, a stored-event change, a gate): write
`Human reviewer: solo owner: my merge is the review` and the "Why this is correct" paragraph
yourself before merging, naming the evidence you checked; the agent never drafts it.

## Starting a new project

Everything below encodes the example domain. Do it as three PRs, in this order; each is green on
its own, so `verified` moves after each merge
([release.md](release.md#a-new-projects-first-merges)).

**Pick two names first.** The rename takes your product's name, which goes into binaries,
environment variables, telemetry and the image tag. The example keeps its spec, scenarios and
corpus under that name until step 3, so your spec (step 2) needs another name: the domain's noun,
such as `bucket` for a product called `quota`. The spec's file name is also its scenario and corpus
folder name.

**1. Rename the example domain** (one PR, before anything else):

```bash
cargo xtask rename quota      # your product's name: lowercase snake_case
cargo fmt --all               # a longer name can push a line over the width
cargo xtask ci
```

The tool replaces the name in its three spellings (lower, CamelCase and upper case) in every
tracked file and moves every path that contains it: the spec, the scenarios, the event corpus, the
API contract, the Lean model and oracle and the Aeneas proofs (when the project has them), the
binaries (`<name>`, `<name>-http`), the environment variables (`<NAME>_LISTEN`, `<NAME>_DATABASE_URL`), the telemetry names
(`<name>.command`, `<name>.commands`, `<name>.invariant.violations`), the image tag in
`.github/workflows/ci.yml`, `ops/slo.yaml`, the skill and its eval cases, and the docs. It leaves
`migrations/` alone (append-only, and they don't name the domain), refuses to run on a dirty
working tree, prints every file that still names the old name, and lists each example corpus
file, under its old and its new path, in `append-only-bootstrap.txt` under `.github/` (below). The
owner commits that file: `.github/` is theirs (CODEOWNERS; agents are denied edits there). Domain
words that aren't the name (`account`, `deposit`) change when you replace the domain in step 3.

**2. The spec PR:** add your spec as a new file, named after your domain, from
`specs/_template.md` with `**Status:** draft`, and your scenarios in `contracts/<domain>/`, under
the domain's name, not the product's (above). A draft's evidence that doesn't exist yet is reported as pending, so this PR is green before the
implementation exists ([spec-governance.md](spec-governance.md#the-spec-package)); the gate's
replay-check and the example's contract tests skip a draft's scenarios. The event corpus
(`contracts/events/<domain>/`) waits for step 3, with the code that writes it: replay-check fails a
draft spec that has one. A later change to an approved spec keeps it approved
([changing an approved spec](spec-governance.md#changing-an-approved-spec)). Keep the renamed example
spec and its scenarios until step 3: the example's tests check against them. No two specs may
cite the same test, so the new spec names its own.

**3. The implementation PR:** replace the example domain, write the evidence the spec names, and
set the spec to `approved`; from then on spec-evidence is strict and replay-check reads
`contracts/<domain>/` and every version folder in `contracts/events/<domain>/`. Delete the example
spec, scenarios and corpus with the example code, in the same step that approves yours: the example
spec cites the example's tests, so spec-evidence fails once they are gone. This PR is new behavior
in every crate, so plan it at the frontier or mid tier, not as one cheap plan
([plans/README.md](../plans/README.md#tier)). Replace each item below, or delete it; keep the
shape. `cargo xtask ci --keep-going` names every failing gate in one run. When you delete an
example file, tidy lists every doc that still names it: that list is the docs to update (the docs
that describe the example, such as `docs/operations.md` and `docs/persistence.md`, name its files
on purpose).

| What | Where | What to do |
|---|---|---|
| The domain code | `crates/domain/src/` (account, command, event, money, error, upcasting, projection, invariants) | Write your deciders with the `decider-core` skill; keep the core `no_std` |
| Its evidence | `crates/domain/tests/it/` (properties, contracts runner), `crates/domain/src/proofs.rs` (Kani), `crates/store-laws/`, `crates/app/tests/it/` | One property, proof or law per invariant; `crates/domain/tests/it/contracts.rs` runs `contracts/<domain>/`. New Kani harnesses are checked by the `kani` CI job (below) |
| The shell | `crates/app/`, `crates/store-pg/`, `crates/http-api/`, `crates/cli/` and its fuzz target `fuzz/fuzz_targets/parse_command.rs` | Keep the effects here; regenerate `.sqlx/` with `cargo sqlx prepare --workspace` |
| The store schema | `migrations/` | The template's `0001_events.sql` creates the generic `events` and `projection_checkpoints` tables and the example's `account_summaries`. Either keep it and add `<YYYYMMDDHHMM>_<yours>.sql`, named for the UTC minute (retire `account_summaries` with a later contract migration: [persistence.md](persistence.md#retiring-a-table)), or replace it through the allowance below: write your own `<YYYYMMDDHHMM>_<yours>.sql` first, then delete the example's (and its name from `MIGRATIONS_LEGACY` in `scripts/dev/project.sh`) (`git rm` of the folder's only file removes the folder too). `PROJECTIONS` in `crates/store-pg/src/projection.rs` names every checkpoint row. Either way, no migration in this PR drops `account_summaries`: squawk (CI's `store-integration` job, and `cargo xtask ci` when it is installed) bans `DROP TABLE`, so keep the unused table and retire it later |
| The event corpus | `contracts/events/<domain>/` | Delete the example corpus files (the rename put them in the allowance) and add your own in a new folder, with its own `expected-state.json`: your domain's name, or `v2` if the domain kept the renamed name, because a listed path may be deleted but never written again. Point `crates/app/tests/it/corpus.rs` and `crates/cli/tests/it/replay_check.rs` at it; the gate's replay-check finds every version folder itself |
| The HTTP layer and the API contract | `crates/http-api/src/` and `crates/http-api/tests/it/`, `contracts/api/<domain>.openapi.json` | Change the routes and their tests together, then regenerate the contract in the same step with `cargo run -p http-api -- openapi > contracts/api/<domain>.openapi.json` and commit it; `crates/http-api/tests/it/contract.rs` fails on a stale one |
| The rejection codes | the code table in `docs/operations.md` | One row per error code. `cargo xtask skill-eval` compares codes with this repository's own `error.rs`, so it follows your domain |
| Telemetry and SLOs | `crates/http-api/src/telemetry.rs` and `ops/slo.yaml` | Keep the metric names and the SLO in step |
| The Lean model and oracle (formal model only) | the `lean-model` folder in `verification/`, and `lean_oracle.rs` in `crates/domain/tests/it/` (the oracle's sequence separator is `---`; point `LEAN_ORACLE` at an oracle built elsewhere); also `spec-mutants.sh` and `TRUSTED-BASE.md` in `verification/` and the evidence table in [deeper-verification.md](deeper-verification.md#running-examples), which name the example's theorems | Model your rules, or drop Lean (below). `spec-mutants.sh` mutates the example's model by exact text and stops at the first text it can't find, so rewrite its mutations with the model; keep one trusted-base row per check. The CI `mutants` jobs skip the oracle's tests by module (`lean_oracle::`), so their names are yours to choose |
| Aeneas (formal model only) | the `aeneas` folder in `verification/` and `extract-items.txt` in it (the Rust items it translates) | List your `decide` and `evolve` rules, then either regenerate the translation (`extract.sh` in that folder, or commit the file the `aeneas` job uploads when it is stale) and re-prove, or drop Aeneas (below) in the same series |
| The trusted base | `verification/TRUSTED-BASE.md` | Keep one row per check. Without the formal model the file has only the Kani rows; rewrite them for your harnesses' names |
| The `replay-matches` requirement | `REQUIRED_INVARIANT` in `xtask/src/spec_evidence.rs` | Keep it (every domain is event-sourced); point your spec's `replay-matches` row at your replay property |
| The skill eval | `.agents/skills/decider-core/SKILL.md` and its eval cases in `.agents/skills/decider-core/eval/cases.md` | Rewrite the cases for your domain's commands |
| The issue form | `.github/ISSUE_TEMPLATE/change-request.yml` | Its `area` example uses placeholders; add your paths if you like |
| The owner | CODEOWNERS, `LICENSE` and `ops/slo.yaml` (Copier filled them in) and your spec's header | Use the same owner everywhere |
| Example words in prose | anywhere tidy doesn't look: `ARCHITECTURE.md`'s codemap, `README.md`, endpoint names in `docs/persistence.md` and `docs/operations.md` | Tidy lists stale paths, not bare file names or words. Before the implementation PR, run `git grep -n -i -e account -e deposit -e withdraw -e balance` and rewrite or delete each hit that describes your project. The template's manual (`docs/` pages such as functional-patterns, code-quality, deeper-verification, test-quality, verification-stack) uses the bank example to explain the template itself, and `copier update` keeps it in sync: leave those examples, and fix only the paths tidy lists |
| If you rename `crates/domain` | `REQUIRED_LINES` in `xtask/src/tidy.rs`, `xtask/layers.toml`, the `exclude_globs` in `.cargo/mutants.toml`, the `-p domain` arguments in `.github/workflows/ci.yml` and `KANI_ARGS` in `xtask/src/kani.rs`, and the codemap in `ARCHITECTURE.md` | Change them together |

**Replacing the example corpus and migration once.** Tidy keeps `migrations/` and the corpus
`.json` files append-only against `origin/main`, and Copier puts the template's on `main` in the
first commit. So the owner lists the example paths to delete in `append-only-bootstrap.txt` under
`.github/` (one exact file path per line; folders are not accepted, so the project's own corpus
files beside them stay protected; the rename writes the corpus entries, and the owner adds the
example migration's path, `0001_events.sql` under `migrations/`, only if replacing it). Tidy then
accepts deleting a listed file, never editing one; without the file nothing is exempt. CODEOWNERS routes it to the owner, agents
can't edit it (`.claude/settings.json` denies `.github/`), and the evidence file records it. Delete
it once the example domain is gone. READMEs in the corpus folder are prose, not history, and may
change.

**Kani locally.** `cargo kani` needs `cargo install --locked kani-verifier && cargo kani setup`,
which downloads its own toolchain, so most people let the `kani` CI job check new harnesses. It runs
them in parallel with Kani's terse output: each starts with `Thread <n>: Checking harness
<name>...`, and that thread's result block ends in `VERIFICATION:- SUCCESSFUL` or `FAILED` with
the failed check, a count such as `2 of 2 cover properties satisfied`, and `Verification Time`. A
cover that is not satisfied means the harness proves nothing for that path, and the job fails on
it (Kani alone would pass it); run the harness alone (`cargo xtask kani --harness <name>`) and read
`target/kani/kani.log` to see which `kani::cover!` it is. Each harness has a time limit
([ci-budget.md](ci-budget.md#kani)); a slow one is narrowed as in
[deeper-verification.md](deeper-verification.md#slow-kani-harnesses).

**Dropping a verification layer you don't need.** Fewer layers is a legitimate choice for a domain
where a wrong answer is cheap; it is a gate change, so the owner makes it in its own PR, and every
spec row that names the dropped evidence needs new evidence first. A project generated with
`formal_model` false already has no Lean model and no Aeneas; the Lean and Aeneas rows below are
for a project that answered true, and adding them later is in
[deeper-verification.md](deeper-verification.md#the-formal-model-is-opt-in).

| Drop | Delete | CI job | Required check |
|---|---|---|---|
| Kani | `proofs.rs` in `crates/domain/src/` and its `mod proofs` in `crates/domain/src/lib.rs`, the `kani` row in `docs/ci-budget.md`, the `cfg(kani)` line in `Cargo.toml`, `xtask/src/kani.rs` and its `kani` command in `xtask/src/main.rs`, the `exclude_globs` entry in `.cargo/mutants.toml` | `kani` in `ci.yml`, and `kani` from `evidence-bundle`'s `needs` and arguments | remove `kani` |
| Lean model | the `lean-model` folder and `spec-mutants.sh` in `verification/`, `lean_oracle.rs` in `crates/domain/tests/it/` and its `mod` line, the `lean` row in `docs/ci-budget.md`, the Lean rows of `verification/TRUSTED-BASE.md`, the `lean_oracle::` filter in the `mutants` steps of `ci.yml` and `verify-main.yml` | `lean` in `ci.yml`, and `lean` from `evidence-bundle` | remove `lean` |
| Aeneas | the `aeneas` folder in `verification/` and its line in `.dockerignore`, its row in `docs/ci-budget.md`, the Aeneas section of `verification/TRUSTED-BASE.md` | the `aeneas.yml` workflow | none (advisory) |
| Lean and Aeneas both | also `check-axioms.sh` in `verification/` | as above | as above |

The setup docs name the deletable files without their folder, so tidy stays green on them. Tidy
lists every other doc that names a deleted path; the formal model is also described in prose that
names no path, in `AGENTS.md`, `docs/deeper-verification.md`, `docs/verification-stack.md`,
`docs/README.md` and `docs/onboarding.md`. Run `git grep -n -i -e lean -e aeneas` (or `-e kani`)
and rewrite each hit that still describes the dropped layer as present.

Keep `gate`, `fuzz` and `mutants`: they need no proof skills.

## Local tools

```bash
rustup toolchain install                       # the pinned toolchain
cargo install --locked cargo-nextest cargo-deny cargo-machete typos-cli cargo-shear@1.14.1
cargo install --locked prek@0.6.0              # git hooks (`cargo xtask hooks`); needs gitleaks 8.30.1
cargo install --locked cargo-mutants           # optional locally; CI runs it after merges
cargo install --locked kani-verifier && cargo kani setup   # optional locally; CI runs it after merges
```

## Toolchain and supply chain

- Bump `rust-toolchain.toml` and `rust-version` on purpose, together, in their own PR.
- **Cooldown rule (same in all three templates):** never take a dependency version published
  less than **3 days** ago. Two settings carry it, and **the bot's wait must equal the package
  manager's floor**: a shorter wait opens PRs that fail to lock, a longer floor delays the fixes the
  bot opens at once. Security updates skip the bot's wait; if a floor blocks an urgent fix, the
  exception is per package, in a lane-D PR. Hijacked releases are often pulled within hours
  (arrayref 0.3.10 was live for 86 minutes), and 3 days is the Renovate and Dependabot default
  (official). Here: Renovate waits 3 days (`renovate.json`), and that is the only floor, because
  Cargo's publish-age setting is still nightly-only; `.cargo/config.toml` carries it as a comment
  until a stable release has it. Lock-file maintenance stays off, because Renovate exempts it from
  the wait. Details and the rest of the cadence: [upgrade-cadence.md](upgrade-cadence.md).
- **Licences:** `deny.toml` holds the allow-list (MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception,
  BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0). The siblings use the same list plus 0BSD and
  PSF-2.0; anything else is an owner-approved exception with a reason. `cargo deny` also fails on
  any RustSec advisory and any source other than crates.io.
- **SBOM and provenance:** CI writes a CycloneDX SBOM of the `cli` binary and attests it with the
  evidence bundle: SLSA Build L2 from GitHub attestations alone, on public repositories or plans
  that include attestations ([release.md](release.md#packaging-provenance-and-sbom)).
- New dependencies are a human decision: an agent proposes the crate, its docs.rs link and why std
  or existing dependencies don't do. Consider `cargo vet` for audited dependencies on critical
  projects.
- `build.rs` scripts and procedural macros run code at build time, so a malicious or typo-squatted
  crate runs before any review. Run agents in the sandbox from [security.md](security.md#the-controls).
