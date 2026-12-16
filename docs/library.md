# Libraries: when the project is a published crate

This page is for a project whose product is a crate other code depends on (crates.io, or a git
dependency of other repositories), not a service or a binary. Everything else in this manual still
applies: the pure core, human-owned specs and contracts, evidence on every change. What changes is
**who the contract is for**. In a service the contract is the HTTP API and the event corpus; in a
library it is the **public Rust API**, and every caller compiles against it.

Every rule below says whether it is **in the template today** (every project) or **library mode**
(a library's rules; [ADR 0003](adr/0003-library-kind.md)). Part of library mode is built: a project
made with `kind: library` gets it ([below](#what-kind-library-gives-a-project)); the rest is the next
step of the ADR. The sources are at the end of the page and in
[sources.md](sources.md#rust-libraries-see-librarymd).

## The idea in one paragraph

A library's public API is a contract that a machine can read. Commit it as a text snapshot, owned
like `contracts/`; then an agent's change that keeps the snapshot and passes
cargo-semver-checks is a patch that can merge on evidence, and any change to the snapshot is a
contract change that a person approves, exactly as a change to `contracts/api/ledger.openapi.json`
is today. Semver is the relation table with version numbers attached.

## What `kind: library` gives a project

Answer `kind: library` when making a project with Copier
([template-sync.md](template-sync.md#creating-a-project)) and the project gets:

- **No service shell:** no `crates/store-pg`, `crates/http-api`, migrations, `.sqlx/`, OpenAPI
  contract, Dockerfile, `store-integration` or `package` job, and no Postgres in the mutants jobs.
  It keeps the pure core (`crates/domain`, the ledger example until you replace it), the in-memory
  store (`crates/app`), the store laws (`crates/store-laws`) for anyone writing a store, and the CLI
  that replays the event corpus, so specs, contracts, Kani, fuzzing and mutants work as in a service.
- **Caret ranges:** `[workspace.dependencies]` has no `=` pins.
- **No `Cargo.lock` at first:** the template's lockfile pins the service crates, so the first step
  is `cargo generate-lockfile`, then commit it (the README says so).
- **An MSRV of stable minus two:** `rust-version = "1.98"` while the pinned toolchain stays 1.100.1,
  and an `msrv` CI job that builds every crate and test with that toolchain.
- **`MIT OR Apache-2.0`** with both licence files.
- **Library lints:** `unnameable_types`, `unused_qualifications` and the rustdoc lints
  `broken_intra_doc_links`, `missing_crate_level_docs` and `unescaped_backticks`.
- **Two `AGENTS.md` rows** in place of the store and HTTP rows: a `pub` change is an API change
  with a semver level, and raising `rust-version` is the owner's call. `AGENTS.md` is at its
  200-line cap, so the longer library rules stay on this page.

Not built yet (the ADR's next step): the public API snapshot and `cargo xtask api`, cargo-semver-checks
(it needs a first release as its baseline), release-plz with trusted publishing, docs.rs metadata,
a facade crate, and the features, no-std, docs-rs, minimal-versions and latest-deps jobs.

## Relation, semver and who approves

| Relation (AGENTS.md) | Public API snapshot | cargo-semver-checks | Version bump | Who approves |
|---|---|---|---|---|
| equivalence | unchanged | clean | patch | machine evidence |
| same contract | unchanged | clean | patch | machine evidence |
| bug fix | unchanged | clean | patch | machine evidence |
| new behavior, additive (new item, new variant on a `#[non_exhaustive]` enum, new feature) | lines added | clean | minor (or the `0.y` minor) | owner: the spec PR and the snapshot diff |
| breaking (anything removed, renamed or tightened) | lines changed or removed | fails | major (`0.y` → `0.(y+1)`) | owner, plus an ADR (an "interface" change in AGENTS.md's ADR triggers) |

Raising `rust-version` and adding a Cargo feature are minor; removing a feature is major (Cargo's
SemVer reference). The release tool reads the bump from this table, never from the agent's opinion.

## Public API rules

Library mode. These are the API Guidelines items that matter most, plus what agents get wrong.

- **Narrow visibility by default.** Write `pub(crate)` unless the item is part of the contract.
  `unreachable_pub` (in the template today) and `unnameable_types` (library mode) flag `pub` items
  callers can't reach or name.
- **One path per public item** (Microsoft M-SINGLE-ITEM-PATH). Agents re-export the same type
  from several modules; each extra path is API you must keep forever.
- **Future-proof at creation.** Private fields with constructors and getters; `#[non_exhaustive]`
  on every public enum and every struct with public fields, decided when the type is born (adding
  it later is a major change). `clippy::exhaustive_enums` and `exhaustive_structs` force the
  decision.
- **Seal traits callers use but must not implement** (a private supertrait), so methods can be
  added later. Adding a method without a default to an unsealed public trait is major.
- **Don't leak dependency types.** A dependency's type in a public signature makes its major
  bumps yours. Wrap it, or re-export the crate on purpose and say so in an ADR. Cargo's public and
  private dependencies (RFC 3516) are still nightly-only, so nothing checks this for you.
- **Common traits eagerly:** `Debug` on every public type (`missing_debug_implementations`, in the
  template today), then `Clone`, `PartialEq`, `Eq`, `Hash`, `Default` where they mean something.
  Assert `Send + Sync` for the key types in a test: one new `Rc` field silently drops them.
- **No `bool` or bare `Option` parameters** (in the template today: `max-fn-params-bools = 0`).
- **Concrete types first.** No new public generic parameter, trait or `impl Trait` return without
  the owner's yes; agent-written APIs drift toward trait soup. In edition 2024 a return-position
  `impl Trait` captures every lifetime in scope; state the capture with `use<..>`, and treat a
  change to it as an API change.
- **`#[doc(hidden)]` is still public.** Callers use it and semver-checks mostly ignores it. Only
  macro support items, in a `#[doc(hidden)] pub mod __private`.

## Errors

In the template today: typed errors with stable codes, no `anyhow` in a library
([code-quality.md](code-quality.md#errors)). Library mode adds:

- `#[non_exhaustive]` on the error enum and on any `ErrorKind`, so a new failure is minor.
- The error type is `Send + Sync + 'static` (asserted in a test), implements
  `core::error::Error` with `source()` chains, and wraps rather than exposes a dependency's error.
- Display messages are lowercase, without trailing punctuation, and don't repeat the source's text.
- thiserror 2 is fine (it works without std and doesn't appear in the API); `anyhow` stays a
  dev-dependency for tests and examples.

## MSRV and the toolchain

Today the template pins the toolchain (`rust-toolchain.toml`, 1.100.1) and sets `rust-version` to
the same release. That is right for a service, wrong for a library: it forces every caller onto
your newest compiler. Library mode separates them:

- **The pinned toolchain stays** for development, lints and CI determinism, bumped on purpose as
  [upgrade-cadence.md](upgrade-cadence.md) says.
- **`rust-version` follows a written policy**, lower than the pin: N-2 of current stable (stable is
  1.100 in December 2026, so 1.98), never below 1.85 (edition 2024). Raising it is a minor release,
  never a patch.
- **CI proves it**: the `msrv` job installs the toolchain `rust-version` names and runs
  `cargo +<msrv> check --workspace --all-targets --locked` (built). Once crates carry features,
  `cargo hack check --rust-version --workspace --all-targets --ignore-private` does the same per
  crate.
  Edition 2024 already gives the MSRV-aware resolver (resolver 3, Rust 1.84), and Clippy reads
  `rust-version` so `incompatible_msrv` flags std APIs newer than the policy.

## Dependencies

Today every external version is an exact `=` pin in `[workspace.dependencies]`. For a service
that is a good lock; for a published library it is a defect, because Cargo can't unify an exact
pin with any other crate in the caller's tree. Library mode:

- **Caret ranges** (`thiserror = "2.0.12"`) for every dependency of a published crate, with the
  lowest version you actually tested. Exact pins only between crates released in lockstep (a
  facade and its macros crate).
- **`Cargo.lock` stays committed**, so CI and agents build the same tree (Cargo's guidance since
  2023).
- **Both ends tested:** `cargo minimal-versions check --direct --workspace --ignore-private`
  proves the lower bounds (nightly resolver), and a scheduled job runs `cargo update` and the tests
  to catch the upper end.
- Every rule in the template today still holds: a new dependency is the owner's decision (the
  agent proposes the crate, its docs.rs link and why std doesn't do), `cargo deny` checks licences,
  advisories and sources, `cargo shear` finds unused ones. Models invent crate names at steady
  rates, so the docs.rs link is the check, not a formality.

## Cargo features

AGENTS.md says "no feature flags or toggles for new behavior". That rule is about runtime toggles
and stays. **Cargo features are different**: they are part of the public API (adding one is minor,
removing one is major), and a library needs a few. Library mode adds these rules:

- Features are **additive only**: enabling one never removes API or changes behavior, because
  Cargo unifies features across the whole graph. Never a `no_std` feature; a `std` feature.
- `default` stays minimal (usually `std`). Optional dependencies use `dep:` syntax, so no implicit
  feature named after the crate becomes API.
- Each feature is documented (a "Feature flags" section in the crate docs) and approved like any
  other API item.
- CI checks each one: `cargo hack check --each-feature --no-dev-deps` on every change, the
  `--feature-powerset --depth 2` sweep on a schedule.
- Name unstable features `unstable-*`, so cargo-semver-checks leaves them out of the contract.

## no_std

In the template today the core crate is `no_std` with `alloc`, and its purity is enforced by the
compiler, `cargo xtask layers` and tidy. That carries over unchanged: a library's core is the most
reusable piece. Library mode adds the published shape and a real check, because the compiler does
not warn when a dependency quietly pulls std back in:

- The facade crate uses `#![cfg_attr(not(feature = "std"), no_std)]`, `std = ["alloc"]`, and
  imports from `core::` and `alloc::` everywhere (`clippy::std_instead_of_core`,
  `alloc_instead_of_core`).
- CI builds the core for a target with no std: `cargo check --no-default-features --target
  thumbv7em-none-eabihf`, and again with `--features alloc`.
- Skip all of this for a crate that is I/O by nature (audio devices, sockets): keep that in a shell
  crate and let only the core be `no_std`.

## Docs are the user interface

In the template today: `missing_docs`, `cargo doc` with `-D warnings`, doctests in the gate, `///`
docs that say what the signature can't (`# Errors`, `# Panics`). Library mode adds:

- `#![doc = include_str!("../README.md")]` on the facade, so the README is the crate docs and its
  examples are doctests.
- Rustdoc lints in the `[lints]` table: `broken_intra_doc_links` deny,
  `private_intra_doc_links`, `missing_crate_level_docs`, `unescaped_backticks`.
- An examples folder with one runnable example per main use case, built by `--all-targets`.
- `[package.metadata.docs.rs]` with `all-features = true` and `rustdoc-args = ["--cfg", "docsrs"]`,
  and `#![cfg_attr(docsrs, feature(doc_cfg))]` (`doc_auto_cfg` was folded into `doc_cfg` in late
  2025). Since May 2026 docs.rs builds one target unless you list `targets`.
- A nightly job that reproduces docs.rs: `RUSTDOCFLAGS="--cfg docsrs -D warnings" cargo +nightly
  doc --no-deps --all-features`.
- Doc examples are the executable spec agents read first (Microsoft M-DESIGN-FOR-AI): write them
  with `?`, never `unwrap()`.

## Tests

In the template today, and already the state of the art for agent-written code: property tests,
mutation testing on the diff (`cargo mutants --in-diff`, the best single check that an agent's
tests constrain its code), Kani where arithmetic matters, fuzzing for parsers, no coverage target.
Library mode adds:

- **The public API snapshot test.** The `public-api` crate (rustdoc JSON, pinned nightly) writes
  the snapshot; the test fails when the API differs. Proposed home:
  `contracts/api/` (a `public-api.txt` file next to the OpenAPI file), so CODEOWNERS and the "a
  failing contract means fix the code" rule already cover it.
- **Round-trip properties** for every codec and parser (`decode(encode(x)) == x`): cheap for agents
  to write and hard to game.
- **Compile-time API assertions**: `Send`, `Sync` and `Unpin` for key types, object safety for traits
  meant for `dyn`.
- **Snapshot discipline.** If a library uses insta: CI sets `CI=true` so snapshots never write
  themselves, agents never run `cargo insta accept` (a permissions deny rule and the PreToolUse
  hook), and a changed snapshot is reviewed like a contract. Ruff, rust-analyzer and rust-lang all
  ask for this in their agent files.
- **Miri** on every change that touches `unsafe` (the template forbids `unsafe`; a library that
  needs it gets Miri with the exception), and **loom** for any hand-written synchronisation.

## Benchmarks

Not built today (lifecycle row 12b). A library whose selling point is speed or latency needs them:

- **gungraun** (formerly iai-callgrind) for the CI regression gate: it counts instructions under
  Valgrind, so results are deterministic on shared runners. A change that slows a benchmark past
  the threshold (5% proposed) fails.
- criterion (0.8, maintained again) or divan for local wall-clock exploration.
- Agent rules: no "faster" claim without a benchmark diff from the same machine and mode; never
  change benchmarks and code in the same commit; no `target-cpu=native`.

## Lints

The template's workspace lints are already Microsoft's recommended set plus agent guardrails.
Library mode adds only what a published API needs:

```toml
[workspace.lints.rust]
unnameable_types = "warn"
unused_qualifications = "warn"
rust_2018_idioms = { level = "warn", priority = -1 }
unexpected_cfgs = { level = "warn", check-cfg = ["cfg(kani)", "cfg(kani_slow)", "cfg(docsrs)"] }

[workspace.lints.rustdoc]
broken_intra_doc_links = "deny"
private_intra_doc_links = "warn"
missing_crate_level_docs = "warn"
unescaped_backticks = "warn"

[workspace.lints.clippy]
exhaustive_enums = "warn"       # decide #[non_exhaustive] when the type is born
exhaustive_structs = "warn"
print_stderr = "warn"           # a library never prints
let_underscore_must_use = "warn"
std_instead_of_core = "warn"    # the no_std crates; expect() it in a std-only shell crate
alloc_instead_of_core = "warn"
```

Warnings stay `warn` in `Cargo.toml` and become errors in the gate, as today. Cargo's own
`[lints.cargo]` table is still nightly-only, so it stays out.

## Agent rules for a library

The template's agent setup already matches what the 2026 evidence supports: one `AGENTS.md` under
200 lines, `CLAUDE.md` importing it, rules backed by hooks, permissions and CODEOWNERS rather than
prose. Hand-written files help a little and generated ones hurt, so library mode adds only these
lines to `AGENTS.md`'s rules, each backed by a gate:

```markdown
## Library rules

- The public API is a contract: `contracts/api/public-api.txt`. A change that alters it is new
  behavior (additive) or breaking (needs an ADR); both need the owner. Equivalence, same-contract and
  bug-fix changes leave it and `cargo semver-checks` untouched.
- Default to `pub(crate)`. Every public item has exactly one path; never re-export it elsewhere.
- New public enums and structs with public fields are `#[non_exhaustive]`; the error type too.
- No new public generic parameter, trait or `impl Trait` return without the owner's yes.
- Cargo features are API: additive only, `dep:` for optional deps, approved like any public item.
  Runtime toggles stay banned.
- Before using a dependency's API, open its docs.rs page at the locked version; never guess.
- Never raise `rust-version` in a patch; never use a std API newer than it (Clippy warns).
- After a change to a public item: `cargo xtask api` (snapshot) and `cargo semver-checks`.
```

## CI for a library

Library mode drops the service jobs (`store-integration`, the container `package` job) and adds
these. Tier 1 runs on every change and stays inside [ci-budget.md](ci-budget.md)'s budget; tier 2
runs on a schedule.

| Job | Tier | Command |
|---|---|---|
| semver | 1, after the first release | `cargo semver-checks --baseline-rev origin/main` (and against crates.io at release) |
| public-api | 1 | the snapshot test on the pinned nightly |
| features | 1 | `cargo hack check --each-feature --no-dev-deps --workspace` |
| msrv | 1 | `cargo hack check --rust-version --workspace --all-targets --ignore-private` |
| no-std | 1 | `cargo check -p <core> --no-default-features --target thumbv7em-none-eabihf` |
| docs-rs | 1 | nightly `cargo doc` with `--cfg docsrs -D warnings` |
| package | 1 | `cargo package --list` and `cargo publish --dry-run` |
| minimal-versions | 2 | `cargo minimal-versions check --direct --workspace --ignore-private` |
| latest-deps | 2 | `cargo update`, then the tests (fails open: opens an issue) |
| powerset | 2 | `cargo hack check --feature-powerset --depth 2 --no-dev-deps` |
| bench | 1 when present | gungraun, fails on a regression past the threshold |

The existing gate, mutants, Kani and fuzz jobs stay as they are.

**With `delivery` prototype** there is no external CI, and `cargo xtask ci` must stay fast. A
prototype library is not published yet, so its gate adds only the cheap checks (features, the API
snapshot when the nightly is installed, docs). Publishing the first version means other code now
depends on you, which is a reason to leave the prototype flow (add it to the list in
`docs/prototype-flow.md`): the semver, MSRV, minimal-versions and package jobs come with the gated
flow.

## Releasing

Replaces the container image and deploy steps of [release.md](release.md) for a library:

- **The `just` commands** ([dev-flow.md](dev-flow.md)): a library has no roles, so
  `just host init` writes a fleet with no host and `just release` runs the gate checks, tags and
  pushes, and deploys nothing. `just deploy`, `just status` and `just rollback` have nothing to act on.

- **release-plz** opens a release PR with the version bump (it runs cargo-semver-checks to choose
  major or minor) and a changelog in Keep a Changelog format from the Conventional Commits the gate
  already requires, then publishes when the PR merges.
- **crates.io trusted publishing** (GitHub Actions OIDC, since July 2025): no long-lived token in
  the repository. Publish the first version by hand, register the workflow in the crate's settings,
  then switch the crate to "trusted publishing only" (early 2026). The publish job runs in a
  protected `release` environment with `id-token: write`; agents keep `cargo publish` denied.
- Package metadata a published crate needs: `description`, `repository`, `readme`, up to five
  `keywords`, `categories`, an `include` allow-list (check with `cargo package --list`), and
  `publish` set to true only on the crates meant for crates.io.
- Licence: `MIT OR Apache-2.0` with both licence files, the ecosystem default (built: a library
  project gets `LICENSE` and `LICENSE-APACHE`; a service keeps MIT).

## Layout

The template's workspace stays: crates flat in `crates/`, `xtask/` unpublished, layers checked.
For a library:

| Crate | Layer | Published | Job |
|---|---:|---|---|
| core (the template's `domain`, renamed) | 1 | yes | The pure, `no_std` core: types, the decider or the pure functions, errors |
| shell crates (optional, one per adapter) | 2 | yes, behind a feature of the facade | I/O adapters: audio devices, files, network; ports are traits in the core |
| facade (the crate users name) | 3 | yes | Re-exports the core and the enabled shells, one path per item; README as crate docs |
| `-macros` (only if needed) | 1 | yes, lockstep `=` version with the facade | Proc macros, which must be a separate crate |
| `xtask`, test-support and benchmark crates | none | no (`publish = false`) | Tooling stays out of what ships |

Start with core plus facade; split a shell crate out when an adapter needs a dependency the core
must not have. Event sourcing stays required for a domain with history; a library that is a codec,
a parser or a signal-processing pipeline is pure functions with round-trip and law-style
properties instead, and the decider shape fits a stateful engine such as a turn-taking state
machine.

## Sources

- Rust API Guidelines checklist: https://rust-lang.github.io/api-guidelines/checklist.html
- Cargo SemVer reference: https://doc.rust-lang.org/cargo/reference/semver.html
- cargo-semver-checks (about 245 lints, not yet in `cargo publish`):
  https://github.com/obi1kenobi/cargo-semver-checks and the 2026 project goal
  https://goals.rust-lang.org/2026/cargo-semver-checks.html
- public-api snapshot crate: https://docs.rs/crate/public-api/latest
- Public and private dependencies, still nightly: https://goals.rust-lang.org/2026/pub-priv.html
- Rust version and MSRV policy: https://doc.rust-lang.org/cargo/reference/rust-version.html ;
  the resolver: https://doc.rust-lang.org/edition-guide/rust-2024/cargo-resolver.html
- Cargo CI guide (MSRV and latest-deps jobs):
  https://doc.rust-lang.org/cargo/guide/continuous-integration.html
- cargo-hack: https://docs.rs/crate/cargo-hack/latest ; cargo-minimal-versions:
  https://docs.rs/cargo-minimal-versions/
- Committing lockfiles: https://blog.rust-lang.org/2023/08/29/committing-lockfiles.html
- Features: https://doc.rust-lang.org/cargo/reference/features.html
- no_std in practice: https://lurklurk.org/effective-rust/no-std.html
- `doc_auto_cfg` folded into `doc_cfg`:
  https://users.rust-lang.org/t/doc-auto-cfg-is-gone-what-am-i-supposed-to-do/135070 ; docs.rs
  default targets: https://blog.rust-lang.org/2026/04/04/docsrs-only-default-targets ; docs.rs
  metadata: https://docs.rs/about/metadata
- Rustdoc lints: https://doc.rust-lang.org/rustdoc/lints.html
- Error design: https://nrc.github.io/error-docs/error-design/error-type-design.html
- Microsoft Pragmatic Rust Guidelines, AI chapter (M-DESIGN-FOR-AI, M-SINGLE-ITEM-PATH,
  M-TAUTOLOGICAL-TESTS): https://microsoft.github.io/rust-guidelines/guidelines/ai/index.html
- Agent files in Rust projects: ruff
  https://fuchsia.googlesource.com/third_party/github.com/astral-sh/ruff/+/35ee0888f4ed173ed35d2fcd31d261a085a89c21/AGENTS.md ,
  rust-analyzer https://rust.googlesource.com/rust/+/refs/heads/main/src/tools/rust-analyzer/CLAUDE.md ,
  rust-lang/rust https://rust.googlesource.com/rust/+/refs/heads/main/AGENTS.md
- Do agent files help (hand-written help a little, generated hurt): https://arxiv.org/abs/2601.20404 ;
  https://addyosmani.com/blog/agents-md/
- Rust-SWE-bench (ICSE 2026; best agent 21.2%, most compile errors are paths and traits):
  https://arxiv.org/html/2602.22764v1 ; invented crate names: https://www.alphaxiv.org/abs/2606.08444
- insta in CI: https://insta.rs/docs/quickstart/
- gungraun: https://gungraun.github.io/gungraun/latest/html/comparison/iai.html ; criterion:
  https://docs.rs/crate/criterion/
- release-plz: https://release-plz.pages.dev/docs/why ; crates.io trusted publishing:
  https://blog.rust-lang.org/2025/07/11/crates-io-development-update-2025-07 and
  https://blog.rust-lang.org/2026/01/21/crates-io-development-update ; setup:
  https://forge.rust-lang.org/infra/docs/trusted-publishing.html
