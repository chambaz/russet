import Std

/- These models use natural numbers and assume validated inputs.
   Check with Lean 4.36.0 using lean --trust=0 proofs/Invariants.lean. -/
namespace Russet

-- src/content/markdown.rs. Zero denotes the unsuffixed base.
def Below (used : Nat → Prop) (cursor : Nat) := ∀ i < cursor, used i

theorem advance {used : Nat → Prop} {i : Nat}
    (h : Below used i) (occupied : used i) : Below used (i + 1) := by
  intro j hj
  by_cases same : j = i
  · exact same.symm ▸ occupied
  exact h j (by omega)

-- Another heading or an explicit ID may take a suffix between two lookups.
theorem reserve {used more : Nat → Prop} {i : Nat}
    (h : Below used i) (grows : ∀ j, used j → more j) : Below more i :=
  fun j hj => grows j (h j hj)

theorem allocate {used : Nat → Prop} {i : Nat}
    (h : Below used i) (free : ¬ used i) :
    (¬ used i ∧ ∀ j, ¬ used j → i ≤ j) ∧
    Below (fun j => used j ∨ j = i) (i + 1) := by
  exact ⟨⟨free, fun j hj => Nat.le_of_not_lt fun lt => hj (h j lt)⟩,
    advance (reserve h (fun _ hu => Or.inl hu)) (Or.inr rfl)⟩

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

-- src/feed.rs. Size includes the opening and closing XML tags throughout.
theorem sitemap_step {count size row overhead limit cap : Nat}
    (nonzero : 0 < limit) (valid : count ≤ limit) (fits : overhead + row ≤ cap) :
    let flush := count = limit ∨ size + row > cap
    (if flush then 1 else count + 1) ≤ limit ∧
    (if flush then overhead + row else size + row) ≤ cap := by
  dsimp
  split <;> omega

-- src/plan.rs. Paths are lists of decoded, ASCII-folded components.
abbrev Path := List String
def disjoint (x y : Path) := ¬ x <+: y ∧ ¬ y <+: x
def compatible (files : List Path) := files.Pairwise disjoint

theorem insert {files : List Path} {x : Path} (ok : compatible files)
    (noFileAncestor : ∀ y ∈ files, ¬ y <+: x)
    (noDescendant : ∀ y ∈ files, ¬ x <+: y) : compatible (x :: files) :=
  List.pairwise_cons.mpr ⟨fun y hy => ⟨noDescendant y hy, noFileAncestor y hy⟩, ok⟩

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
