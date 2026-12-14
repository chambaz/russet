---
title: Configuration
description: Every setting of Russet, with its default.
---

Change the settings in `with_config`, after you register `RussetServiceProvider`. All paths are relative to the base folder of the application.

```rust
config
    .section_mut::<RussetConfig>()
    .export_routes(true)
    .output_dir("_site");
```

## RussetConfig

| Method | Default | What it does |
|---|---|---|
| `export_routes(bool)` | `false` | Publishes every `GET` route and redirect route without parameters. |
| `route(path)` | | Publishes one path, such as `/about`. |
| `routes_from(pattern, values)` | | Publishes one path for each value, such as `/projects/{slug}`. |
| `route_provider(provider)` | | Publishes the paths that a provider returns. |
| `crawl(bool)` | `false` | Publishes each page that a published page links to. |
| `ignore_link(path)` | None | Skips an exact path during crawling and link checks. |
| `ignore_link_prefix(path)` | None | Skips a path prefix during crawling and link checks. |
| `render_concurrency(usize)` | 1 | Limits concurrent requests during export. |
| `search(Search)` | None | Adds a [search index](#search-documents). |
| `seo(Seo)` | Application and site data | Sets defaults for [social metadata](/docs/templates/#assets-and-social-metadata). |
| `collection(collection)` | | Adds a Markdown collection. |
| `output_dir(path)` | `_site` | The output folder. A build with drafts uses the same name with `-drafts`. |
| `asset_dir(path)` | `public` | Adds a folder whose files are copied to the output. |
| `syntax_highlighting(highlighting)` | None | Highlights fenced code blocks. |
| `smart_punctuation(bool)` | `false` | Writes typographic quotes, dashes and ellipses. |
| `fail_on_broken_links(bool)` | `true` | Makes `russet:build` fail on a broken link. |
| `serve_drafts(bool)` | `RUSSET_DRAFTS` | Shows drafts in the server. |
| `sitemap(bool)` | `true` | Generates `sitemap.xml`. Above 50,000 URLs or 50 MiB, this file indexes numbered parts (`sitemap-1.xml`, `sitemap-2.xml`, …). Reserve those names. |
| `timeout(Duration)` | 30 seconds | Limits each request. |
| `max_body(usize)` | 16 MiB | Limits response size in bytes. |
| `max_crawl_pages(usize)` | 10,000 | Limits newly discovered pages. |
| `max_crawl_depth(usize)` | 32 | Limits hops from planned pages. |
| `build_task(task)` | | Adds a build task. |

## Migrating existing applications
Use builders to configure `RussetConfig`. For example, use `.asset_dir("static")` to add assets and `.get_assets()` to inspect the list. Use `link_exemptions()` to read the exact paths and prefixes. These exemptions do not remove routes from `export_routes(true)`.

Replace direct assignments to `sitemap`, `timeout` and `max_body` with the methods above.
Replace the preview getters as follows:

| Previous | Current |
|---|---|
| `sitemap_enabled()` | `get_sitemap()` |
| `request_timeout()` | `get_timeout()` |
| `body_limit()` | `get_max_body()` |
| `crawl_page_limit()` | `get_max_crawl_pages()` |
| `crawl_depth_limit()` | `get_max_crawl_depth()` |

All limits must be positive. For the previous warning-only behaviour on builds,
set `fail_on_broken_links(false)`. The check command always fails on broken links.

## MarkdownCollection

| Method | Default | What it does |
|---|---|---|
| `new(name)` | | A collection with a name, such as `blog`. |
| `directory(path)` | `content/<name>` | The folder of the Markdown files. |
| `permalink(pattern)` | `/<name>/{slug}/` | The URL of an entry, with `{slug}` or `{path}`. |
| `template(view)` | `russet::post` | The view of an entry. |
| `index(path, view)` | None | A listing page. |
| `paginate(per_page)` | None | Splits the listing into pages. |
| `feed(feed)` | None | Adds an RSS or Atom feed. |
| `taxonomy(taxonomy)` | None | Adds a taxonomy, such as `tags`. |
| `front_matter::<T>()` | A map | The type of the extra front matter fields. |
| `raw_html(bool)` | `false` | Keeps raw HTML in Markdown. |

## Feed, Taxonomy and Highlighting

| Method | What it does |
|---|---|
| `Taxonomy::new(field)` | A taxonomy of a front matter field, at `/<field>/`. A plain name, such as `"tags"`, is the same. |
| `Taxonomy::path(path)` | The path of the list of terms, such as `/topics/`. It must end in `/`. |
| `Taxonomy::views(list, term)` | The views of the list of terms and of a term page. The defaults are `russet::taxonomy` and `russet::term`. |
| `Feed::rss(path)`, `Feed::atom(path)` | A feed at a path that ends in `.xml`. A plain path is an RSS feed. |
| `Feed::title(text)` | The title. The default is `APP_NAME`. |
| `Feed::description(text)` | The description. The default is the title. |
| `Feed::author(name)` | The author of an Atom feed. The default is `APP_NAME`. |
| `Feed::home(path)` | Overrides the collection landing path. |
| `Feed::limit(count)` | Sets the maximum number of dated entries. The default is 20. |
| `Highlighting::classes(light, dark)` | Generates `/giallo-light.css` and `/giallo-dark.css` for class-based markup. |
| `Highlighting::theme(name)` | One theme for all code. |
| `Highlighting::light_dark(light, dark)` | One theme for each color scheme. |

## Environment

| Variable | What it does |
|---|---|
| `APP_URL` | The public URL of the site. See [Links and URLs](/docs/links/#the-site-url). |
| `APP_DEBUG` | In the server, turns on content reload and live reload. |
| `RUSSET_DRAFTS` | In the server, shows drafts. |

## Concurrent rendering

Use `render_concurrency(4)` for handlers that wait on independent services. The default is 1. Requests share a snapshot and have separate view contexts. Results, errors and crawl discovery are consumed in plan order. Handlers can start before an earlier failure is known. Keep build handlers read-only and size the bound for available memory and upstream rate limits. This overlaps async waits without parallelizing CPU work.

## Search documents

Call `config.section_mut::<RussetConfig>().search(russet::Search::new("/search.json").collection("writing"))`. Repeat collection to select multiple collections, or omit it to include them all. Use a distinct JSON path. The index is generated through a route and subject to the response body limit.

Each document has a title, description, URL including the deployment prefix, collection, plain text content, headings and tags. Documents follow repository order. Add `search: false` to front matter to omit an entry. Drafts and future entries are excluded even in preview indexes. Use the JSON in your preferred client search library.

### Include application routes

Use a search provider to include pages from a catalog or another service. Add `async-trait = "0.1"` to your dependencies.

```rust
use russet::{Search, SearchDocument, SearchProvider};

struct Stars;

#[async_trait::async_trait]
impl SearchProvider for Stars {
    async fn documents(&self) -> laravel::Result<Vec<SearchDocument>> {
        let mut star = SearchDocument::new("stars", "/stars/32349", "Sirius");
        star.tags.push("Canis Major".into());
        star.content = "HIP 32349".into();
        Ok(vec![star])
    }
}

let index = Search::new("/search.json").provider(Stars);
```

Pass `index` to `config.section_mut::<RussetConfig>().search(index)`. The server and the build call each provider when they render the index. Use `laravel::resolve::<Catalog>().await?` to read an application service. Return only public documents, in a stable order. Russet appends them in registration order after the selected Markdown entries. Collection filters apply only to Markdown.

Supply application paths without a prefix, query or fragment. Russet validates the path, applies the usual trailing slash rules and adds the deployment prefix. A provider error fails the render. Search does not export routes or trigger crawling.

Builds and checks validate the URLs in the final search index against the staged files. Missing destinations follow the usual link exemptions and broken-link policy. Repeated URLs are allowed by default. Use `Search::new("/search.json").unique_urls(true)` to reject duplicates after prefix and trailing slash handling.
