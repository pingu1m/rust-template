# Functional patterns that make agent changes trustworthy

This template uses eight functional programming techniques. Each one turns a kind of agent mistake
into something a machine catches: the compiler, a lint, a property test, a contract scenario or a
proof. Keep them when you replace the example domain with your own. How to model a new domain
in this shape, and where to stop, is in [domain-modeling.md](domain-modeling.md).

## 1. Pure functional core, imperative shell

All business decisions live in [`crates/domain`](../crates/domain) as pure functions:

- `decide(&Account, Command) -> Result<Vec<Event>, DomainError>` decides what should happen.
- `evolve(Account, &Event) -> Result<Account, ReplayError>` applies one event to the state.
- `replay` folds a whole event history into a state.

They do no I/O and read no clock or random numbers, so the same input always gives the same output.
[`crates/app`](../crates/app) handles storage and other side effects. `cargo xtask layers` fails the
build if the core ever depends on async runtimes, clocks, random-number, network or database crates
(see [`xtask/layers.toml`](../xtask/layers.toml)).

**Why it helps:** an agent's change to the core can be checked by calling the function, with no
mocks, timing or network to fake. Mistakes stay local.

## 2. Event sourcing, with state as a fold

The event log is the source of truth, and state is computed by folding events. Replaying the stored
log has to reproduce the live state exactly; the `replaying_the_log_reproduces_the_state` property
checks that on generated histories.

**Why it helps:** every change is an auditable fact, and a bug that corrupts state shows up as a
replay mismatch.

**Required.** Every domain in a project built from this template is event-sourced, and every spec
package must include a `replay-matches` invariant (`cargo xtask spec-evidence` fails without one).
This template is for domains with real business rules, not CRUD; a plain CRUD service should not
start from it.

## 3. Making illegal states unrepresentable, with algebraic data types

- `Account` is an enum: `Unopened`, `Open { balance, last }` or `Closed { last }`. A balance exists
  only while the account is open, so "a closed account with money" can't even be written.
- `CommandKind` and `Event` are enums too.
- Every `match` lists all variants (wildcards are banned by the `wildcard_enum_match_arm` lint), so
  adding a variant forces every place that handles it to be revisited.

**Why it helps:** a whole class of agent bugs becomes a compile error rather than something a test
might miss.

## 4. Newtypes and smart constructors

- `Amount` keeps its `u64` private. Arithmetic goes through `checked_add` and `checked_sub`, which
  return `Option`, so overflow and going negative can't happen silently.
- `CommandId` is a distinct type, so it can't be mixed up with an amount.

**Why it helps:** the compiler rejects a quick shortcut like `balance - amount`.

## 5. Errors as values, with a closed vocabulary

- Nothing returns a sentinel value or panics. Errors are `Result` values, and `unwrap()` is banned by
  lint.
- `DomainError::code()` returns stable codes such as `insufficient-funds`, which the contract
  scenarios in [`contracts/`](../contracts) check, so an agent can't quietly rename or merge error
  cases.

## 6. Total, deterministic functions with idempotency built in

`decide` handles every combination of state and command. A command whose id already produced events
returns no events, so retries are safe by construction. `evolve` returns an error on an impossible
event or a duplicate command instead of ignoring it.

The account is split into a small `Status` (the business rules read only this) and an `Applied`
set (the idempotency bookkeeping). That split keeps the rules cheap to prove for every input; with
the set inside the proved state, Kani timed out.

**Why it helps:** there's no hidden partial behavior for an agent to trip over; the
`retrying_an_applied_command_is_a_no_op` property and the concurrency simulation check it.

## 7. Algebraic laws as properties

The invariants in each spec in [`specs/`](../specs/) are written as laws and checked by
proptest over generated command histories:

- conservation (balance equals deposits minus withdrawals)
- replay equivalence
- idempotent retry
- nothing after close

The two per-command laws, that a withdrawal or deposit changes the balance by exactly the amount,
are proved by Kani for **every** input ([`crates/domain/src/proofs.rs`](../crates/domain/src/proofs.rs)),
with `kani::cover!` so a proof can't pass vacuously.

**Why it helps:** this is the "treat it like a math problem" part. Pure functions are what make
these laws cheap to state and to prove.

## 8. Effects behind traits, as substitutable interpreters

Storage is the `EventStore` trait with two implementations: `InMemoryStore` and the PostgreSQL
`PgStore` (`crates/store-pg/`). `handle` only loads, decides and appends, and uses an optimistic
length check for concurrency. One store-law suite (`crates/store-laws/`) and the concurrency
simulation run against both, so the fake store is held to the same laws as the real one.

## How each technique is enforced

Guidance (this page, `AGENTS.md`, the `decider-core` skill, the example code) tells agents what to
do. The gates below make the important parts fail when they're ignored; they run after every edit
and before an agent stops (`.claude/hooks/`), and in CI.

| Technique | Enforced by |
|---|---|
| 1. Pure core | `domain` is `no_std` (compile error on files, network, clocks, env, threads); `cargo xtask layers` forbids runtime, clock, randomness, network and storage crates |
| 2. Event sourcing | `cargo xtask spec-evidence` requires a `replay-matches` invariant, backed by a real property, in every spec package |
| 3. Illegal states unrepresentable | `wildcard_enum_match_arm` lint forces exhaustive matches; whether the types are well designed is judged when the spec is approved |
| 4. Newtypes, checked arithmetic | `clippy::arithmetic_side_effects` denied in `domain` (raw `+`, `-`, `*` on integers don't compile) |
| 5. Errors as values | `unwrap_used`, `expect_used`, `panic` lints; contract scenarios pin the error codes |
| 6. Total functions | `panic` lint; `clippy::indexing_slicing` denied in `domain`; `evolve` tests for impossible events |
| 7. Laws as properties and proofs | `cargo xtask spec-evidence`: every invariant in `specs/` must name a test, Kani harness or contract that exists; Kani in CI |
| 8. Effects behind traits | Same as 1: the core can't perform effects, so they can only live in the shell |

---

## Not in the template yet

The research behind this template recommends these too; add them when a project needs them.

- **Effects as data:** the core returns a closed `Effect` enum, such as `SendPayment` or
  `ScheduleRetry`, and the shell interprets it. Right now the core only returns events; this matters
  once the domain needs side effects beyond storage.
- **Injected facts:** time, exchange rates and authorization decisions passed in as inputs rather
  than read by the core. The ledger doesn't need any yet.
- **Typestate** for protocol order (for example `Connection<Unauthenticated>` →
  `Connection<Authenticated>`) and **refinement types** with Flux for bounds checked at compile time.
  Not for aggregate state, which is rebuilt from events at runtime and stays an enum.
- **Process managers and sagas** for workflows across aggregates: see
  [domain-modeling.md](domain-modeling.md#6-not-in-the-template-yet-process-managers-and-sagas).
- **Relational checks between old and new code,** for refactors that claim to change nothing: run
  both versions on the same inputs and compare.
- **Deeper proofs** with Verus or Aeneas → Lean, which the pure, dependency-free core is already
  shaped for.
- **Persistent data structures** for cheap branching. These are relevant to agent search, not to
  this ledger.
- **Snapshots**, only when a stream gets long. Chassaing calls reloading every event "perfectly
  reasonable for short streams" (under about 100 events). A snapshot is state at a version, and
  it goes stale whenever the state's shape changes, so it needs a version and an upcast too.

## Event-sourcing pitfalls reported from production

The best evidence is a grounded-theory study of 19 event-sourced systems and 25 engineers (Overeem
et al., *Journal of Systems and Software*, 2021). The lessons are about the pattern, not the
language. Its five challenges, and where this template stands:

| Reported challenge | Here |
|---|---|
| Evolving events (12 engineers use upcasters; loading slows as upcasters stack up, and a store of many schemas is harder to analyse; rewriting events in place breaks immutability) | built: stored events carry an `event_version`, and the pure `domain::upcast` reads every known version on load, so `evolve` only ever sees the current `Event`; a golden corpus of old events (`contracts/events/<domain>/v1/`) must replay to its recorded state, and `upcast(encode(e)) == e` is a property ([persistence.md](persistence.md#event-versioning-and-upcasters)) |
| Rebuilding projections is slow (10 engineers) | the account summary is a separate fold (`domain::project`, `domain::catch_up`) with its own stored position, so it can be rebuilt alone; each projection stays independent for the same reason |
| Steep learning curve | the `decider-core` skill and this page |
| Lack of mature tooling | the core needs none: the store is the `EventStore` trait |
| Personal data in an immutable log | out of scope; the study's systems anonymise and rewrite events, or keep personal data in a separate store |

Practitioner reports (opinion, not measurement) add: projections must tolerate the same event
twice, and snapshots must be regenerated when the aggregate's shape changes.

## Two things that are not FP techniques but make the FP pay off

- **The spec and contracts are owned by a human.** Agents may draft changes, but only with the
  owner's approval in the session (`.claude/settings.json` asks), and `.github/CODEOWNERS` requires
  the owner's review on the PR. `cargo xtask spec-evidence` fails if a spec names evidence that
  doesn't exist.
- **Every PR declares its relation** to existing behavior: refactor, same behavior, bug fix or new
  behavior (see the PR template). Without that, an agent could "prove" a change correct against a
  spec it weakened itself.
