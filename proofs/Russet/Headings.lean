import Std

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

-- Use actual strings, so "intro-1" can collide with a suffix of "intro".
def candidate (base : String) (i : Nat) :=
  if i = 0 then base else base ++ "-" ++ i.repr

theorem candidate_injective (base : String) {i j : Nat}
    (eq : candidate base i = candidate base j) : i = j := by
  unfold candidate at eq
  split at eq <;> split at eq
  · omega
  · have h := congrArg String.length eq
    simp at h
    have : "-".length = 1 := rfl
    omega
  · have h := congrArg String.length eq
    simp at h
    have : "-".length = 1 := rfl
    omega
  · exact Nat.repr_injective ((String.append_right_inj _).mp eq)

-- There cannot be more occupied consecutive suffixes than reserved strings.
theorem cursor_bound {used : List String} {base : String} {i : Nat}
    (h : Below (fun j => candidate base j ∈ used) i) : i ≤ used.length := by
  have unique : ((List.range i).map (candidate base)).Nodup := by
    rw [List.Nodup, List.pairwise_map]
    exact List.Pairwise.imp (fun ne eq => ne (candidate_injective base eq)) List.nodup_range
  have sub : (List.range i).map (candidate base) ⊆ used := by
    intro x hx
    obtain ⟨j, hj, rfl⟩ := List.mem_map.mp hx
    exact h j (List.mem_range.mp hj)
  simpa using unique.length_le_of_subset sub

-- Structural recursion makes the stopping bound explicit. The proof below
-- shows even the last candidate is free if the search reaches it.
def seek (used : List String) (base : String) (i : Nat) : Nat → Nat
  | 0 => i
  | fuel + 1 =>
    if candidate base i ∈ used then seek used base (i + 1) fuel else i

theorem seek_spec (used : List String) (base : String) (i fuel : Nat)
    (h : Below (fun j => candidate base j ∈ used) i) (enough : used.length ≤ i + fuel) :
    let n := seek used base i fuel
    Below (fun j => candidate base j ∈ used) n ∧ candidate base n ∉ used := by
  induction fuel generalizing i with
  | zero =>
    refine ⟨h, fun occupied => ?_⟩
    have := cursor_bound (advance h occupied)
    omega
  | succ fuel ih =>
    rw [seek]
    split
    · exact ih _ (advance h ‹_›) (by omega)
    · exact ⟨h, ‹_›⟩

abbrev Cursors := String → Nat

def Valid (used : List String) (cursor : Cursors) :=
  ∀ base, Below (fun j => candidate base j ∈ used) (cursor base)

def start : Cursors := fun _ => 0

theorem start_valid (used : List String) : Valid used start :=
  fun _ _ h => False.elim (Nat.not_lt_zero _ h)

def bump (cursor : Cursors) (base : String) (n : Nat) : Cursors :=
  fun b => if b = base then n + 1 else cursor b

-- The reference resets all cursors after each allocation.
def ids (cache : Bool) (used : List String) (cursor : Cursors) : List String → List String
  | [] => []
  | base :: rest =>
    let n := seek used base (cursor base) used.length
    let id := candidate base n
    id :: ids cache (id :: used) (if cache then bump cursor base n else start) rest

theorem ids_correct (bases used : List String) (cursor : Cursors)
    (valid : Valid used cursor) (distinct : used.Nodup) :
    ids true used cursor bases = ids false used start bases ∧
    (ids true used cursor bases ++ used).Nodup := by
  induction bases generalizing used cursor with
  | nil => simp [ids, distinct]
  | cons base rest ih =>
    let n := seek used base (cursor base) used.length
    let id := candidate base n
    obtain ⟨below, free⟩ := seek_spec used base _ used.length (valid base) (by omega)
    obtain ⟨first, next⟩ := allocate below free
    obtain ⟨below₀, free₀⟩ := seek_spec used base 0 used.length (start_valid used base) (by omega)
    have same : n = seek used base 0 used.length :=
      Nat.le_antisymm (first.2 _ free₀) ((allocate below₀ free₀).1.2 _ free)
    have valid' : Valid (id :: used) (bump cursor base n) := by
      intro b
      unfold bump
      split
      · subst b
        refine reserve next ?_
        intro j hj
        rcases hj with old | rfl
        · exact List.mem_cons_of_mem _ old
        · exact List.mem_cons_self
      · exact reserve (valid b) (fun _ old => List.mem_cons_of_mem _ old)
    obtain ⟨eq, unique⟩ := ih _ _ valid' (List.nodup_cons.mpr ⟨free, distinct⟩)
    constructor
    · simp only [ids, ite_true, Bool.false_eq_true, ite_false, start, ← same]
      exact congrArg (List.cons id) eq
    · exact List.perm_middle.nodup_iff.mp unique

end Russet
