import Lake
open Lake DSL

/-! The ledger's reference model in Lean: definitions, proofs, and an executable oracle that the
Rust implementation is differentially tested against. No dependencies beyond Lean core. -/

package «ledger-model»

@[default_target] lean_lib LedgerModel {}

@[default_target] lean_exe «ledger-oracle» where
  root := `Main
