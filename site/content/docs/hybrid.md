---
title: Keep private routes live
label: Hybrid applications
description: Publish public recipes while a Laravel server handles the visitor's kitchen.
---

## Select what to publish

[Mise](https://mise.russet.site/) publishes its home page and recipe collection. A separate live route handles kitchen requests. In the [application builder](https://github.com/chambaz/russet-examples/blob/main/mise/src/lib.rs), the key settings are:

```rust
config.section_mut::<RussetConfig>()
    .inertia(true)
    .route("/")
    .route("/404.html")
    .ignore_link("/kitchen/")
    .collection(MarkdownCollection::new("recipes")
        .inertia("Recipe")
        .inertia_fields(["photo", "style", "minutes", "ingredients"]));
```

Use an explicit list of public routes. Leave automatic export and crawling off. Collections register their own targets. Keep private records outside public collections, assets, search providers and shared props.

`ignore_link` tells the checker and crawler that a destination is intentionally absent. It **does not** prevent export of a selected route or restrict access to it. Use `ignore_link_prefix("/api/")` for a whole subtree.

## Send requests to the right place

For a root-mounted site, configure the host to route `/kitchen` and its children to the live application before looking for a static file. Serve the rest from `_site/`. Alternatively, link to the full URL of a separate application.

Use an ordinary anchor to open the kitchen. A recipe ID and serving count can travel in the URL. Use a separate HTTP client for writes to `/kitchen/api`. The live application must check access on every private request. Never put private state in a URL or exported props.

## Verify the boundary

1. Run the [Inertia list command](/docs/inertia/#what-the-scripts-run). Check that only public targets appear.
2. Inspect `_site/` including the navigation JSON and search index. There should be no kitchen files or visitor data.
3. Serve the files alone. Recipes must still open and refresh. The kitchen needs the live service.
4. Test the combined host with a disposable account. Check that the link carries the selected recipe and that a signed-out visitor cannot read private records.

Mise's full kitchen example expects the domain root. The public export can also run under a prefix.
