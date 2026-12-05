import LedgerModel.Proofs

/-! CI prints these and fails unless only Lean's standard axioms appear. -/

#print axioms Ledger.withdraw_conserves
#print axioms Ledger.deposit_conserves
#print axioms Ledger.accepted_events_apply
#print axioms Ledger.balance_stays_in_range
#print axioms Ledger.closed_is_final
#print axioms Ledger.applied_command_is_no_op
#print axioms Ledger.zero_amount_is_rejected
#print axioms Ledger.decide_matches_the_spec
