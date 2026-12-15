---
title: SEO and sitemaps
description: Give each page a title, description, canonical URL and social preview, then check the export.
---

## Set defaults

In the [starter](/docs/structure/), put an image at `public/sky.jpg`. Chain this call after `.route("/404.html")` in `src/lib.rs`:

```rust
.seo(russet::Seo::new()
    .title("Field notes")
    .title_separator(" · ")
    .description("A journal of the night sky.")
    .image("/sky.jpg")
    .image_alt("Orion above the horizon"))
```

Set `APP_URL` to the public address, including the mount path. The starter's `resources/views/base.html` already calls `{{ seo() }}` in the head. This emits the title, canonical URL, Open Graph and Twitter metadata, indexing instructions and applicable date and feed tags. Keep one call per document.

## Set page metadata

Give each post a distinct `title` and `description` in [front matter](/docs/collections/#front-matter). On a standalone MiniJinja page you can replace defaults in the head:

```jinja
{{ seo(title="Tonight’s sky", description="Find Orion from the city.") }}
```

An explicit title replaces the full title. For custom head markup, see [template variables](/docs/templates/#assets-and-social-metadata).

For a custom [Inertia handler](/docs/inertia/#register-the-routes), set the head in Rust before `inertia::render`. Use the full published URL. For the Moon page:

```rust
let root = laravel::config().app.url.trim_end_matches('/').to_owned();
laravel::head::merge(laravel::head::Head::new()
    .title("Moon")
    .description("A guide to the Moon.")
    .canonical_url(format!("{root}/moon/")));
```

With `serverHead: true`, Laravel supplies the head for both direct loads and Inertia visits. Check the title after following a link and again after refreshing.

## Check the sitemap

Run `cargo run -- russet:build` and inspect `_site/sitemap.xml`. It lists published pages, not redirects, downloads or `/404.html`. To publish a page without listing it, use `{{ seo(noindex=true) }}` in its head. Draft entries and draft-only listing pages stay out of the preview sitemap. `noindex` does not restrict access.

## Audit before release

Run `cargo run -- russet:check --seo` or the [SSR equivalent](/docs/inertia/#what-the-scripts-run). Russet checks sitemap-eligible HTML for missing titles, descriptions and canonicals, and for repeated titles and canonicals. A warning does not fail the command. See [validation](/docs/validation/) for machine-readable reports.
