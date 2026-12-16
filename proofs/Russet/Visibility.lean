import Std

namespace Russet

-- src/content/mod.rs, src/search.rs and src/feed.rs. The input order is the
-- stable order of the snapshot. Eligibility may additionally exclude entries.
def visible {α : Type} (draft : α → Bool) (preview : Bool) (xs : List α) :=
  xs.filter fun x => preview || !(draft x)

theorem public_index {α : Type} (draft eligible : α → Bool) (preview : Bool)
    (xs : List α) :
    (visible draft preview xs).filter (fun x => !(draft x) && eligible x) =
    (visible draft false xs).filter eligible := by
  simp only [visible, List.filter_filter]
  congr 1
  funext x
  cases preview <;> cases draft x <;> simp

end Russet
