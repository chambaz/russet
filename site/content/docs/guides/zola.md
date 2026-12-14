---
title: Move a Zola site to Russet
label: Zola migration
description: Keep your URLs and frontend while moving content and templates to Russet.
---

## Start alongside the existing site

Build the old site once. Save its sitemap, feed IDs, canonical URLs and screenshots outside the repository. Create a [starter](/docs/installation/) in a new folder. Zola writes generated HTML to `public/`. Russet treats that directory as input. Copy only the original `static/` files there.

| Zola | Russet |
|---|---|
| `content/writing/` | Same folder, registered as a collection |
| `writing/_index.md` | Keep editorial fields and move route settings to Rust |
| `templates/` | `resources/views/` |
| `static/` | `public/` |
| `public/` output | `_site/` |
| `base_url` | `APP_URL` |
| `config.extra` | `data/site.toml` via `data.site` |
| `zola build`, `zola check` | `cargo run -- russet:build`, `cargo run -- russet:check` |
| `zola serve` | `cargo run -- serve` with [local settings](/docs/development/) |

## Keep the writing archive

The portfolio at chambaz.tech has a separate homepage and two Atom URLs. Replace the starter's root listing with a route and configure the writing collection.

```rust
config.section_mut::<RussetConfig>().route("/").collection(
    MarkdownCollection::new("writing")
        .index("/writing/", "writing.section")
        .template("writing.page")
        .paginate(10)
        .feed(Feed::atom("/atom.xml").home("/"))
        .feed(Feed::atom("/writing/atom.xml")),
);
```

Register a matching GET handler for `/` that returns `view("home", ())`. Keep article slugs and dates. Replace Markdown links like `@/writing/hello/index.md` with `/writing/hello/`. Future dates stay unpublished until a build on or after that day.

## Translate Tera templates

Use `{% extends "base" %}` and `{% include "partials.header" %}`. Replace `load_data` with `data.portfolio.projects`, `get_section` with `section("writing")` and its posts with `entries("writing", limit=3)`. Use `{{ content }}` for rendered articles. Replace `get_url` for assets with `asset_url("css/site.css", fingerprint=true)`. Point Tailwind at the new view directory. See [templates](/docs/templates/).

## Check the cutover

Build production and then run `cargo run -- russet:build --drafts`. Check that drafts appear only under `_site-drafts/`. Compare the production sitemap, links and both feeds to the originals. Verify the 404 status, redirects, social metadata, CSS, keyboard navigation and themes on the target host. Preserve the old deployment for rollback.
