---
title: Formal verification
description: See what Lean proves about pagination, heading IDs and file writes, and how Rust tests check the same examples.
---

Suppose you have five posts, newest first, and show two per page. Readers should see `[A, B]`, `[C, D]`, then `[E]`. Join the pages and you should get the original list in order, with no gaps or extra copies.

A test can check those five posts. A proof can show that the rule holds for **any list and any positive page size**. Lean checks mathematical models of selected publishing algorithms. You do not need Lean to build a site.

## What the proofs cover

The seven models contain 19 theorems written by contributors. The audit also counts helper lemmas that Lean generates, so its total is higher.

| Model | What the model establishes |
| --- | --- |
| Pagination | Each input position belongs to one page. Joining the pages restores the input. An empty listing has one empty page. The model counts from zero; public page numbers start at one. |
| Headings | Given normalized names, distinct reserved IDs and valid starting positions, generated IDs are unique and avoid reserved names. |
| Paths | Adding a decoded, case-folded path preserves compatibility if neither it nor an existing path is a prefix of the other. |
| Publishing | With compatible paths, fixed file contents and successful writes, every write order produces the same files. |
| Sitemap | Adding one row respects the count and size limits if the starting count is valid, the count limit is positive and the row fits in an empty part with its XML. |
| Visibility | For the same order and eligibility rule, filtering drafts out of the preview index gives the public index. |
| Crawling | Each accepted discovery increases the count and parent depth by one without exceeding either limit. |

## Why check an optimization?

When several headings have the same text, Russet remembers where to start looking for the next free suffix. This position is called a cursor. The heading proof shows that starting there gives the same IDs as searching from the beginning each time. It assumes that the parser has already supplied the right names and reserved IDs.

Similarly, two writers can finish in a different order from the one in which pages were rendered. The publishing proof explains why the order does not matter under its assumptions. It says nothing about a disk filling up halfway through a write.

## Run the checks

Install [Elan](https://lean-lang.org/install/) and the repository's Rust toolchain. From the Russet repository root, run:

```sh
bash proofs/check.sh
```

The [Lean workflow](https://github.com/chambaz/russet/actions/workflows/lean.yml) checks the proofs, audits their assumptions and regenerates [example results](https://github.com/chambaz/russet/blob/main/tests/fixtures/models.json). The [Rust tests](https://github.com/chambaz/russet/blob/main/tests/models.rs) compare real builds with those results for heading IDs, page slices and file contents.

These examples can reveal differences between Rust and the models. They cannot establish agreement for every input. Separate [integration tests](/docs/validation/) cover behavior such as write failures and rollback. The proofs do not cover Markdown parsing, machine integer overflow, operating system scheduling or the filesystem.

Jake Burden contributed the original seven models and 11 theorems in [PR #36](https://github.com/chambaz/russet/pull/36). The [proof guide](https://github.com/chambaz/russet/tree/main/proofs) links each model to its assumptions, Rust implementation and tests.
