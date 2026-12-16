# Modeling a domain

How to turn a business problem into the decider shape this template checks. Read
[functional-patterns.md](functional-patterns.md) for *why* the shape works; this page is *how to get
there* and *where to stop*. The ledger in `crates/domain` is the worked example.

Most of this is practitioner guidance (Wlaschin, Chassaing, King, Wayne, Seemann, Dudycz, Young),
not measured evidence: no study measures defect or change-cost outcomes for this style. What the
template relies on is mechanical: exhaustive matches, pure functions that can be tested and
proved, and replay.

## 1. Before code: write the domain down

1. **Listen to the domain, not the database or a class diagram.** Tables and class hierarchies
   bend the model (Wlaschin's example: an invented `OrderBase` superclass. "Try asking the domain
   expert what an OrderBase is!").
2. **Write it as text a domain expert can read**, in the spec (`specs/<domain>.md`):
   ```text
   workflow "Withdraw"
     input:  Withdraw command (account, amount, command id)
     output: Withdrawn event, or a rejection (insufficient-funds, account-closed, ...)
   data Account = Unopened OR Open(balance) OR Closed
   data Withdraw = CommandId AND Amount
   ```
   AND is a struct, OR is an enum, `???` marks what nobody knows yet.
3. **Cut it into Event Modeling slices.** Each workflow step is exactly one of:
   | Slice | In code | Specified as |
   |---|---|---|
   | Command: intention → event | a `decide` case | given events / when command / then events or error (a contract scenario) |
   | View: events → read model | a projection fold (`domain::project`) | given events / then view |
   | Automation: a to-do view → command | a process manager (see section 6) | given view / when triggered / then commands |
   | Translation: external event → our event | a parser at the boundary | given external input / then our command or rejection |
4. **Check information completeness:** every field has an origin and a destination. If the next
   step needs a value, the event that leads to it must carry it.
5. **Keep apart what the experts keep apart**, even when the structure is identical (shipping vs
   billing address): they evolve separately.

## 2. Choosing types

**Alternatives and lifecycles are enums.** Replace a flag plus optional fields with one variant per
real possibility; data lives only in the variant where it's valid (`Status::Open { balance }`).
When the combinations explode, look for the missing concept instead of listing them (Wlaschin's 15
contact combinations became one `ContactMethod` enum).

**Model a lifecycle as states only when it earns it.** It does when the states are mutually
exclusive, transitions come from commands or events, each state has data the others must not see,
and fixed business rules depend on the state. It doesn't when the states don't matter to any rule
(a draft/published flag nobody checks), when transitions happen outside this service, or when the
rules change often enough to belong in data (Wlaschin, *Making state explicit*).

**Prefer constructive types; a newtype is a name, not a proof** (King, *Names are not type
safety*). An enum of valid cases can't hold an invalid one anywhere. A newtype like
`Amount(u64)` with a checked constructor is only safe *outside* its module: code inside the module
can build an invalid one, and so could a derived deserializer. So:
- keep each newtype's module small, and its constructors the only way in;
- never derive `Deserialize` on a domain type: parse wire data into DTOs in the shell, then call
  the smart constructor (`crates/http-api` does this). `cargo xtask layers` forbids `serde` in the
  domain crate, so this can't creep in;
- property-test the constructors and checked operations (`money.rs` has Kani contracts too).

**Parse, don't validate** (King). At every boundary, turn raw input into the most precise type as
early as possible, and fail there; the core never re-checks. A check that returns nothing (`fn
validate(&x) -> Result<(), E>`) throws the proof away; a parser returns the refined type.

**Illegal states vs unwanted states** (Wayne, 2026). An *illegal* state must never exist
(a negative balance): make it unrepresentable. An *unwanted* state must not last, but the system
has to be able to hold it, because the outside world can produce it (a payment that arrives for a
closed account, an overbooking). Don't make those unrepresentable: record them as facts and
resolve them with a rule or a process manager. Rejecting a command is fine; refusing to record
something that already happened is not.

**Stop before type tricks.** Minsky's Jane Street rules include "Make illegal states
unrepresentable" *and* "Avoid complex type hackery". Encoding a rule in types is worth it when the
rule is stable and checked everywhere; dynamic or cross-aggregate rules belong in `decide`, specs
and tests. Typestate (`Connection<Authenticated>`) suits in-process protocols and builders. It does
not suit aggregate state: that state is rebuilt from stored events at runtime, so it must stay an
enum that `decide` and `evolve` match on.

## 3. Errors: three kinds

From Wlaschin's *Against Railway-Oriented Programming*:

| Kind | Example | Here |
|---|---|---|
| Domain error: expected, part of the business | insufficient funds, account closed | a `DomainError` variant with a stable code, returned as a value |
| Bug: the program is wrong | an invariant broken inside the core | not a domain error: the checked types make most impossible; `evolve` returns `ReplayError` for corrupt history; a true "can't happen" panics and is caught at the top |
| Infrastructure failure | timeout, lost connection | handled in the shell (`crates/app`), never inside `decide`; whether it is retried or surfaced is decided per case |

Don't turn every failure into a `Result` "just because": only what the domain needs to talk about.

## 4. Dependencies and effects: the sandwich

Every use case is **gather → decide (pure) → act**: load events (and any facts such as time or
rates), call `decide`, append the result and perform any returned effects. `handle` in
`crates/app/src/lib.rs` is
the example. When a decision seems to need more data midway, try in this order (Seemann):

1. return the decision as a value and let the shell act on it;
2. fetch everything the decision could need up front (measure before worrying about cost);
3. check whether the second lookup really depends on the first;
4. only for genuinely long, interactive flows, use a process manager (section 6) or several
   sandwiches in sequence.

Not in this template, by design: Reader monads, free-monad interpreters, tagless final, effect
libraries. Wlaschin ranks them last ("overkill" by default) and De Goes argues tagless final rarely
pays outside libraries. Pass ports as traits (`EventStore`) at the edge; the core takes plain data.

## 5. The decider and its tests

Shape (Chassaing's decider): `decide(state, command) -> events or error`, `evolve(state, event) ->
state`, an initial state, `replay` as the fold. In this template:

- `decide` returns an **empty list** for an already-processed command. A non-empty-list signature
  can't express that no-op (Zalas ran into this).
- **Every command is checked against the current state.** Zalas's Kotlin example let "join" ignore
  the state and start a game twice. Here `decide_matches_the_spec` (Kani) checks every
  `(status, command)` pair against the spec table, so a missing guard fails a proof.
- Tests read as **given events / when command / then events or error**: contract scenarios,
  unit tests and properties. Prefer several small tests to several commands in one (Dudycz).

## 6. Not in the template yet: process managers and sagas

Add one when a workflow spans aggregates or waits on the outside world.

- A **saga** is stateless: it maps an event to the next command and, on failure, to a compensating
  command. Prefer it (Dudycz).
- A **process manager** has state; write it as another decider whose outputs are commands, with its
  own stream. Make it idempotent by causation id (a crash between appending its outputs and saving
  its position can decide the same input twice), and add a timeout that raises an event when a step
  never completes.
- Cross-aggregate rules are not invariants of either aggregate; they are enforced by these flows
  and checked over time (a "liveness" property: the unwanted state is eventually resolved).

## 7. Evolving the model

- **Events are facts and never change.** A new version must be convertible from the old one;
  otherwise it is a new event (Young). Upcast on read (`domain::upcast`), add fields with defaults,
  never rename in place. See [persistence.md](persistence.md#event-versioning-and-upcasters).
- **Snapshots** only when a stream is long; replaying a few hundred events is usually fast enough,
  and a snapshot must be rebuilt when the state's shape changes.
- **A new state or command** is a spec change first (section 1), then the types: the compiler then
  lists every `match` that must handle it.

## Sources

Wlaschin: *Domain Modeling Made Functional* (Pragmatic, 2018), *Designing with types*, *Against
Railway-Oriented Programming*, *Six approaches to dependency injection* (fsharpforfunandprofit.com).
Chassaing, *Functional Event Sourcing Decider* (2021). Zalas, *Functional domain model* series
(2023). King, *Parse, don't validate* (2019) and *Names are not type safety* (2020). Wayne, *Making
illegal states unrepresentable* (2020) and *Illegal vs unwanted states* (2026). Seemann, *Dependency
rejection* (2017) and *Impureim sandwich* (2020). De Goes, *The False Hope of Managing Effects with
Tagless-Final* (2019). Dudycz, *Testing event sourcing* and *Saga and process manager*
(event-driven.io). Dymitruk, *What is Event Modeling*. Young, *Versioning in an Event Sourced
System*. Minsky, *Effective ML*. Full list and evidence grading: the research library's track 08.
