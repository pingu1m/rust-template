# ADR 0003: A `kind` question makes a library project; the public API becomes a contract

- **Status:** proposed
- **Date:** 2026-12-16
- **Deciders:** <!-- the owner, when accepted -->
- **Enforced by:** (once built) the `kind` question in `copier.yml` and its conditional
  `_exclude` entries; `cargo xtask tidy` (`xtask/src/template_copies.rs`) for the twins and the
  excluded paths; a new `cargo xtask api` gate for the public API snapshot; the library CI jobs
  in [library.md](../library.md#ci-for-a-library); the `generated-project` workflow for every
  answer pair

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

## Open questions for the owner

- **MSRV policy:** N-2 of current stable (1.98 today) or "stable minus six months"?
- **Licence:** keep MIT, or the ecosystem's `MIT OR Apache-2.0`?
- **Example domain:** keep the ledger decider as the library's example core, or ship a smaller
  stateful example (a state machine with round-trip and law properties) closer to the libraries
  you will build?
- **Benchmarks:** gungraun in tier 1 for every library, or only when the crate declares a
  performance budget?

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
