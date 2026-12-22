# Release and deploy

**Status:** built: the signed evidence bundle and SBOM, a container image (`Dockerfile`) built
with provenance and an SBOM by the `package` CI job, and the verified watermark
(`.github/workflows/verify-main.yml`). Not built, and the **recommended next step** in this order:
a deploy target and `deploy.yml`, release PRs for published crates, canary and rollback, and deploy
events. Feature flags only when the owner asks ([rules](#feature-flags)). Merge on evidence,
release separately: that principle is in [trusted-merge.md](trusted-merge.md#after-merge).

## What the evidence says

- **Nobody releases each PR alone.** Facebook merged over 1,000 diffs a day and shipped through
  employees, then 2%, then 100%; Slack runs about 12 deploys a day through a 2% canary then
  10/25/50/75/100%; GitHub deploys merge-queue groups of 30 or more (study, self-reported).
- **Automatic rollback has the best evidence.** Slack cut customer-impact hours about 90% from the
  peak and credits automatic rollbacks for the big drop (study, self-reported, one company).
- **Deploying often, with automation, did not hurt quality** at Facebook and OANDA (study: ICSE
  2016, FSE 2016). There is **no controlled study** of change fail rate for decoupled against
  coupled deploy; treat this design as well-supported practice, not a measured effect.

## The release rule

| What | Rule |
|---|---|
| A service | Versioned by commit SHA, not SemVer. "Release" means "deploy a watermarked SHA". |
| A published crate | SemVer through a release PR: `release-plz` (`release-plz.toml`, a `release.yml` workflow on push to `main`) opens the PR from Conventional Commit titles, writes the changelog with git-cliff and checks for breaking API changes with cargo-semver-checks (official). |
| A distributed binary | Add `dist` (cargo-dist) only if the CLI ships as a binary; it generates its own release workflow (official, read once). |
| Release PR cadence | Let it accumulate and merge it daily or on demand, never per merged PR (opinion). |

The workspace keeps `version = "0.1.0"` and `publish = false` until a crate is published.

## Packaging, provenance and SBOM

**In the template:** the `evidence-bundle` job writes a CycloneDX 1.5 SBOM of the `cli` binary
(cargo-cyclonedx 0.5.10, which defaults to spec 1.3, so the version is passed) and attests it
against the evidence bundle with `actions/attest`. Verify with
`gh attestation verify <file> --repo OWNER/REPO --predicate-type https://cyclonedx.org/bom`. GitHub
attestations alone give **SLSA Build L2**; L3 needs the build in a reusable workflow (official;
cite SLSA v1.2, the current version). Attestations work on public repositories; private ones
depend on the GitHub plan.

**The image:** a multi-stage `Dockerfile`: the build stage is the pinned Rust toolchain image and
builds `ledger-http` with `SQLX_OFFLINE=true` (the committed `.sqlx/` cache, so no database), and
the runtime stage is distroless `cc-debian12:nonroot`, running as the non-root user. Both base
images are pinned by digest. The `package` job builds it on every CI run with
`docker/build-push-action`, `provenance: mode=max`, `sbom: true` and `SOURCE_DATE_EPOCH` set to the
commit time, writes it as an OCI archive (uploaded as the `image` artifact, pushed nowhere) and
attests the archive where the evidence bundle is attested. To build it locally,
`docker build -t ledger-http .` needs a running Docker daemon (`docker version` must show a
`Server` section; Docker Desktop installed but not started has none); without one, the `package`
job's `image` artifact is the build to inspect (`docker load` or any OCI tool reads it). Nothing secret goes in a build
argument, because public provenance records build-argument values (official: Docker). Verify the
attestation before anything deploys:
`gh attestation verify image.oci.tar --repo OWNER/REPO`. `package` is not a required check
yet; its result is in the evidence bundle.

## The watermark: "last fully verified"

- **Built:** `.github/workflows/verify-main.yml` runs on every push to `main`. It calls the whole
  `ci.yml` workflow (gate, `kani`, `lean` with the formal model, `fuzz`, `store-integration`,
  `package` and the signed evidence bundle), with the proofs and the Lean spec mutation a pull
  request leaves out, and runs `mutants` over the whole workspace.
- When every `ci.yml` job passes, its last job fast-forwards `refs/heads/verified` to that SHA through the
  API with `force=false`, so the branch can only move forward to a commit that contains the
  previous verified one. On failure it doesn't move, descendants can't deploy, and the
  revert-first rule applies ([delivery-metrics.md](delivery-metrics.md#roll-back-or-fix-forward)).
  Runs for successive merges are never cancelled; when they finish out of order, a run whose
  commit `verified` already contains leaves it where it is.
- **A deploy takes `verified`, never `main`.** Protect the `verified` branch so only the workflow's
  token can push it (a repository setting, [repository-setup.md](repository-setup.md)). On a
  private repository on a free plan that protection is refused, so `verified` is an ordinary branch
  anyone with write access can push; `verify-main` still only moves it forward to green commits.
- **`verified` trails `main`** by about the length of the `ci` run (a few minutes,
  [ci-budget.md](ci-budget.md#job-timeouts)). `mutants` runs beside it and holds nothing: what it
  finds turns the run red and is fixed forward ([landing.md](landing.md#the-slow-lane)). Merges that
  land inside that window are verified by their own runs, in order.
- **A red `verify-main` leaves `verified` behind, and nothing else says so:** the merge already
  passed its PR checks, and no PR shows the failure. After a merge, look at the `verify-main` run
  for its commit (`gh run list --workflow verify-main`), or compare `git rev-parse origin/verified`
  with `origin/main` once the run has had time to finish. A job cut off at its time limit shows
  `The operation was canceled.`, its dependants (`evidence-bundle`, `mark-verified`) are failed or
  skipped, and `verified` stays at the last green commit; for `kani`, narrow the slow harness
  ([ci-budget.md](ci-budget.md#kani)).
- **When a newer merge changed a workflow,** GitHub refuses the workflow token a `verified` ref to
  the older commit, because its `.github/workflows/` differ from `main`'s (the token can't hold the
  `workflows` permission). `mark-verified` then passes with a warning, `verified` stays where it is,
  and the newer merge's run moves it. A new project meets this on its first push when the rename
  PR (which changes the image tag in `ci.yml`) merges before that push's half-hour run ends.

### A new project's first merges

`verified` doesn't exist until the first green `verify-main` run creates it. In a project made
with Copier the expected path is:

1. The first push of the generated project: `verify-main` runs the template's code, which passes,
   and creates `verified` at that commit (or, if the rename PR merged first, leaves that to the
   rename's run, as above).
2. The rename PR (`cargo xtask rename <name>`): the same code under new names; it passes as the
   template did, so `verified` moves.
3. The spec PR, with the spec at `**Status:** draft`: its missing evidence is pending, not failing,
   and replay-check skips its scenarios, so `verified` moves.
4. The implementation PR: the spec turns `approved` with all its evidence, so `verified` moves.

If a merge in that sequence fails `verify-main`, `verified` stays at the last green commit, as for
any merge: fix forward with the next PR or revert. Never move `verified` by hand.
- **Not built:** `deploy.yml` runs on `workflow_run` of `verify-main` with `conclusion == success`, checks out the
  `verified` SHA, verifies the attestation, and deploys through a GitHub environment `production`
  restricted to `verified`, with prevent-self-review on (official: GitHub environments).

## Feature flags

**Default: no flags.** Agents add one only when the owner explicitly asks
([AGENTS.md](../AGENTS.md#write-code-like-this)); a small change that can be reverted comes
first. When the owner asks for one, these rules apply from the first flag.

Knight Capital reused an old flag name, deployed to 7 of 8 servers, and lost more than $460 million
in about 45 minutes (official: SEC order). Uber built a tool to delete about 2,000 stale flags
(study, self-reported). So flags get rules from the first one:

- **Typed input to the core:** the shell evaluates flags once per command through OpenFeature
  (the `open-feature` crate; flagd with a JSON file, or the in-memory provider in tests) and passes
  an immutable `FlagSnapshot` into `decide`. The core never calls a flag SDK. Record the snapshot
  (or its hash) in event metadata so replay stays deterministic. Evaluation never throws and
  returns the default on error (official: OpenFeature spec), so the default is part of the spec.
- **Registry and check:** a `flags/flags.json` file lists each flag's `owner`, `type` (`release`,
  `ops`, `experiment`, `permission`), `default`, `created` and `expires`; a `cargo xtask flags`
  gate fails a release flag older than 14 days (Hodgson: "a week or two"; guideline), keeps removed
  names in a `retired` list that can never be reused, and caps active release flags at 20 (opinion).
- **Tests:** property tests run the decider with each flag on and off.
- **Lanes:** new behavior behind a default-off release flag may go through lane C. Turning a flag
  on in production is a release step gated by the canary, not a merge. Removing a fully-on flag is
  an equivalence change, shown by "core with the flag on ≡ core without the flag" over the
  property tests.

## Canary and rollback

- Reference: Argo Rollouts with an `AnalysisTemplate` on HTTP success rate; a failed background
  analysis aborts and sets the canary weight to zero (official). Steps 2% → 10 → 25 → 50 → 100.
- Compare the canary against a control, use at most about a dozen metrics starting from the SLIs,
  run one canary at a time (guideline: SRE Workbook).
- A failed canary rolls back automatically; agents never fix forward a failing canary.
- The cheap deploy target for a Rust service is open: Argo Rollouts needs Kubernetes, and percent
  rollout on cheaper hosts was not verified.

## Deploy events

`deploy.yml` writes one JSON record per deploy: `deploy_id`, `service`, `env`, `sha`,
`started_at`, `finished_at`, `kind` (`planned` or `unplanned`), `rollback_of`, `flag_changes`, as a
GitHub deployment plus an uploaded artifact. This is the deployment stream
[delivery-metrics.md](delivery-metrics.md#how-to-collect-them) needs for change fail rate and rework.

## Previews

Per-PR previews only for lanes C and D, not every PR: one shared preview cluster with a database
per PR, seeded from migrations and fixtures, torn down when the PR closes, agents on a read-only
token (vendor ⚠, Fly.io; opinion on the scope).
