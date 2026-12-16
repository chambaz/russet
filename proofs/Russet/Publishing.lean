import Russet.Paths

namespace Russet

-- src/publish.rs. Model successful writes by their final file contents.
def put {α : Type} (tree : Path → Option α) (p : Path) (v : α) :=
  fun q => if q = p then some v else tree q

theorem writes_commute {α : Type} (tree : Path → Option α)
    {p q : Path} (apart : disjoint p q) (a b : α) :
    put (put tree p a) q b = put (put tree q b) p a := by
  have ne : p ≠ q := by
    intro same
    subst q
    exact apart.1 ⟨[], by simp⟩
  funext key
  by_cases h : key = p
  · subst key
    simp [put, ne]
  · simp [put, h]

-- A plan associates one body with each path. Reordering paths reorders
-- complete writes, never the association between a path and its body.
def publish {α : Type} (body : Path → α) (tree : Path → Option α) (plan : List Path) :=
  plan.foldl (fun t p => put t p (body p)) tree

theorem publish_perm {α : Type} (body : Path → α) (tree : Path → Option α)
    {xs ys : List Path} (order : xs.Perm ys) (ok : compatible xs) :
    publish body tree xs = publish body tree ys := by
  induction order generalizing tree with
  | nil => rfl
  | cons p _ ih => exact ih _ (List.pairwise_cons.mp ok).2
  | swap p q tail =>
    have apart := (List.pairwise_cons.mp ok).1 p (by simp)
    simp only [publish, List.foldl_cons]
    rw [writes_commute tree apart]
  | trans h _ ih₁ ih₂ =>
    apply (ih₁ tree ok).trans
    apply ih₂
    exact h.pairwise ok (fun d => ⟨d.2, d.1⟩)

end Russet
