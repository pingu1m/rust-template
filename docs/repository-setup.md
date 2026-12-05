# Repository setup

The settings below live in GitHub and in your accounts, not in files, so the template can't apply
them. Do them when you create a project. Until branch protection is on, the human-ownership layer is
advisory.

## Checklist for a new project

1. **Create from the template with Copier**, not GitHub's template button, so the project can
   receive template updates:
   `uvx --from copier==9.19.1 copier copy gh:pingu1m/rust-template my-service`
   ([template-sync.md](template-sync.md)). It asks for `project_name` and `owner` and fills in the
   `CODEOWNERS` and README name lines.
2. **Set ownership:** `repository` in `Cargo.toml`, and the owner in `specs/`.
3. **Branch protection on `main`** (a ruleset):
   - Require a pull request before merging.
   - Require status checks: `gate`, `kani`, `lean`, `fuzz` and `mutants` (`aeneas (experimental)`
     stays advisory; add `store-integration` once its run time is known; `package` and
     `evidence-bundle` stay optional).
   - Require review from code owners.
   - Block force pushes and branch deletion.
   - Enable the **merge queue**; the CI workflow already runs on `merge_group`. Starting values:
     build concurrency 10, group size (maximum PRs per merge) 5, minimum group size 1, status-check
     timeout 35 minutes (a little above `kani`'s 30-minute job limit, the slowest job the queue
     runs). Raise
     concurrency and group size as the queue grows, shrink groups when their failure rate rises
     ([ci-budget.md](ci-budget.md#merge-queue-and-revert-as-volume-grows); the values are opinion).
   - **Plan note:** on a free personal account, rulesets and branch protection only work on
     **public** repositories. A private repository needs GitHub Pro, Team or an organization plan.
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
    never `main` ([release.md](release.md#the-watermark-last-fully-verified)).

## Starting a new project

Everything below encodes the example ledger. Replace or delete each item when your domain replaces
it; `cargo xtask ci` tells you what you missed (spec evidence names functions that no longer exist,
tidy names missing paths and required lines).

**The domain and its intent** (owner-approved):

- `specs/ledger.md` → `specs/<domain>.md`. Keep an invariant with the id `replay-matches`:
  `cargo xtask spec-evidence` requires that id in every spec, because every domain is
  event-sourced. You don't replace the requirement; point the row at your domain's own replay
  property.
- `contracts/ledger/basic.scenario` → `contracts/<domain>/`, with a runner like
  `crates/domain/tests/it/contracts.rs`.
- The owner in `specs/<domain>.md` (Copier filled in `.github/CODEOWNERS`); `repository` in
  `Cargo.toml`; the copyright line in `LICENSE`.
- The store schema, corpus and API contract: `migrations/`, `contracts/events/ledger/` and
  `contracts/api/ledger.openapi.json`. Replace the ledger's migration and corpus with your own in
  the first commit, before anything is on `main` (after that, tidy keeps them append-only);
  regenerate the contract with `cargo run -p http-api -- openapi > contracts/api/ledger.openapi.json`
  and the query cache with `cargo sqlx prepare --workspace`.

**The code and its evidence:**

- `crates/domain/src/` (account, command, event, money, error, upcasting, projection,
  invariants), its properties in `crates/domain/tests/it/properties.rs`, the store laws and
  simulation in `crates/store-laws/`, the Postgres adapter in `crates/store-pg/`, and the HTTP
  shell in `crates/http-api/`.
- `crates/cli/` (the text parser) and its fuzz target `fuzz/fuzz_targets/parse_command.rs`.
- `crates/domain/src/proofs.rs` (Kani harnesses).
- `verification/lean-model/` and `crates/domain/tests/it/lean_oracle.rs` (the Lean model and the
  differential test).
- `verification/aeneas/` (the Aeneas translation and proofs).
- `.claude/skills/decider-core/SKILL.md` and its eval cases in
  `.claude/skills/decider-core/eval/cases.md`: the cases name ledger commands, so rewrite them for
  your domain. `cargo xtask skill-eval` grades against this repository's own error codes, so it
  follows your domain without changes.
- If you rename `crates/domain`: `REQUIRED_LINES` in `xtask/src/tidy.rs`, `xtask/layers.toml`,
  the `exclude_globs` in `.cargo/mutants.toml`, the `-p domain` arguments in
  `.github/workflows/ci.yml`, and the codemap in `ARCHITECTURE.md`.

**Dropping a verification layer you don't need.** Fewer layers is a legitimate choice for a domain
where a wrong answer is cheap; it is a gate change, so the owner makes it in its own PR, and every
spec row that names the dropped evidence needs new evidence first.

| Drop | Delete | CI job | Required check |
|---|---|---|---|
| Kani | `crates/domain/src/proofs.rs`, its `mod proofs` in `crates/domain/src/lib.rs`, the `cfg(kani)` line in `Cargo.toml`, the `exclude_globs` entry in `.cargo/mutants.toml` | `kani` in `ci.yml`, and `kani` from `evidence-bundle`'s `needs` and arguments | remove `kani` |
| Lean model | `verification/lean-model/`, `crates/domain/tests/it/lean_oracle.rs` and its `mod` line | `lean` in `ci.yml`, and `lean` from `evidence-bundle` | remove `lean` |
| Aeneas | `verification/aeneas/` | `.github/workflows/aeneas.yml` | none (advisory) |
| Lean and Aeneas both | also `verification/check-axioms.sh` | as above | as above |

Keep `gate`, `fuzz` and `mutants`: they cost minutes and need no proof skills.

## Local tools

```bash
rustup toolchain install                       # the pinned toolchain
cargo install --locked cargo-nextest cargo-deny cargo-machete typos-cli
cargo install --locked cargo-mutants           # optional locally; CI runs it on PRs
cargo install --locked kani-verifier && cargo kani setup   # optional locally; CI runs it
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
