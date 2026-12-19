---
title: Markdown collections
label: Collections
description: Publish a folder of Markdown files as pages, with listings, feeds and typed front matter.
---

A collection is a folder of Markdown files that Russet publishes as pages. It registers a route for each page, so the pages work with `laravel serve` and in a build.

After registration, use [Creating content](/docs/creating-content/) to generate drafts and bundles, or write Markdown files directly as shown below.

```rust
use russet::{Feed, MarkdownCollection};

config.section_mut::<RussetConfig>().collection(
    MarkdownCollection::new("blog")
        .directory("content/blog")       // the default is content/<name>
        .permalink("/blog/{slug}/")      // the default is /<name>/{slug}/
        .template("blog.post")           // the default is russet::post
        .index("/blog/", "blog.index")   // a listing page with the view blog.index
        .paginate(10)                    // 10 entries on each listing page
        .feed(Feed::atom("/blog/atom.xml").title("My blog")),
);
```

## Files

Each file starts with TOML (`+++`) or YAML (`---`) front matter:

```markdown title="content/blog/hello-world.md"
+++
title = "Hello, world"
description = "The first post."
date = 2026-12-10
tags = ["rust"]
+++

The body is **Markdown**.
```

Use `_index.md` at the collection root for a [listing introduction](/docs/templates/#site-data-and-queries). Russet skips nested `_index.md` files and hidden files and folders such as `.obsidian/`. Two files with the same slug fail the build.

## URLs

With `{slug}` in the permalink, the slug is the file name: `hello-world.md` is `/blog/hello-world/`. Folders organize the files, but do not change the URL. Set `slug` in the front matter to change it.

With `{path}`, the URL follows the folders, which suits documentation:

```rust
MarkdownCollection::new("docs").permalink("/docs/{path}/")
// content/docs/guides/install.md  ->  /docs/guides/install/
```

`{path}` must be the last segment of the permalink. An `index.md` at the root of the collection is the page at `/docs/`.

## Page bundles

A file named `index.md` is a page bundle. Its slug is the name of its folder, and the other files in the folder are published next to the page:

```text
content/blog/my-trip/
├── index.md       ->  /blog/my-trip/
└── map.png        ->  /blog/my-trip/map.png
```

In `index.md`, refer to the file by its name: `![The route](map.png)`. A file name can have spaces and other characters, such as `My Photo@2x.png`, and it needs no extension, such as `Makefile`. The root `index.md` of a `{path}` collection is a page bundle too.

A build copies bundle files as they are, so a large file, such as a video, has no size limit. Nested folders are copied recursively. Hidden files are skipped and a nested bundle owns its own files. Keep shared files in `public/`.

## Front matter

Russet reads these fields:

| Field | Type | Use |
|---|---|---|
| `title` | string | Required. |
| `description` | string | Listings, feeds and the meta description. |
| `date` | date, such as `2026-12-10` | Sort order, feeds and the sitemap. A date-time is also accepted. |
| `updated` | date | The sitemap and Atom feeds. |
| `slug` | string | The URL segment, or the path for `{path}`. |
| `aliases` | list of strings | Old paths that redirect to the entry in a static export. |
| `draft` | boolean | Leaves the entry out of a build. |
| `search` | boolean | Set to `false` to leave the entry out of the search index. |
| `tags` | string or list of strings | `ContentRepository::tagged`. Templates always receive a list. |
| `template` | string | The view for this entry. |

All other fields are the data of the entry. By default, the data is a map. To check it at build time, give the collection a type:

```rust
#[derive(serde::Deserialize, serde::Serialize)]
struct Post {
    author: String,
    #[serde(default)]
    featured: bool,
}

MarkdownCollection::new("blog").front_matter::<Post>()
```

A file that does not match `Post` fails the build, with the file name and the field. In a handler, read the value with `entry.data::<Post>()`. In a view, use `page.data.author`.

## Redirect old URLs

When you move a page, list its old application paths in the new entry:

```yaml
---
title: Getting started
aliases:
  - /quickstart/
  - /docs/intro.html
---
```

In TOML, use `aliases = ["/quickstart/", "/docs/intro.html"]`. Omit the deployment prefix. Use paths that start with `/` and produce HTML, without a query or fragment. The build rejects conflicts with other outputs, including another alias, and reserves `/404.html`.

Each alias produces a [redirect page](/docs/routes/#what-a-route-can-return) that points directly to the entry. Its script preserves the visitor's query and fragment. Aliases do not create Laravel routes. Test them with `russet:serve` after a build. They follow the entry's draft visibility and do not create extra search results, feed entries or sitemap URLs.

**Upgrading or migrating from Zola:** Russet now reads existing `aliases` values as redirects instead of custom data. Review those paths before publishing. Run `russet:list` to see the generated redirects. Rename the field if you want to keep it as custom data. A listing introduction (`_index.md`) cannot declare aliases.

## Drafts

An entry with `draft = true`, or with a date in the future, is not published. It is left out of listings, feeds and the sitemap. `russet:build --drafts` includes drafts, and writes to `_site-drafts/`. While you work, `RUSSET_DRAFTS=true` shows them in the server. See [Development](/docs/development/#drafts).

Russet takes the calendar date from a date-time and compares it with the
build machine’s local date. A time later today counts as today. Schedule
another build to make future posts appear when the date changes.

## Listings

`.index(path, view)` adds a listing page. Its view receives the entries, newest first. Entries without a date come last.

With `.paginate(10)`, each listing page has 10 entries. Page 1 is the listing, such as `/blog/`. Page 2 is `/blog/page/2/`, and `/blog/page/1/` redirects to `/blog/`. See [Templates](/docs/templates/#listing-pages) for the variables.

## Taxonomies

A taxonomy groups the entries by the values of a front matter field, such as `tags`. It publishes a list of the terms, and one page for each term:

```rust
MarkdownCollection::new("blog")
    .index("/blog/", "blog.index")
    .paginate(10)
    .taxonomy("tags")
```

| Page | Path | View |
|---|---|---|
| The list of terms | `/tags/` | `russet::taxonomy` |
| The entries with a term, newest first | `/tags/rust/` | `russet::term` |

Use a string for one term, such as `level = "Beginner"`, or a list of strings, such as `tags = ["Rust", "Laravel Rust"]`. Custom fields keep their original type in `page.data`. For typed front matter, use `String` for a single value or `Vec<String>` for a list. Set the path and the views with `Taxonomy`:

```rust
use russet::Taxonomy;

MarkdownCollection::new("blog")
    .taxonomy("tags")
    .taxonomy(Taxonomy::new("categories").path("/topics/").views("blog.topics", "blog.topic"))
```

The URL of a term is its name in lowercase, with `-` for spaces: `Laravel Rust` is `/tags/laravel-rust/`. Two spellings with the same URL, such as `Rust` and `rust`, fail the build; use one spelling. A term that cannot be a file name, such as `CI/CD` or `*nix`, fails the build; rename it.

Term pages have pages of the size that `.paginate()` sets: page 2 of `rust` is `/tags/rust/page/2/`. Even in previews, only published entries contribute to taxonomy pages, counts and links. Drafts and future entries retain their raw `page.tags` and custom data, but each list in `page.terms` is empty. See [Templates](/docs/templates/#taxonomy-pages) for the variables.

## React views

With [Inertia enabled](/docs/inertia/), use `.inertia("Post")` for entries and
`.index_inertia("/blog/", "Blog")` for the listing. The post receives
`page` and rendered `content`. Choose public front matter fields with
`.inertia_fields(["by", "minutes"])`. Each selected field includes all its
nested values in the public HTML and JSON.

To keep most entries in MiniJinja, use `.template("record").inertia_template("Plate")`.
Only entries with `template: Plate` use that React component. See [Markdown and mixed pages](/docs/inertia-pages/) for a working example.

## Feeds

`.feed("/rss.xml")` adds an RSS 2.0 feed. `.feed(Feed::atom("/atom.xml"))` adds an Atom feed. Call `.feed()` again for more feeds of the same entries, such as a feed for the site and one for the section.

A feed has the 20 newest entries with a date, and their full content. Links in the content are absolute. Set the title with `.title()` and the description with `.description()`; the default title is `APP_NAME`. The `id` of an Atom feed is its URL, and its author is `APP_NAME`, or the value of `.author()`.
