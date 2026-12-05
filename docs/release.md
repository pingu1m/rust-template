# Release and deploy

**Status:** not built, except the signed evidence bundle and SBOM. The template ships no artifact
and deploys nowhere; it is a CLI with an in-memory store. Everything below is the **recommended
next step**, in the order to build it, once the service shell and a real store exist
([persistence.md](persistence.md)). Merge on evidence, release separately: that principle is in
[trusted-merge.md](trusted-merge.md#after-merge).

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

**Next step:** a multi-stage `Dockerfile` (base image pinned by digest) and a `package` job on push
to `main` using `docker/build-push-action` with `provenance: mode=max`, `sbom: true` and
`SOURCE_DATE_EPOCH` set to the commit time; nothing secret as a build argument, because public
provenance records build-argument values (official: Docker). Attest the image with the same
bundle, and verify the attestation before anything deploys.

## The watermark: "last fully verified"

- A `verify-main.yml` workflow on push to `main` runs every deep job (`kani`, `lean`, `fuzz`,
  `mutants` over the whole workspace) and bundles the results with the evidence.
- On success the CI app alone fast-forwards a protected `verified` branch to that SHA. On failure
  it doesn't move, descendants can't deploy, and the revert-first rule applies
  ([delivery-metrics.md](delivery-metrics.md#roll-back-or-fix-forward)).
- `deploy.yml` runs on `workflow_run` of `verify-main` with `conclusion == success`, checks out the
  `verified` SHA, verifies the attestation, and deploys through a GitHub environment `production`
  restricted to `verified`, with prevent-self-review on (official: GitHub environments).

## Feature flags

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
