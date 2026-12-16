import Std

namespace Russet

-- src/plan.rs. Paths are lists of decoded, ASCII-folded components.
abbrev Path := List String
def disjoint (x y : Path) := ¬ x <+: y ∧ ¬ y <+: x
def compatible (files : List Path) := files.Pairwise disjoint

theorem insert {files : List Path} {x : Path} (ok : compatible files)
    (noFileAncestor : ∀ y ∈ files, ¬ y <+: x)
    (noDescendant : ∀ y ∈ files, ¬ x <+: y) : compatible (x :: files) :=
  List.pairwise_cons.mpr ⟨fun y hy => ⟨noDescendant y hy, noFileAncestor y hy⟩, ok⟩

end Russet
