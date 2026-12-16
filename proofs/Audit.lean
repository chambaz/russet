import Lean
import Russet

open Lean

-- Inspect imported declarations, including private lemmas and dependencies
-- that are not apparent from the text of a proof.
run_cmd do
  let env ← getEnv
  let mut checked : Nat := 0
  for mod in env.header.moduleNames, data in env.header.moduleData do
    unless Name.isPrefixOf `Russet mod do continue
    for decl in data.constants do
      if decl.isAxiom then
        throwError "unexpected axiom: {decl.name}"
      if decl.isTheorem then
        for ax in ← collectAxioms decl.name do
          unless #[``propext, ``Classical.choice, ``Quot.sound].contains ax do
            throwError "{decl.name} depends on {ax}"
        checked := checked + 1
  if checked == 0 then throwError "no Russet theorems found"
  logInfo m!"Checked dependencies of {checked} theorem declarations (including compiler-generated lemmas)"
