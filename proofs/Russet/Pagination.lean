import Std

namespace Russet

-- src/config.rs and src/provider/handlers.rs. Zero-based pages, entries and offsets.
def pages (n k : Nat) := (n - 1) / k + 1
def onPage (i p k : Nat) := p * k ≤ i ∧ i < p * k + k

theorem page_iff {k : Nat} (hk : 0 < k) (i p : Nat) :
    onPage i p k ↔ i / k = p := by
  unfold onPage
  rw [← Nat.succ_mul, ← Nat.div_lt_iff_lt_mul hk, ← Nat.le_div_iff_mul_le hk]
  omega

theorem partition {n k i : Nat} (hk : 0 < k) (hi : i < n) :
    ∃ p, p < pages n k ∧ onPage i p k ∧ ∀ q, onPage i q k → q = p := by
  refine ⟨i / k, ?_, (page_iff hk _ _).mpr rfl, fun q h => ((page_iff hk _ _).mp h).symm⟩
  exact Nat.lt_succ_of_le (Nat.div_le_div_right (by omega))

theorem offset_safe {n k p : Nat} (hp : p < pages n k) : p * k ≤ n := by
  have h : p ≤ (n - 1) / k := Nat.le_of_lt_succ hp
  exact Nat.le_trans (Nat.mul_le_mul_right k h)
    (Nat.le_trans (Nat.div_mul_le_self _ _) (Nat.sub_le _ _))

def slices {α : Type} (xs : List α) (k : Nat) :=
  (List.range (pages xs.length k)).map fun p => (xs.drop (p * k)).take k

theorem empty_listing {α : Type} (k : Nat) : slices ([] : List α) k = [[]] := by
  simp [slices, pages]

theorem flatten_slices {α : Type} (xs : List α) {k : Nat} (hk : 0 < k) :
    (slices xs k).flatten = xs := by
  have partialPages (n : Nat) :
      ((List.range n).map fun p => (xs.drop (p * k)).take k).flatten = xs.take (n * k) := by
    induction n with
    | zero => simp
    | succ n ih =>
      rw [List.range_succ, List.map_append, List.flatten_append, ih, Nat.succ_mul]
      simp [List.take_add]
  unfold slices
  rw [partialPages]
  apply List.take_of_length_le
  unfold pages
  have h : xs.length - 1 < ((xs.length - 1) / k + 1) * k :=
    (Nat.div_lt_iff_lt_mul hk).mp (Nat.lt_succ_self _)
  omega

end Russet
