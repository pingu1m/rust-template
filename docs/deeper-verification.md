# Deeper verification

**Status:** the template proves per-command laws with Kani. Everything here is added per project
when a component's risk justifies it. Concentrate deep proofs under small, stable, reused cores;
never on fast-moving glue.

## Choose by risk

| Tier | Obligations | Tools | Human authority |
|---|---|---|---|
| Routine | Existing contracts kept; no panics or overflow | The template's gates + targeted Kani harnesses | Auto-merge inside approved envelopes |
| Sensitive pure logic | Functional correctness of parsing, arithmetic, serialization, state transitions | Kani contracts; Verus for maintained abstract specs; Flux or Creusot pilots | Review new or weakened specs and assumptions |
| Unsafe or security-critical cores | Memory and layout; refinement to a trusted spec | Kani + Verus or Aeneas → Lean; Miri; a second engine (ESBMC) for critical harnesses | Review boundaries, stubs, axioms, FFI |
| Concurrent, distributed, cross-language | Model-specific safety and liveness | Loom or Shuttle; TLA+ or P models; deterministic simulation (turmoil, madsim); integration tests | Escalate outside validated envelopes |

## Tools, briefly

- **Kani:** bounded model checking plus function and loop contracts. Production-proven (Rust
  standard library CI runs 16,000+ harnesses per change; Firecracker, s2n-quic). Does not model
  concurrency or Rust's aliasing rules. Always use `kani::cover!` and record unwind bounds.
- **Verus:** deductive proofs in Rust syntax. Strong systems results; proofs can be several times
  the code (31K proof lines for 6.1K code lines in its SOSP 2024 study). Use for stable cores.
- **Aeneas → Lean (also via `cargo hax into lean`):** translates safe, sequential Rust into Lean
  for kernel-checked proofs. Microsoft's SymCrypt ships Lean proofs for production ML-KEM and SHA-3
  this way (237K Lean lines for 16.7K Rust). A successful translation proves nothing by itself;
  require named theorems and reject `sorry`.
- **Flux:** refinement types for bounds and numeric relations, with far less annotation than full
  proof tools.
- **`core::contracts`:** still a nightly experiment; don't design around it yet.

## The Cedar pattern: a Lean model as the oracle

AWS's Cedar keeps a small Lean model with proofs of its key properties, a separate production Rust
implementation, and differential random testing between them, and releases only when all three are
in sync. The proofs found 4 bugs; the differential and property tests found 21. Start here before
attempting full refinement proofs: build a Lean model of one decision function, prove its key
properties, run it as an oracle against the Rust core (and any Python or TypeScript caller), and
keep every disagreement as a regression fixture.

## Proofs and agents

- Agents write most proof text now, within fixed specs. Let them edit code and proof steps; never
  let them weaken a postcondition, strengthen a precondition, add an axiom or trusted function, or
  disable a check.
- Proof repair is partial: the best Verus repair tool fixes 88% on an easy benchmark but 29–41% on
  harder ones. Run repair as a budgeted loop; a proof that can't be repaired defers the PR.
- Route by obligation type: structural and arithmetic lemmas to agents; loop invariants, domain
  algebra and external-interface axioms to people.
- Run a prover bake-off on your own obligations before choosing (DeepSeek-Prover, Kimina, Goedel,
  Harmonic Aristotle, AlphaProof Code if available).

## Other checks worth adding when they apply

- **Miri** for any `unsafe` (strict provenance, several seeds).
- **cargo-fuzz** for every parser or decoder of untrusted input; keep the corpus and replay crashes.
- **Deterministic simulation** for networked or storage code: one seed reproduces one execution;
  add a determinism check that the same seed gives identical traces.
- **cargo-semver-checks** for published crates (it catches the breakages it has detectors for).
- **Runtime monitors** that check production behavior against the spec's invariants.
