# Lean proofs

[Lean workflow runs](https://github.com/chambaz/russet/actions/workflows/lean.yml)

Lean checks mathematical models of Russet's publishing algorithms. Rust integration
tests compare selected examples with files from real builds. The proofs apply to
the models. The examples can detect differences between the models and Rust, but
cannot prove that the implementations agree for every input.

Jake Burden contributed the original seven models and 11 theorems in
[PR #36](https://github.com/chambaz/russet/pull/36).

## Run the checks

You only need Lean to work on the proofs. Install [Elan](https://lean-lang.org/install/)
and the repository's Rust toolchain, then run this command from the repository root:

```sh
bash proofs/check.sh
```

Elan reads `proofs/lean-toolchain`. The project uses the Lean standard library.
CI checks the downloaded toolchain against its SHA-256 digest. Update that digest
in `.github/workflows/lean.yml` when changing the pinned version.

## How verification works

The local command runs both parts of CI. The [Lean workflow](../.github/workflows/lean.yml)
runs `bash proofs/check.sh --lean-only`. The [Rust workflow](../.github/workflows/ci.yml)
runs the model comparisons in the package job. The checked-in [examples](../tests/fixtures/models.json)
connect the two checks.

| Check | What it establishes |
|---|---|
| Lean build | Every model is imported and its proofs check with warnings treated as errors. |
| Axiom audit | Theorems depend only on `propext`, `Classical.choice` and `Quot.sound`. Local axioms and placeholders such as `sorry` or `admit` fail the check. |
| Example generation | Executing the models reproduces the checked-in JSON. |
| Rust comparisons | A nonempty test suite compares real builds with the expected results. |
| Integration tests | Separate tests exercise runtime behavior such as failed writes and rollback. |

The audit counts all theorem declarations, including lemmas that Lean generates
when it compiles definitions. This is why the log reports more declarations
than the 19 theorems written in the source files.

## What the models cover

| Model | Guarantee and assumptions | Rust implementation and tests |
|---|---|---|
| [Headings](Russet/Headings.lean) | `ids_correct`: given normalized bases, distinct reserved IDs and valid cursors, the bounded search produces the same IDs as searching from zero. Generated IDs are unique and avoid reserved IDs. `start_valid` supplies the initial cursors. | [`unique_id`](../src/content/markdown.rs), [heading example](../tests/models.rs) |
| [Pagination](Russet/Pagination.lean) | For a positive page size, each entry belongs to one page. `flatten_slices` recovers the ordered input. An empty listing has one empty page. Model page numbers start at zero; URLs start at one. | [`page_count`](../src/config.rs), [`listing`](../src/provider/handlers.rs), [collection routes](../tests/integration/collections.rs) |
| [Paths](Russet/Paths.lean) | `insert` preserves compatibility when neither the new path nor an existing path prefixes the other. Inputs are already decoded and case-folded. | [`OutputPaths::insert` and its prefix tests](../src/plan.rs) |
| [Publishing](Russet/Publishing.lean) | `publish_perm`: for compatible paths, fixed bodies and successful writes, every permutation gives the same final file map. | [`PageWriter` and its worker tests](../src/publish.rs), [writer eligibility](../src/build.rs), [serial and concurrent builds](../tests/models.rs) |
| [Sitemap](Russet/Sitemap.lean) | `sitemap_step` preserves both limits for one insertion. The count must be valid, the count limit positive, and the row must fit in an empty part including XML overhead. | [`split_sitemap` and its row and size tests](../src/feed.rs) |
| [Visibility](Russet/Visibility.lean) | `public_index`: filtering drafts from an ordered preview snapshot gives the same public index as filtering before selection, for the same eligibility rule. | [Content snapshot](../src/content/mod.rs), [preview and production tests](../tests/integration/publishing.rs) |
| [Crawling](Russet/Crawling.lean) | `crawl_bounds`: each accepted discovery increments the count and parent depth once and stays within both limits. | [`render_pages`](../src/build.rs), [crawl limit tests](../tests/integration/links.rs) |

The models use natural numbers. They do not model integer overflow, Markdown
parsing, OS scheduling, filesystem errors or rollback. Keep Rust tests for those
behaviors.

## Change a model

Add proof modules under `Russet/` and import each one in `Russet.lean`.
Document assumptions and link the corresponding Rust tests above.

[Examples.lean](Examples.lean) computes heading IDs, page slices and file contents.
The [Rust tests](../tests/models.rs) read the checked-in JSON so that
`cargo test` works without Lean. If the expected behavior changes, regenerate
the examples, review the diff, then run the full check:

```sh
cd proofs
lake build
lake env lean --run Examples.lean > ../tests/fixtures/models.json
cd ..
git diff -- tests/fixtures/models.json
bash proofs/check.sh
```
