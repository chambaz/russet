import Std

namespace Russet

-- src/feed.rs. Size includes the opening and closing XML tags throughout.
theorem sitemap_step {count size row overhead limit cap : Nat}
    (nonzero : 0 < limit) (valid : count ≤ limit) (fits : overhead + row ≤ cap) :
    let flush := count = limit ∨ size + row > cap
    (if flush then 1 else count + 1) ≤ limit ∧
    (if flush then overhead + row else size + row) ≤ cap := by
  dsimp
  split <;> omega

end Russet
