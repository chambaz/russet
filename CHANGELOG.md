# Changelog

## Unreleased

- On Linux, configure `RussetConfig::revalidation` and use `russet:revalidate` to refresh an independent public route. `BuildService::impact` previews the work and `BuildService::revalidate` publishes it. Builds now lock the output before content discovery.

## 0.3.0

### Upgrade from 0.2

Update `russet` to `0.3.0`. For Inertia sites, also run `npm install --save-exact russet-inertia@0.3.0`. Rebuild the site and run `russet:check` before publishing.

- **Breaking:** Russet no longer bundles Giallo. Remove the `highlighting` Cargo feature, `Highlighting` imports, `syntax_highlighting` and `get_highlighting` calls, and links to `/giallo-light.css` and `/giallo-dark.css`. Code fences keep their escaped text, `language-*` classes, keyboard focus and captions. Style them in your application or run a highlighter after export. Sites that already use plain code blocks need no changes.
- **Migration:** Existing `aliases` lists, including those from Zola, now generate redirect pages. Invalid paths and output collisions fail the build. Check old URLs before upgrading, or rename the field to keep it as custom data.
- Relative Markdown links to a unique visible `.md` source now use its published permalink. To link to a download with the same name, use a path starting with `/`.

### Collections and authoring

- Link to a post with `[Guide](guide.md#install)`. Russet follows slug changes and preserves queries and fragments.
- Set `aliases: ["/old-guide/"]` in an entry's front matter to publish a static redirect. `russet:make` checks for conflicts with other entries and aliases in the collection.
- Find entries with `ContentRepository::by_path` and `by_permalink`. Navigate in collection order with `previous` and `next`, also available as `page.previous` and `page.next` in MiniJinja and Inertia entry pages.
- Install the Russet agent skill with `npx skills add chambaz/russet`.

### Fixes

- Search preserves word and punctuation boundaries across inline Markdown. Thanks to Mark Mayo for [#49](https://github.com/chambaz/russet/pull/49).
- Link checks, sitemap generation and SEO checks now ignore IDs and document metadata inside inert templates. Thanks to Mark Mayo for [#50](https://github.com/chambaz/russet/pull/50).

## 0.2.0

- Create a Markdown draft with `cargo run -- russet:make posts "Second light"`. Use `--bundle` for a page with assets or `--publish` to include it in the next build. Collection stubs in `resources/stubs/russet/` can supply required typed fields.
- Eligible concurrent builds overlap rendering with bounded background writes. Compared with `4b1972e`, four-worker builds took [30–34% less time on Apple Silicon](https://github.com/chambaz/russet/pull/36) (`78b0f1b`, 100, 1,000 and 4,096 entries) and [28–29% less time on Linux](https://github.com/chambaz/russet/pull/45) (`1f95fa7`, 1,000 and 4,096 entries). Results vary by workload and filesystem. Small, serial, Inertia and custom-task builds may see little change. The 15,000 repeated headings benchmark measures a suffix search stress case.
- Inspect writer counts and fallback reasons with `--timings`, list targets with `russet:list --json` and read structured failures in CI. Broken links can suggest one nearby page or heading without editing the source.
- `russet:build` no longer prints “Building static site...” and splits its success summary across two lines. `russet:check` now includes elapsed time. Use `--json` instead of parsing terminal messages in scripts.
- Markdown now reserves explicit heading IDs even when a class or space comes first, as in `{.note #intro}` or `{ #intro}`. Generated IDs skip reserved names. Duplicate explicit IDs in one document now fail the build in these cases.
- Relative links now use the first HTML `<base href>` outside template content. Later base elements no longer override it.
- `russet new reader --inertia` creates a React and Inertia site with a shared layout, a Markdown post and a static export script. `russet new notes` still needs only Cargo.
- Lean checks 19 authored theorems across seven mathematical models. Rust tests compare real builds with selected examples. Thanks to Jake Burden for the original models and publishing optimizations.

### Upgrade from 0.1

Keep your project. Change the Cargo dependency to `=0.2.0` and preserve your features. Cargo does not select 0.2 for a 0.1 constraint. Run `cargo check` to update `Cargo.lock`. For React, run `npm install --save-exact russet-inertia@0.2.0`. Commit both updated lockfiles where applicable. Use Rust 1.99 or later, Laravel Rust 0.3.0 and, for React, Node 24 and Inertia 3.8.

Run `cargo run --locked -- russet:check --seo` (with the SSR wrapper for Inertia). Fix duplicate IDs, review links to generated anchors and check relative links in documents with multiple base elements. Rebuild HTML and browser assets together.

## 0.1.0

- Publish `russet` and `russet-inertia` under the same version. Use Laravel Rust 0.3.0 and Rust 1.99 or later. React sites use Inertia 3.8 and Node 24 at build time.
- Export Laravel routes and Markdown collections with Cargo. Add React and Inertia to selected pages without running a server in production.
- When upgrading from `russet-inertia` versions before 0.1.0-rc.4, replace `http: staticClient()` with `...staticOptions()` in `createInertiaApp` to preserve query strings on initial visits and reloads.
- Follow the new portfolio, catalog and React tutorials at [russet.site](https://www.russet.site/docs/).

## 0.1.0-rc.7

- Pair with `russet-inertia` `0.1.0-rc.3`. Full GET visits outside the static mount open as documents.
- Set `template` and `inertia_template` in either order. Use different names for the view and component.
- Resolve Markdown files during build tasks and route discovery even before a file plan exists.
- Keep feeds and dedicated bundle downloads outside the web middleware group.
- Document how the exporter sets `ASSET_URL`. Retire the RC4 compatibility probe.

## 0.1.0-rc.6

- Pair this release with `russet-inertia` `0.1.0-rc.2`. A failed prefetch now falls back to a document visit when you follow the link, including while the request is still in flight.
- Markdown links to extensionless public files and bundle files keep their file URLs in Inertia pages.
- A collection that uses `inertia_template` accepts the configured MiniJinja view as an explicit front matter template.
- Empty links and form actions no longer cause a false deployment prefix error.

## 0.1.0-rc.5

- The optional `inertia` feature exports server-rendered HTML and navigation JSON for public routes and Markdown collections. The React portfolio shows how to mix Inertia and MiniJinja. Existing Cargo-only builds need no changes.
- Use `russet-inertia` `0.1.0-rc.1` with Inertia 3.8 and React 19. Node runs at build time. Deploy HTML, `_russet/inertia/` and assets together.
- `russet:serve` keeps the deployment prefix and query string when it redirects a directory URL to its trailing-slash form.

## 0.1.0-rc.4

- A template error in a collection view now fails the build with the view name, the content file and the cause. Before, the build reported only `HTTP 500`.
- The application now fails at boot if the Russet configuration or `APP_URL` is not valid.
- A repeated `id` attribute on a page no longer fails the build. Links to that id are valid.
- Console commands and handlers return `BuildError` to the framework with its type, so `errors.report(|e: &BuildError| ..)` can match it.
- The starter and the examples now have a library named `app`, so the `laravel` CLI finds them. In a site from an earlier starter, move the builder from `src/main.rs` to a `configure` function in `src/lib.rs`, and add `[lib] name = "app"` and `path = "src/lib.rs"` to `Cargo.toml`.

Russet now splits sitemaps above 50,000 URLs or 50 MiB of uncompressed XML. Keep submitting `sitemap.xml`. On large sites it becomes an index that links to `sitemap-1.xml`, `sitemap-2.xml` and so on. Reserve those names when you enable the sitemap. No code change is required.

## 0.1.0-rc.3

### Migration from RC2

- Build tasks now run in a Laravel scope. Run `cargo add async-trait` if needed. Add `#[async_trait::async_trait]` to each `impl BuildTask` and change `fn run` to `async fn run`. Use `laravel::resolve::<T>().await?` in tasks and providers.
- The link checker now checks search results against staged files. Export each destination or exempt server-only paths. Use `Search::unique_urls(true)` to reject repeated result URLs.

### Additions

- Tasks that never change HTML can return `false` from `modifies_html` to avoid redundant HTML scans.
- Shared layouts can use `site.base_path` for browser URLs.
- `russet:check --seo` reports missing and duplicate metadata. `russet:build` and `russet:check` support `--timings` and `--json`.

## 0.1.0-rc.2

### Migration from RC1

- Use a leading slash for images in public asset directories. Relative paths now require a matching bundle file. In a listing, pass `entry=post` to `resize_image` to select the bundle.
- Drafts and future entries no longer create taxonomy links or term pages in previews. Their original tags and custom metadata remain available.
- The CLI now reports targets by type instead of calling every output a page.

### Additions

- Add route results to the Markdown search index with `Search::provider`, `SearchProvider` and `SearchDocument`.
- Use one string or a list of strings for taxonomy terms.
- Read `current.collection` and `current.page_number` in shared layouts. Default SEO titles distinguish later pages of a listing. Use `seo(noindex=true)` for custom error views.

## 0.1.0-rc.1

### Examples
- Added documentation and publication applications alongside the personal site.

### Breaking changes
- Use RussetConfig builders and get_ accessors. The development endpoint is now `/_russet/version`.
- Reject nonportable output names and duplicate explicit IDs. Empty Atom feeds use the Unix epoch.
- Nested page bundle files are now public. Review existing subdirectories before deploying.
- Use ignore_link and ignore_link_prefix for server routes. Inline CSS and meta refresh now receive deployment prefixes.

- Builds fail on broken internal links by default. Use `fail_on_broken_links(false)` to publish with warnings.
- Replace direct writes to `sitemap`, `timeout` and `max_body` with builder methods of the same names. Use `get_sitemap()`, `get_timeout()`, `get_max_body()`, `get_max_crawl_pages()` and `get_max_crawl_depth()` instead of the preview aliases.
- Write application URLs without the deployment prefix, including `current.url` and SEO attributes. Use published URLs in copied HTML and build tasks.
- Change `noindex` before sitemap generation. Validation now checks copied HTML and rejects redirect cycles.
- The crawler allows 10,000 additional pages and 32 hops by default. Adjust with `max_crawl_pages` and `max_crawl_depth`.
- Managed pages must come from their configured handlers. Remove competing routes and preserve response extensions in middleware.

### Fixes

- Bundle files are copied from their source in a build. A file larger than `max_body`, such as a video, no longer fails the build, and is not held in memory.
- Hidden files and folders in a collection directory, such as `.obsidian/`, are not read as content. A file that starts with a byte order mark is read.
- Links in `imagesrcset`, `<object data>`, `formaction` and SVG `xlink:href` get the deployment prefix and are checked.
- Check headings across query-only and explicit index links, resolve article links in feeds, and rewrite mixed responsive image candidates.
- Link adjacent pages in the default archive. Check final staged HTML when using build tasks.
- Correct singular command summaries and handle empty broken-link reports.

### Additions
- Generate selected collection search documents and cache image variants with the optional images feature.
- Scaffold a standalone application with russet new and use the new migration and hosting guides.
- Overlap independent asynchronous handlers with render_concurrency. Sequential rendering remains the default.
- Fingerprint assets, generate SEO tags, configure feed home and limit, and optionally publish Giallo theme stylesheets.
- Request views now receive data, site and current. Collection listings can render _index.md. Query entries and taxonomies directly in MiniJinja.

- Every public item has documentation, and the crate warns on a missing one.
- The build lock uses the standard library. The `fs2` dependency is removed.
- Build stage timings, ordered content indexes, shared development version polling and a repeatable publishing benchmark.
- A portfolio tutorial, troubleshooting guide and expanded personal site.

### Earlier preview changes

- The crate is named `russet`. The configuration is `RussetConfig`, the service provider is `RussetServiceProvider`, and the default views are `russet::post` and `russet::collection`, which an application overrides in `resources/views/vendor/russet/`. Its commands are `russet:build`, `russet:check`, `russet:list` and `russet:serve`, and `RUSSET_DRAFTS=true` shows drafts in the server. The output manifest is `.russet-manifest.json`; delete an output folder made before the rename once, because a build does not replace a folder without a manifest.
- Native Laravel Rust service provider and commands.
- In-process application route publishing, Markdown collections, static assets, RSS and sitemap.
- Staged output, collision validation, build extensions and static preview.
- Export of non-HTML routes, redirect pages and `/404.html`.
- Link rewriting for the deployment prefix and trailing slashes, a broken link report, and opt-in crawling.
- `russet:check` renders every page without a change to the output.
- Typed front matter: `MarkdownCollection::front_matter::<T>()` and `ContentEntry::data::<T>()`. `ContentEntry::metadata` is replaced by `data`.
- Page bundles: `index.md` takes its slug from its directory, and its other files are published next to it.
- Heading ids, `page.toc`, `page.word_count` and `page.reading_time`.
- Syntax highlighting with `RussetConfig::syntax_highlighting`.
- Pagination with `MarkdownCollection::paginate`.
- Taxonomies with `MarkdownCollection::taxonomy`: a list of the terms of a front matter field, such as `/tags/`, and a page for each term, such as `/tags/rust/`, with pagination. `ContentRepository::terms` and `term_entries` query them.
- Atom feeds, feed titles and descriptions, and the full content in feed items. Feeds are routes, so they also work without a build.
- The template filter `markdown`.
- `RussetConfig::smart_punctuation`.
- In debug mode, the server reads changed content again and reloads open pages when a file changes. `RUSSET_DRAFTS=true` shows drafts in the server.
- Relative links resolve from the published URL of a page, such as `/blog/post/`.
- The build summary uses the singular form for one page, collection or asset.
- URL paths can have the characters that RFC 3986 allows in a path, such as `@` in `/@adam`, except `:` and `*`. With `export_routes(true)`, a route that cannot be published fails the build; it is no longer left out.
- The root `index.md` of a `{path}` collection publishes its bundle files. A draft root `index.md` is left out with `export_routes(true)`.
- Files without an extension, such as `Makefile` in a page bundle or `LICENSE` in `public/`, stay files in bundles, crawls and feeds.
- A relative `<base href>` resolves from the page once.
- `Feed::author` sets the author of an Atom feed. The default is `APP_NAME`, not the feed title.
- Dates are `jiff::civil::Date`, not `chrono::NaiveDate`: `ContentEntry::date` and `ContentEntry::updated` change type. chrono is unmaintained (RUSTSEC-2026-0543).
- YAML front matter is read with serde-saphyr, a parser in safe Rust, instead of serde_yaml_ng, whose libyaml port is unmaintained (RUSTSEC-2024-0449). It follows YAML 1.2: `yes` and `no` are strings.
- `{path}` permalinks: the URL of an entry follows its directories, such as `/docs/cli/install/`.
- Code blocks have `tabindex="0"`, so a keyboard can scroll them. Code fence titles, GitHub alerts, GitHub-style heading ids, and `ContentEntry::markdown`.
- The broken link report includes links to fragments that a page does not have.
- Heading attributes other than the id and classes are dropped, so Markdown cannot add attributes such as `onclick`.
- Links resolve as a browser resolves them: links to files without an extension, such as `/LICENSE`, keep their path; `<base href>` is followed; a relative redirect resolves from the requested URL; percent-encoded paths are checked.
- Bundle files can have any safe name, such as `My Photo@2x.png`. Markdown keeps links such as `tel:` and `sms:`, and `data:image/` images.
- A `{path}` collection can have an `index.md` at its root. Front matter dates can be date-times.
- `site.url` in collection views is the origin, without the deployment prefix.
- The build lock is in the temporary directory of the system, not in the project.
- `russet:check` fails on broken links.
- `BuildContext` has `base`, the base directory of the application, and `publishing`, which is false in `russet:check` and `russet:list`. `fail_on_broken_links(true)` makes `russet:build` fail too, without a change to the output.
- The `id` of an Atom feed is the URL of the feed. A collection can have several feeds: `feed()` adds one.
- `/blog/page/1/` of a paginated collection redirects to `/blog/`.
- `export_routes(true)` exports every `GET` route and redirect route without parameters, so a route needs no second declaration with `route()`.
- Redirect pages keep the query and the fragment of the old URL. The sitemap leaves out pages marked `noindex`.
- `russet:serve` serves `404.html` for a missing page. `russet:build` warns if `APP_URL` is a local address.
