# ADR 0003: A `kind` question makes a library project; the public API becomes a contract

- **Status:** accepted (steps a and b built, with part of d; see "Built so far")
- **Date:** 2026-12-16
- **Deciders:** the owner (pingu1m)
- **Enforced by:** the `kind` question in `copier.yml` and its conditional `_exclude` entries;
  `cargo xtask tidy` (`xtask/src/template_copies.rs`) for the twins, including `Cargo.toml`'s, and
  the excluded paths; the `msrv` CI job of a library; the `generated-project` workflow, which
  renders two library pairs with real Copier and runs their gate. Still to come: a
  `cargo xtask api` gate for the public API snapshot and the other library CI jobs in
  [library.md](../library.md#ci-for-a-library)

## Context

Every project made from this template is a service: an HTTP shell, a PostgreSQL event store, a
container image, an OpenAPI contract. The next projects include reusable crates, the first a
voice-to-action engine other programs embed. Built from today's template, a library would
inherit four things that are wrong for a published crate:

1. Exact `=` pins on every dependency, which Cargo can't unify inside a caller's tree.
2. `rust-version` equal to the pinned toolchain, which forces callers onto the newest compiler.
3. No check on the public Rust API, which is the library's real contract; an agent can add, move
   or break a public item and every gate stays green (cargo-semver-checks is only mentioned in
   [deeper-verification.md](../deeper-verification.md#other-checks-worth-adding-when-they-apply)).
4. The service shell, its jobs and its docs, which a library deletes by hand and then drifts from
   `copier update`.

The research behind the rules is in [library.md](../library.md) with its sources.

## Decision

We will add a third Copier question, built like `formal_model` and `delivery` (ADR 0002):

1. `kind`: `service` (default, today's template) or `library`.
2. With `library`, a project does **not** get `crates/http-api`, `crates/store-pg`,
   `crates/store-laws`, `crates/cli`, `migrations/`, `.sqlx/`, `Dockerfile`, `ops/`,
   `contracts/api/ledger.openapi.json`, `docs/persistence.md`, `docs/slo.md`,
   `docs/operations.md`, or the `store-integration` and `package` jobs. `crates/app` stays only
   if the library has ports and adapters; the plan decides.
3. With `library`, a project **gets**: a facade crate with the README as crate docs and an
   examples folder; a public API snapshot under `contracts/api/` owned by CODEOWNERS; a
   `cargo xtask api` gate (skipped with a notice when the pinned nightly is missing); caret
   ranges instead of `=` pins; `rust-version` from the MSRV policy instead of the pin; the
   library lints; `[package.metadata.docs.rs]`; `CHANGELOG.md`; release-plz with crates.io
   trusted publishing; the tier 1 and tier 2 jobs from library.md; the "Library rules" block in
   `AGENTS.md` (the file stays under 200 lines: the service-only rows go away).
4. The relation table gains the semver column from library.md; a breaking change to the public
   API needs an ADR, as AGENTS.md already says for a published interface.
5. "No feature flags" stays for runtime toggles; Cargo features are allowed in a library, as
   additive, approved API.
6. `delivery` prototype plus `kind` library: the local gate adds only the cheap library checks;
   publishing the first release is added to the reasons to leave the prototype flow.

Built in this order, one PR each: (a) the docs and this ADR; (b) the `kind` question, the
exclusions, `TEMPLATE_ANSWERS` and the twin renders in `xtask/src/template_copies.rs`, with the
`generated-project` matrix extended to `kind`; (c) the facade crate, the API snapshot and
`cargo xtask api`; (d) the library CI jobs and release-plz; (e) a test drive (a "ride") building a
small published crate from it before the voice engine uses it.

## Owner decisions (2026-12-16)

- **MSRV policy:** N-2 of current stable (1.98 today), checked by the `msrv` job.
- **Licence:** `MIT OR Apache-2.0`, the ecosystem default.
- **Example domain:** the owner was fine with either, so the library keeps the ledger decider as
  its example core. A new example would need its own spec, corpus, Kani harnesses, fuzz target
  and Lean model before a library project could pass its gate; the ledger already has all of
  them, and `cargo xtask rename` and replacing the example work the same in both kinds.
- **Benchmarks:** gungraun only when the crate declares a performance budget.
- **General leaning:** when two current options are both sound, prefer the newer one.

## Built so far

Steps (a) and (b), plus the cheap part of (d):

- `kind: service|library` in `copier.yml`. A library leaves out `crates/http-api`,
  `crates/store-pg`, `migrations/`, `.sqlx/`, `contracts/api/`, the Dockerfile and
  `.dockerignore`, and `Cargo.lock`; a service leaves out `LICENSE-APACHE`. Unlike point 2 above,
  a library keeps `crates/app`, `crates/store-laws` and `crates/cli`: the replay-check gate runs
  the CLI, every spec's `replay-matches` row needs it, the fuzz target is the CLI's parser, and
  the store laws are what another crate's store must pass. `ops/` and the dev-flow scripts stay
  too; `just deploy` has nothing to deploy in a library.
- `Cargo.lock` is left out because the template's lockfile pins the service crates and Cargo's
  `--locked` refuses to prune it. A library runs `cargo generate-lockfile` once and commits the
  result; its README and `generated-project` do exactly that.
- A `Cargo.toml` twin: caret ranges, `rust-version = "1.98"`, `MIT OR Apache-2.0`, and the lints
  `unnameable_types`, `unused_qualifications` and three rustdoc lints. The clippy library lints
  (`exhaustive_enums` and the rest) wait for step (c), because they change the shared example.
- `ci.yml` and `verify-main.yml` twins: a library has no `store-integration` or `package` job
  and no Postgres in its mutants jobs, and has an `msrv` job, which the evidence bundle records.
- `AGENTS.md`: two library rows replace the store and HTTP rows; the file is at its 200-line cap,
  so the "Library rules" block stays in [library.md](../library.md#agent-rules-for-a-library).
- `xtask/src/template_copies.rs` renders `kind` tags, lists `LIBRARY_PATHS` and `SERVICE_PATHS`
  (tested against `copier.yml`), and checks the CODEOWNERS twin once per kind.
- `generated-project` adds two library pairs, (false, gated) and (true, prototype), and checks
  what each kind must and must not have.

Still to build: step (c), the rest of (d) (semver-checks after the first release, features,
no-std, docs-rs, minimal-versions, latest-deps, release-plz with trusted publishing) and the
ride (e).

## Alternatives considered

- **A separate `rust-library-template` repository.** Simpler to read, but the guardrails,
  skills, xtask gates and docs would fork and drift; `copier update` couldn't carry fixes across.
- **Library rules as docs only, no Copier answer.** Cheapest, but every library project would
  delete the service shell by hand and fix the pins and MSRV by hand, and nothing would check the
  public API.
- **cargo-semver-checks alone, no API snapshot.** It catches breaking changes it has lints for,
  but not additions, and agents' typical API mistake is adding `pub` items; it also can't
  type-check yet.

## Consequences

- Good: a library starts with its real contract under review, compatible version ranges, an
  honest MSRV and a release path with no long-lived token.
- Good: the agent rules stay the same shape (relation, evidence, owner-approved contract), so
  nothing new to learn.
- Bad: a third Copier answer doubles the `generated-project` matrix; CI time for the template
  itself grows.
- Bad: the API snapshot needs a pinned nightly next to the pinned stable; one more toolchain to
  bump.
