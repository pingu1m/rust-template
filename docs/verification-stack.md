# The verification stack

Every guardrail in this template, strongest first. The rule behind it: when an agent repeats a
mistake, turn it into a check lower in this list rather than another sentence in `AGENTS.md`.

```
              ▲  weakest: the agent can ignore it
   7  Guidance          AGENTS.md · docs/ · decider-core skill · ADRs · example code
   6  Human ownership   specs/ + contracts/ (owner approves) · CODEOWNERS · PR relation declaration
   5  Agent harness     permissions (deny / ask) · hooks after every edit and before stopping
   4  Behavior evidence unit tests · properties · contracts · simulation · fuzzing · mutation · spec-evidence · Lean differential*
   3  Proofs            Kani laws, contracts, spec equivalence · Lean model theorems* · Aeneas (experimental)*
   2  Lints + structure clippy -D warnings · xtask layers · xtask tidy · cargo-deny · machete · shear · typos
   1  Types + compiler  no_std core · enums · newtypes · exhaustive match · Result
              ▼  strongest: impossible to get past
```

\* The formal model: in this repository, and in a project only when Copier's `formal_model` is
true (default false; [deeper-verification.md](deeper-verification.md#the-formal-model-is-opt-in)).
Every other layer is in every project.

## What each layer stops

| Layer | Stops | Can it be bypassed? |
|---|---|---|
| 1. Types and compiler | I/O, clocks, env or threads in the core (`no_std`); impossible states (state enums); mixed-up ids and money (newtypes); ignored errors (`Result`) | No: the code doesn't compile |
| 2. Lints and structure | `unwrap`/`expect`/`panic`; `_` catch-all matches; raw `+ - *` and `v[i]` in the core; functions over 70 lines; lint exceptions without a reason; core dependencies on runtime, clock, random, network or storage crates; files over 800 lines; deep nesting; `bool` parameters and flag structs; `#[allow]` instead of `#[expect]`; to-dos without an issue; undocumented constants; change-history comments; commented-out code; the core's `no_std`/`deny` lines being removed; disallowed licences, advisories or registries; unused deps; typos | Only by editing the gate config, which is owner-reviewed |
| 3. Proofs | A law being false for **any** input: Kani on the Rust rules (laws, contracts, equivalence to the spec table); Lean theorems on the reference model and, experimentally, on the Aeneas translation of the shipped rules | Only by weakening the harness, which review and mutation catch |
| 4. Behavior evidence | Broken rules (unit tests); broken laws (properties); changed behavior or error codes (contracts); tests too weak to notice a mutated line (mutation testing); spec invariants nothing checks, or a missing replay invariant (spec-evidence) | Only by weakening tests or specs |
| 5. Agent harness | Destructive git, `cargo publish`, reading `.env`, merging PRs, changing repo settings; asks before deps, specs, contracts, gates or agent config change; type-check after every edit; clippy + tests before "done" | Only inside Claude Code; other agents rely on CI |
| 6. Human ownership | Behavior changes without the owner: specs and contracts need the owner's approval in the session and CODEOWNERS review on the PR | **Yes, until branch protection is on** (see [repository-setup.md](repository-setup.md)) |
| 7. Guidance | Steers agents to the right shape first | Yes: advisory |

## When each check runs

| Moment | What runs | Typical time |
|---|---|---|
| Every edit (Claude Code hook) | `cargo fmt`, `cargo check` | under a second |
| Agent tries to stop (hook) | clippy `-D warnings`, all tests | seconds |
| End of a feature (developer or agent) | `cargo xtask ci`: all gates | seconds for small crates |
| Push or PR (CI) | `gate` (all gates + evidence file + simulation), `kani` (harnesses compile), `fuzz` (60 s), `mutants` (lists them); with the formal model also `lean` (model, theorems, differential test) and `aeneas` (experimental, when the core changes) | about a minute each |
| After merge (CI) | Kani proofs, mutation testing of the workspace and, with the formal model, the spec mutants ([landing.md](landing.md#the-slow-lane)) | tens of minutes, holds no merge |
| Merge | CODEOWNERS review on protected paths; required checks; merge queue | human |
| After merge (build it, see [trusted-merge.md](trusted-merge.md)) | random audits, deep verification queue, runtime monitors | async |

## Evidence strengths

Never collapse these into one "verified" badge. The merge policy decides which strength each kind
of change needs.

| Strength | Examples | What it establishes |
|---|---|---|
| Kernel-checked proof | Lean (via Aeneas), Coq | A theorem checked by a small trusted kernel, under stated assumptions and translation |
| Solver-backed proof | Verus, Kani with contracts | Correctness for all inputs within the tool's model; solver and frontend are trusted |
| Bounded proof | Kani harnesses | Correctness for all inputs within stated bounds |
| Executable contract | Contract scenarios, Lean oracle comparison | Agreement on the approved examples or generated inputs |
| Sampled evidence | Property tests, fuzzing, simulation seeds | No counterexample found in the samples tried |
| Test-quality evidence | Mutation score | The tests notice deliberate breakage |
| Advisory | AI review comments | A second opinion; never a certificate |

Report every proof outcome as one of `proved`, `bounded-only`, `counterexample`, `timeout`,
`unsupported` or `skipped`. A timeout is not a proof. Word every proof result as "proved X about
Y, trusting Z": for example, "proved that accepted withdrawals conserve value about the Lean
model, trusting the Lean kernel and that the model matches the spec". What each proof here trusts
and leaves out is in [verification/TRUSTED-BASE.md](../verification/TRUSTED-BASE.md).

## The evidence file

`cargo xtask evidence` writes `target/evidence/evidence.json` (`rust-pr-evidence/v1-lite`): commit,
tree, dirty flag, toolchain versions, `Cargo.lock` id, the git ids of the policy paths (intent:
`contracts/`, `specs/`, `verification/`, the Kani reference `crates/domain/src/proofs.rs`; gates: `xtask/`, `fuzz/`, `clippy.toml`, `_typos.toml`,
`.config/nextest.toml`, `.cargo/`; agent harness: `.claude/`, `AGENTS.md`, `CLAUDE.md`; CI and
ownership: `.github/workflows/`, `.github/CODEOWNERS`; supply chain: `rust-toolchain.toml`,
`deny.toml`, `Cargo.toml`, `renovate.json`), and every gate's result and time.

The `gate` job writes only that file, after scanning the change's commits for secrets (gitleaks)
and auditing the workflows (zizmor). The last CI job, `evidence-bundle`, waits for `gate`, `kani`,
`lean` (formal model only) and `fuzz`, and runs `cargo xtask evidence-bundle` to write
`target/evidence/bundle.json` (`rust-pr-evidence-bundle/v1-lite`): the commit, each required job's
result (a pull request's `kani` job is recorded as `kani-compile`), and the gate evidence embedded
whole. It passes only when every listed job succeeded. The
same job writes a CycloneDX 1.5 SBOM of the shipped `cli` binary (`cargo cyclonedx`) to
`target/evidence/sbom.cdx.json`. CI uploads the files and, on public repositories, signs both
evidence files with a GitHub artifact attestation and attests the SBOM against the bundle (SLSA
Build L2; [release.md](release.md#packaging-provenance-and-sbom)). A
merge controller checks the bundle rather than trusting a green badge; see
[trusted-merge.md](trusted-merge.md) for the full schema it grows into. `evidence-bundle` is not a
required check; the required checks keep their names.

## Known gaps

| Gap | Where it is handled |
|---|---|
| Branch protection is not on by default | [repository-setup.md](repository-setup.md) |
| No merge controller or lanes yet | [trusted-merge.md](trusted-merge.md) |
| Hooks are Claude Code only | CI is the gate for every agent |
| Proofs cover per-command laws only | [deeper-verification.md](deeper-verification.md) |
| Whether types and specs are well designed | Human review of spec changes ([spec-governance.md](spec-governance.md)) |
