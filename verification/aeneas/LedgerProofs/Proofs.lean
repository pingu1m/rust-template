import LedgerProofs.Domain

open Aeneas Aeneas.Std Result domain

/-- The shipped `Amount::checked_sub`, as translated by Aeneas, succeeds, returns `none` exactly
when the subtraction would go below zero, and otherwise returns the exact difference. -/
theorem amount_checked_sub_spec (a b : Std.U64) :
    money.Amount.checked_sub a b ⦃ r =>
      match r with
      | some z => b.val ≤ a.val ∧ (z : Std.U64).val = a.val - b.val
      | none => a.val < b.val ⦄ := by
  have h := U64.checked_sub_bv_spec a b
  unfold money.Amount.checked_sub
  cases hc : a.checked_sub b <;>
    simp_all [lift, money.Amount.constructor, P.Insts.CoreOpsFunctionFnOnceTupleU64Amount.call_once]

/-- The shipped withdrawal rule (`decide_withdraw`, translated by Aeneas) accepts exactly when the
amount is non-zero and covered by the balance. -/
theorem decide_withdraw_spec (balance requested : Std.U64) :
    account.decide_withdraw balance requested ⦃ r =>
      (r = core.result.Result.Ok ()) ↔ (requested.val ≠ 0 ∧ requested.val ≤ balance.val) ⦄ := by
  have h := U64.checked_sub_bv_spec balance requested
  unfold account.decide_withdraw money.Amount.is_zero money.Amount.checked_sub
  by_cases hz : requested = 0#u64
  · subst hz
    simp
  · cases hc : balance.checked_sub requested <;>
      simp_all [lift, money.Amount.constructor, P.Insts.CoreOpsFunctionFnOnceTupleU64Amount.call_once,
        core.option.Option.ok_or,
        account.decide_withdraw.closure.Insts.CoreOpsFunctionFnOnceTupleAmountTuple.call_once] <;>
      first | omega | (constructor <;> intro <;> simp_all <;> omega) | skip
