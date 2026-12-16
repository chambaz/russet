import Lean
import Russet

open Lean Russet

-- Render the same normalized heading bases and reserved ID as the Markdown test.
def headings :=
  ids true ["intro-2"] start ["intro", "intro-1", "intro", "intro", "section", "section"]

def listing (count size : Nat) : Json :=
  let slugs := (List.range count).map fun i => s!"post-{100 + i}"
  let paths := slugs.map fun slug => ["blog", slug, "index.html"]
  let tree := publish (fun path => path[1]?.getD "") (fun _ => none) paths.reverse
  Json.mkObj [
    ("size", toJson size),
    ("pages", toJson (slices slugs size)),
    ("files", Json.mkObj (paths.map fun p => (String.intercalate "/" p, toJson (tree p))))]

def main : IO Unit :=
  IO.println (Json.mkObj [
    ("headings", toJson headings),
    ("listings", toJson [listing 0 2, listing 4 2, listing 65 16])]).pretty
