import LedgerModel.Model

/-!
# Proofs about the reference model

Each theorem is a law from `specs/ledger.md`, proved for every input by Lean's kernel. These are
facts about the model; the Rust implementation is tied to the model by differential testing
(`crates/domain/tests/it/lean_oracle.rs`), which is evidence, not proof.
-/

namespace Ledger

/-- `withdraw-conserves`: an accepted withdrawal lowers the balance by exactly the amount. -/
theorem withdraw_conserves (balance id amount : Nat) (event : Event)
    (h : decide (.opened balance) ⟨id, .withdraw amount⟩ = .accepted event) :
    ∃ rest, evolve (.opened balance) event = some (.opened rest) ∧ rest + amount = balance := by
  simp only [decide] at h
  split at h
  · simp at h
  · split at h
    · simp at h
    · simp only [Outcome.accepted.injEq] at h
      subst h
      refine ⟨balance - amount, ?_, by omega⟩
      simp [evolve]
      omega

/-- `deposit-conserves`: an accepted deposit raises the balance by exactly the amount. -/
theorem deposit_conserves (balance id amount : Nat) (event : Event)
    (h : decide (.opened balance) ⟨id, .deposit amount⟩ = .accepted event) :
    evolve (.opened balance) event = some (.opened (balance + amount)) := by
  simp only [decide] at h
  split at h
  · simp at h
  · split at h
    · simp at h
    · simp only [Outcome.accepted.injEq] at h
      subst h
      simp [evolve]
      omega

/-- `accepted-events-replay`: every event the rules accept can be applied. -/
theorem accepted_events_apply (status : Status) (command : Command) (event : Event)
    (h : decide status command = .accepted event) : (evolve status event).isSome := by
  rcases command with ⟨id, kind⟩
  cases status with
  | unopened => cases kind <;> simp [decide] at h <;> subst h <;> simp [evolve]
  | closed => cases kind <;> simp [decide] at h
  | opened balance =>
    cases kind with
    | openAccount => simp [decide] at h
    | deposit amount =>
      simp only [decide] at h
      split at h
      · simp at h
      · split at h
        · simp at h
        · simp only [Outcome.accepted.injEq] at h
          subst h
          simp [evolve]
          omega
    | withdraw amount =>
      simp only [decide] at h
      split at h
      · simp at h
      · split at h
        · simp at h
        · simp only [Outcome.accepted.injEq] at h
          subst h
          simp [evolve]
          omega
    | close =>
      simp only [decide] at h
      split at h
      · simp only [Outcome.accepted.injEq] at h
        subst h
        simp [evolve, *]
      · simp at h

/-- Balances stay within `u64`: from a balance within range, every event keeps it in range. -/
theorem balance_stays_in_range (balance : Nat) (event : Event) (rest : Nat)
    (bounded : balance ≤ maxAmount)
    (h : evolve (.opened balance) event = some (.opened rest)) : rest ≤ maxAmount := by
  cases event <;> simp only [evolve] at h
  all_goals first
    | (split at h <;> simp_all <;> omega)
    | simp at h

/-- `closed-is-final`: no event applies to a closed account. -/
theorem closed_is_final (event : Event) : evolve .closed event = none := by
  cases event <;> rfl

/-- `idempotent-retry`: a command whose id was applied is a no-op. -/
theorem applied_command_is_no_op (account : Account) (command : Command)
    (h : command.id ∈ account.applied) : account.decide command = none := by
  simp [Account.decide, h]

/-- Counterexample `zero-amount moves` stays rejected: no status accepts a deposit or withdrawal
of zero. -/
theorem zero_amount_is_rejected (status : Status) (id : Nat) (event : Event) :
    decide status ⟨id, .deposit 0⟩ ≠ .accepted event ∧
      decide status ⟨id, .withdraw 0⟩ ≠ .accepted event := by
  cases status <;> simp [decide]

end Ledger
