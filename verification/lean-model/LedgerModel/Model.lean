/-!
# The ledger reference model

The rules of `specs/ledger.md`, written as directly as possible over natural numbers. This model is
independent of the implementation: it is the spec made executable and provable. `Proofs.lean` proves
its laws; `Main.lean` runs it as an oracle that the implementation is compared against
(`crates/domain/tests/it/lean_oracle.rs` in the Rust template, `tests/core/test_lean_oracle.py` in
the Python template). Both templates carry this directory unchanged.
-/

namespace Ledger

/-- The largest balance an account can hold: `u64` in Rust, `MAX_MINOR_UNITS` in Python. -/
def maxAmount : Nat := 2 ^ 64 - 1

/-- The business state the rules read. -/
inductive Status where
  | unopened
  | opened (balance : Nat)
  | closed
  deriving DecidableEq, Repr

/-- What a command asks for. -/
inductive Kind where
  | openAccount
  | deposit (amount : Nat)
  | withdraw (amount : Nat)
  | close
  deriving DecidableEq, Repr

/-- A command with its client-chosen idempotency key. -/
structure Command where
  id : Nat
  kind : Kind
  deriving DecidableEq, Repr

/-- A fact recorded in the history. -/
inductive Event where
  | opened (id : Nat)
  | deposited (id amount : Nat)
  | withdrew (id amount : Nat)
  | closed (id : Nat)
  deriving DecidableEq, Repr

/-- The outcome of deciding a fresh command. Rejections carry the stable error code. -/
inductive Outcome where
  | accepted (event : Event)
  | rejected (code : String)
  deriving DecidableEq, Repr

/-- The contract table of `specs/ledger.md`. -/
def decide : Status → Command → Outcome
  | .unopened, ⟨id, .openAccount⟩ => .accepted (.opened id)
  | .unopened, _ => .rejected "not-open"
  | .closed, _ => .rejected "account-closed"
  | .opened _, ⟨_, .openAccount⟩ => .rejected "already-open"
  | .opened balance, ⟨id, .deposit amount⟩ =>
    if amount = 0 then .rejected "zero-amount"
    else if balance + amount > maxAmount then .rejected "balance-overflow"
    else .accepted (.deposited id amount)
  | .opened balance, ⟨id, .withdraw amount⟩ =>
    if amount = 0 then .rejected "zero-amount"
    else if amount > balance then .rejected "insufficient-funds"
    else .accepted (.withdrew id amount)
  | .opened balance, ⟨id, .close⟩ =>
    if balance = 0 then .accepted (.closed id) else .rejected "non-zero-balance"

/-- The status after one event, or `none` if the event is impossible there. -/
def evolve : Status → Event → Option Status
  | .unopened, .opened _ => some (.opened 0)
  | .opened balance, .deposited _ amount =>
    if balance + amount ≤ maxAmount then some (.opened (balance + amount)) else none
  | .opened balance, .withdrew _ amount =>
    if amount ≤ balance then some (.opened (balance - amount)) else none
  | .opened balance, .closed _ => if balance = 0 then some .closed else none
  | _, _ => none

/-- The command id recorded by an event. -/
def Event.id : Event → Nat
  | .opened id | .deposited id _ | .withdrew id _ | .closed id => id

/-- An account: its status and the ids of commands that produced events. -/
structure Account where
  status : Status := .unopened
  applied : List Nat := []

/-- What happens to a command against an account: `none` is a no-op retry. -/
def Account.decide (account : Account) (command : Command) : Option Outcome :=
  if command.id ∈ account.applied then none else some (Ledger.decide account.status command)

/-- Applies an accepted event to an account. -/
def Account.evolve (account : Account) (event : Event) : Option Account :=
  if event.id ∈ account.applied then none
  else (Ledger.evolve account.status event).map fun status =>
    { status, applied := event.id :: account.applied }

end Ledger
