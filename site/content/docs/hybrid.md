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

## Load a live fragment

For a private region in public HTML, use the MiniJinja helper:

```html
<section aria-live="polite">
  {{ live_fragment("/account/list", "Saved posts are unavailable.") }}
</section>
```

The fallback is escaped text. Set `data-base-path="{{ site.base_path }}"`
on `<html>`. Serve `russet::fragments::LOADER` as `/fragments.js` with
`Content-Type: text/javascript`. Export it and your entry module:

```js
import { mountFragments } from './fragments.js'

let task = mountFragments()
window.addEventListener('pagehide', () => task.abort())
window.addEventListener('pageshow', event => {
  if (event.persisted) task = mountFragments()
})
```

Keep `/account/list` live. Authenticate each GET and send only trusted,
escaped HTML with status 200, `Content-Type: text/html; charset=utf-8`,
`X-Russet-Fragment: 1` and `Cache-Control: private, no-store`. The loader
sends same-origin cookies. It does not sanitize HTML. Redirects, errors,
timeouts over ten seconds and responses over 256 KiB leave the fallback.
Call `task.abort()` before unmounting or changing sessions. Mount again
when the page returns, including after browser history restoration.

## Verify the boundary

1. Run the [Inertia list command](/docs/inertia/#what-the-scripts-run). Check that only public targets appear.
2. Inspect `_site/` including the navigation JSON and search index. There should be no kitchen files or visitor data.
3. Serve the files alone. Recipes must still open and refresh. The kitchen needs the live service.
4. Test the combined host with a disposable account. Check that the link carries the selected recipe and that a signed-out visitor cannot read private records.

Mise's full kitchen example expects the domain root. The public export can also run under a prefix.
