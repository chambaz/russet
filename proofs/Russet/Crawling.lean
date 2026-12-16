import Std

namespace Russet

-- src/build.rs. Every accepted discovery increments both counters once.
def crawl (limit depth : Nat) (count parent : Nat) : Option (Nat × Nat) :=
  if parent ≥ depth ∨ count ≥ limit then none else some (count + 1, parent + 1)

theorem crawl_bounds {limit depth count parent total child : Nat}
    (accepted : crawl limit depth count parent = some (total, child)) :
    count < total ∧ total ≤ limit ∧ parent < child ∧ child ≤ depth := by
  unfold crawl at accepted
  split at accepted
  · contradiction
  · simp only [Option.some.injEq, Prod.mk.injEq] at accepted
    omega

end Russet
