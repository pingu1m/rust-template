import LedgerModel.Model

/-!
# The oracle

Reads commands on stdin, one per line, in the format of `contracts/ledger/*.scenario`
(`<id> open | deposit N | withdraw N | close`), and prints each outcome the way both implementations
spell it: `opened`, `deposited N`, `withdrew N`, `closed`, `no-op` or `error <code>`. A line
`---` starts a fresh account (no command can be spelled that way, whatever the domain); any other
line prints `invalid`.
-/

open Ledger

def parseLine (line : String) : Option Command :=
  match (line.splitOn " ").filter (· ≠ "") with
  | [id, "open"] => id.toNat?.map fun id => ⟨id, .openAccount⟩
  | [id, "close"] => id.toNat?.map fun id => ⟨id, .close⟩
  | [id, "deposit", n] => do pure ⟨← id.toNat?, .deposit (← n.toNat?)⟩
  | [id, "withdraw", n] => do pure ⟨← id.toNat?, .withdraw (← n.toNat?)⟩
  | _ => none

def describe : Event → String
  | .opened _ => "opened"
  | .deposited _ n => s!"deposited {n}"
  | .withdrew _ n => s!"withdrew {n}"
  | .closed _ => "closed"

/-- One step: the printed outcome and the account afterwards. -/
def step (account : Account) (command : Command) : String × Account :=
  match account.decide command with
  | none => ("no-op", account)
  | some (.rejected code) => (s!"error {code}", account)
  | some (.accepted event) =>
    match account.evolve event with
    | some next => (describe event, next)
    | none => ("model-error", account)

partial def loop (stdin : IO.FS.Stream) (stdout : IO.FS.Stream) (account : Account) : IO Unit := do
  let line ← stdin.getLine
  if line.isEmpty then return
  let line := (line.replace "\n" "").replace "\r" ""
  if line == "---" then
    loop stdin stdout {}
  else
    match parseLine line with
    | none =>
      stdout.putStrLn "invalid"
      loop stdin stdout account
    | some command =>
      let (out, next) := step account command
      stdout.putStrLn out
      loop stdin stdout next

def main : IO Unit := do
  loop (← IO.getStdin) (← IO.getStdout) {}
