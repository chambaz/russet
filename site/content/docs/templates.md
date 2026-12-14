---
title: Templates
description: The views of collection pages, their variables, and how handlers query content.
---

Russet renders collection pages with the MiniJinja views of your application. Pages from your own routes use your own handlers and views, as usual.

## Entry pages

The view of an entry is the `template` of the collection, or the `template` field of the entry. It receives:

| Variable | Value |
|---|---|
| `page` | The entry: `slug`, `title`, `description`, `permalink`, `date`, `updated`, `draft`, `tags`, `terms`, `data`, `toc`, `word_count` and `reading_time`. |
| `content` | The HTML of the body. |
| `collection` | The name of the collection. |
| `site` | `url`, the origin of `APP_URL`; `base_path`, the deployment path with a trailing slash; and `name`, from `APP_NAME`. |

```html title="resources/views/blog/post.html"
{% extends "layouts.base" %}
{% block content %}
<article>
  <h1>{{ page.title }}</h1>
  {% if page.date %}<time datetime="{{ page.date }}">{{ page.date | date("%d %B %Y") }}</time>{% endif %}
  {{ content }}
</article>
{% endblock %}
```

`page.permalink` is the path of the page in the application, such as `/blog/hello-world/`. Write links with it; the build adds the deployment prefix. See [Links and URLs](/docs/links/).

For JavaScript, put `<html data-base-path="{{ site.base_path }}">` in the shared layout. The value is `/` at the domain root or `/nyc/` for `APP_URL=https://example.org/nyc`. Build browser URLs from that value. Do not add it to `href` or `src` values that Russet rewrites.

```js
const base = new URL(document.documentElement.dataset.basePath, location.origin);
const response = await fetch(new URL("search.json", base));
```

## Listing pages

The view of a listing receives `posts`, the entries of the page, and `pagination`, `collection` and `site`:

```html title="resources/views/blog/index.html"
{% for post in posts %}
  <a href="{{ post.permalink }}">{{ post.title }}</a>
{% endfor %}
{% if pagination.next %}<a href="{{ pagination.next }}">Older posts</a>{% endif %}
```

`pagination` has `page`, `pages`, `per_page`, `total`, and the paths `previous` and `next`.

## Taxonomy pages

The view of the list of terms receives `terms`, `taxonomy`, `collection` and `site`. Each term has `name`, `slug`, `permalink` and `count`, the number of entries with the term:

```html title="resources/views/blog/topics.html"
{% for term in terms %}
  <a href="{{ term.permalink }}">{{ term.name }}</a> ({{ term.count }})
{% endfor %}
```

Each entry has its terms in `page.terms`, by taxonomy, with the same `name`, `slug` and `permalink`. Link the tags of a post to their pages:

```html
{% for tag in page.terms.tags %}
  <a href="{{ tag.permalink }}">{{ tag.name }}</a>
{% endfor %}
```

The view of a term page receives `term`, `posts`, `pagination`, `taxonomy`, `collection` and `site`, as a listing page does:

```html title="resources/views/blog/topic.html"
<h1>{{ term.name }}</h1>
{% for post in posts %}
  <a href="{{ post.permalink }}">{{ post.title }}</a>
{% endfor %}
```

## Default views

Without your own views, the collection uses `russet::post` and `russet::collection`, and a taxonomy uses `russet::taxonomy` and `russet::term`. These are plain pages without styles. To change one, add your own view at `resources/views/vendor/russet/post.html`, or set `.template()` and `.index()` to your own views.

## Variables in a view

A view fails if it uses a variable that it did not receive. In a layout that collection pages and your own pages share, test the variable first:

```html
{% if page is defined %}<title>{{ page.title }}</title>{% endif %}
```

## Query content in a handler

The content repository has every entry of every collection. Inject it into a handler:

```rust
use laravel::{container::Inject, prelude::*, view::View};
use russet::ContentRepository;

pub async fn home(content: Inject<ContentRepository>) -> View {
    let posts: Vec<_> = content.entries("blog").into_iter().take(3).collect();
    view("home", data! { posts })
}
```

| Method | Returns |
|---|---|
| `entries(collection)` | The entries of a collection, newest first. |
| `find(collection, slug)` | One entry. |
| `tagged(collection, tag)` | The entries with a tag, newest first. |
| `terms(collection, taxonomy)` | The terms of a taxonomy, sorted by name, such as for a tag cloud. |
| `term_entries(collection, taxonomy, slug)` | The entries with a term, newest first. |
| `all()` | The entries of all collections. |
| `collections()` | The names of the collections. |

The snapshot indexes slugs, tags, terms and files once. Listings read only the requested page from the ordered index. During a build, every request receives the same content, with drafts if the build includes them. In the server, the content reloads when a file changes in debug mode. See [Development](/docs/development/).

`entry.markdown` is the Markdown source of the body, for example to publish each page as Markdown for AI agents.

## Site data and queries

Put TOML, JSON or YAML under `data/`. The filename without its extension is the key. Read `data/team/lead.toml` as `{{ data.team.lead }}`. Two files with the same key, such as `nav.yml` and `nav.json`, fail the build. Russet parses the files once per build and refreshes them in debug mode.

Place optional Markdown with a front matter title in `content/blog/_index.md`. This describes the listing and stays out of posts and feeds. On the listing, use `{% if section %}{{ section.title }}{{ section.content | safe }}{% endif %}`. The rendered body uses the collection's Markdown policy. Extra fields live under `section.data`.

All request views receive `site` and `current`. Read `current.kind` (route, error for /404.html, entry, collection, taxonomy or term), `path`, `url`, `title` and `description` on that object. Ordinary routes default to the application name.

In a shared layout, use `{% if current.collection == "guides" %}`. The field is `none` outside a collection. `current.page_number` is the one-based page number for collection and term listings, and `none` elsewhere. Both fields are always available, even with strict variables.

`current.url`, `seo.canonical` and local `seo.image` values are application URLs. Use them in HTML attributes. The build adds the [deployment prefix](/docs/links/#the-site-url) there, not in plain text or JSON.

The server loads content when a handler or view first needs it. A route that uses only `current` can run even if a post is invalid. Builds always read and validate the full snapshot.

Query the same draft-filtered snapshot as the Rust handlers.

```jinja
{% for post in entries("blog", limit=3) %}
  <a href="{{ post.permalink }}">{{ post.title }}</a>
{% endfor %}
```

Use `entry("blog", "hello")`, `section("blog")` and `terms("blog", "tags")` on ordinary pages. Missing entries and sections return none. Use `get_section("blog")` where the listing variable shadows the function.
Use `tagged("blog", "Rust")` to select tagged entries. Set `title` and `description` in `data/site.toml` to populate `site.title` and `site.description`.

## Assets and social metadata

Use `{{ asset_url("css/site.css", fingerprint=true) }}` in an attribute for a content-based query string. Pass a filename relative to an asset directory. The build caches each SHA-256 digest and applies the deployment prefix. Omit the flag for a plain path.

Configure `config.section_mut::<RussetConfig>().seo(russet::Seo::new().title("Notes").description("Field notes").image("/cover.jpg").image_alt("Mountains"))`. Use `{{ seo() }}` once in the head for canonical, Open Graph, Twitter, date, indexing and feed tags. Override individual values with `{{ seo(title="Home", description="Welcome") }}`. For custom markup read `seo.title`, `seo.description`, `seo.canonical` and `seo.image`. Draft and 404 pages receive noindex when using the helper.

After the first page, default listing titles include the page number, such as `Journal - Page 2 - Notes`. An explicit `title` replaces the whole title. Use `{{ seo(noindex=true) }}` in a custom fallback view or another page that search engines should skip. This omits the canonical and Open Graph URL and excludes the page from the sitemap. Russet recognizes `/404.html` automatically. For other paths the template renders before the HTTP status is known.

Draft entries and extra collection listing pages created by drafts are absent from the preview sitemap even without `seo()`. With the helper, these pages also receive `noindex`. `noindex=false` cannot override these rules or the rule for `/404.html`.

Set `Highlighting::classes("github-light", "github-dark")` to emit class-based code. Link `/giallo-light.css` and `/giallo-dark.css` with matching prefers-color-scheme media queries, or toggle their media attributes in your theme switcher. These paths are reserved when class mode is active.

## Image variants

Enable the optional `images` Cargo feature on the Russet dependency. It adds PNG, JPEG and WebP decoding and encoding.

```jinja
{% set cover = resize_image(path="cover.png", width=640, height=360, mode="crop", format="webp") %}
<img src="{{ cover.url }}" width="{{ cover.width }}" height="{{ cover.height }}" alt="The valley at dawn">
```

Relative paths use the current page bundle. In a listing, pass the entry that owns the file:

```html
{% for post in posts %}
  {% set thumb = resize_image(entry=post, path=post.data.cover, width=540, format="jpeg", quality=82) %}
  <img src="{{ thumb.url }}" width="{{ thumb.width }}" height="{{ thumb.height }}" alt="{{ post.title }}">
{% endfor %}
```

Use a leading slash for shared assets, such as `/photos/sky.jpg`. Unlike RC1, a missing relative image fails the render even if a public file has the same name.

Supply a width from 1 to 8192. Without a height the aspect ratio determines it. With both dimensions, fit preserves the entire image inside the box and crop fills it from the center. PNG and the default WebP are lossless. A small WebP can be larger than the original JPEG. For photographs, try JPEG and compare file sizes. Only JPEG accepts `quality=1` through `quality=100` and defaults to 85.

The cache lives in `target/russet-images`. Source bytes and options determine each variant's name. Only variants requested during the build appear under `/_russet/images/`. Originals remain public like other assets. In development, render the page before requesting a generated image.
