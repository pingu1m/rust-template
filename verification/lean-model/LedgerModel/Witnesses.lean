import LedgerModel.Proofs

/-!
# Witnesses: the theorems' hypotheses can hold

A theorem whose hypotheses can never all be true proves nothing. For each theorem in `Proofs.lean`
with hypotheses, a concrete input below satisfies all of them, checked by `lake build`, so the
theorem says something about at least that input. Theorems without hypotheses (`closed_is_final`,
`zero_amount_is_rejected`, `decide_matches_the_spec`) need none.
-/

namespace Ledger

/-- `withdraw_conserves`: withdrawing 3 from a balance of 10 is accepted. -/
example : decide (.opened 10) ⟨1, .withdraw 3⟩ = .accepted (.withdrew 1 3) := rfl

/-- `withdraw_conserves` at the edge: withdrawing the whole balance is accepted. -/
example : decide (.opened 10) ⟨1, .withdraw 10⟩ = .accepted (.withdrew 1 10) := rfl

/-- `deposit_conserves`: depositing 5 into a balance of 10 is accepted. -/
example : decide (.opened 10) ⟨1, .deposit 5⟩ = .accepted (.deposited 1 5) := rfl

/-- `deposit_conserves` at the edge: a deposit that fills the balance to `maxAmount` is accepted. -/
example : decide (.opened (maxAmount - 1)) ⟨1, .deposit 1⟩ = .accepted (.deposited 1 1) := by
  decide

/-- `accepted_events_apply`: opening an unopened account is accepted. -/
example : decide .unopened ⟨1, .openAccount⟩ = .accepted (.opened 1) := rfl

/-- `accepted_events_apply`: closing an empty account is accepted. -/
example : decide (.opened 0) ⟨2, .close⟩ = .accepted (.closed 2) := rfl

/-- `balance_stays_in_range`: a balance within range, and an event that applies to it. -/
example : 10 ≤ maxAmount ∧ evolve (.opened 10) (.deposited 1 5) = some (.opened 15) :=
  ⟨by decide, rfl⟩

/-- `balance_stays_in_range` at the edge: an event that brings the balance to `maxAmount`. -/
example : maxAmount - 1 ≤ maxAmount ∧
    evolve (.opened (maxAmount - 1)) (.deposited 1 1) = some (.opened maxAmount) :=
  ⟨by decide, by decide⟩

/-- `applied_command_is_no_op`: a command whose id is among the applied ids. -/
example : (⟨1, .close⟩ : Command).id ∈ ({ status := .opened 0, applied := [1] } : Account).applied :=
  by decide

end Ledger
