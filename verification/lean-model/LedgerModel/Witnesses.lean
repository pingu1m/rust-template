import LedgerModel.Proofs

/-!
# Witnesses: the theorems' hypotheses can hold

A theorem whose hypotheses can never all be true proves nothing. For each theorem in `Proofs.lean`
that has hypotheses, an `example` below gives a concrete input that satisfies all of them, checked
by `lake build`. Theorems without hypotheses (`closed_is_final`, `zero_amount_is_rejected`) need
none.
-/

namespace Ledger

/-- `withdraw_conserves`: a withdrawal is accepted, here one of exactly the balance. -/
example : ∃ balance id amount event,
    decide (.opened balance) ⟨id, .withdraw amount⟩ = .accepted event :=
  ⟨10, 1, 10, .withdrew 1 10, rfl⟩

/-- `deposit_conserves`: a deposit is accepted, here one that fills the balance to `maxAmount`. -/
example : ∃ balance id amount event,
    decide (.opened balance) ⟨id, .deposit amount⟩ = .accepted event :=
  ⟨maxAmount - 1, 1, 1, .deposited 1 1, by decide⟩

/-- `accepted_events_apply`: some status accepts some command, for each kind of command. -/
example : ∃ status command event, decide status command = .accepted event :=
  ⟨.unopened, ⟨1, .openAccount⟩, .opened 1, rfl⟩

example : ∃ balance id event, decide (.opened balance) ⟨id, .close⟩ = .accepted event :=
  ⟨0, 1, .closed 1, rfl⟩

/-- `balance_stays_in_range`: a bounded balance and an event that applies to it, here reaching
`maxAmount`. -/
example : ∃ balance event rest,
    balance ≤ maxAmount ∧ evolve (.opened balance) event = some (.opened rest) :=
  ⟨maxAmount - 1, .deposited 1 1, maxAmount, by decide, by decide⟩

/-- `applied_command_is_no_op`: a command whose id is in the account's applied list. -/
example : ∃ (account : Account) (command : Command), command.id ∈ account.applied :=
  ⟨{ status := .opened 5, applied := [1] }, ⟨1, .deposit 3⟩, List.mem_singleton.mpr rfl⟩

end Ledger
