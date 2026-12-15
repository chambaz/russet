---
title: Export routes
description: Select the routes of your application that the build publishes.
---

By default, Russet publishes only the routes and collections you select. Automatic route export and crawling are separate options.

## Export every route

`export_routes(true)` publishes every route that a build can request without more information:

- each `GET` route without parameters, such as `route.get("/about", about::show)`;
- each redirect route without parameters, such as `route.permanent_redirect("/old", "/new")`.

```rust
config.section_mut::<RussetConfig>().export_routes(true);
```

Routes whose paths start with `/_` are left out. So are routes for a domain.

A path can have letters, digits, `-`, `_`, `.`, `~` and the other characters that a URL path allows without encoding, such as `@` in `/@adam`. A route with another character, such as a space, a quote, `:` or `*`, fails the build, and the error names the route. `:` and `*` are left out because Windows does not allow them in file names.

> [!WARNING]
> Turn on `export_routes` only if every eligible route is public. A protected route can fail the build or publish a redirect to the sign-in page. A `GET` handler that counts visits also runs during builds, checks and route listings.

## Export one path

`route` adds one path. Use it without `export_routes`, or for a path that no route lists, such as a path of a wildcard route:

```rust
config
    .section_mut::<RussetConfig>()
    .route("/")
    .route("/about")
    .route("/404.html");
```

`/about` and `/about/` are the same page. Both publish `about/index.html`.

## Routes with parameters

A route such as `/projects/{slug}` needs concrete values. For a short, fixed list, use `routes_from`. The pattern must have `{slug}` once:

```rust
config
    .section_mut::<RussetConfig>()
    .routes_from("/projects/{slug}", ["rust", "laravel", "russet"]);
```

For a longer list, continue from the [portfolio tutorial](/docs/tutorial/). Run `cargo add async-trait`. Create `projects.txt` next to `Cargo.toml` with all three slugs. The home page and journal link to these projects.

```text title="projects.txt"
rust
laravel
russet
```

In `src/lib.rs`, replace the entire `.routes_from(...)` call with `.route_provider(Projects)`. Append this code to the same file. The tutorial already imports `Application`.

```rust title="src/lib.rs"
use russet::{Result, RouteProvider};

struct Projects;

#[async_trait::async_trait]
impl RouteProvider for Projects {
    async fn paths(&self, app: &Application) -> Result<Vec<String>> {
        let file = app.config().app.base_path.join("projects.txt");
        let input = std::fs::read_to_string(file)?;
        Ok(input.lines()
            .map(str::trim)
            .filter(|slug| !slug.is_empty())
            .map(|slug| format!("/projects/{slug}"))
            .collect())
    }
}
```

Run `cargo run -- russet:check`. Remove `russet` from the file and repeat the check to see a broken link. Restore it before publishing. For a list that also drives your templates, see [Data-driven pages](/docs/catalog/).

## Conflicting routes

If a native handler takes the URL of a Markdown entry or another managed
target, the build stops even when that handler returns a successful response.
Move one of the routes. Middleware that replaces a managed response must
preserve its response extensions so Russet can verify its source.

## Follow links

`crawl(true)` also publishes each page that a published page links to with `<a href>`. The routes that you select are the start. This finds pages with parameters without a provider, such as each post that a listing links to.

A link that the application cannot render fails the build, and the error names the page with the link. Turn on `crawl` only if every page that a link can reach is public.

By default, the crawler discovers up to 10,000 additional pages. It follows chains of up to 32 links from any initially selected page. Repeated URLs and planned targets do not use the page allowance.
Change these bounds with `max_crawl_pages` and `max_crawl_depth`. A limit
stops the build and reports the referring URL.

## What a route can return

| Path | Response | Published as |
|---|---|---|
| `/about` | `200` and `text/html` | `about/index.html` |
| `/feed.json`, `/robots.txt` | `200`, any content type | `feed.json`, `robots.txt` |
| `/old` | A redirect, such as `301` | A redirect page to the new URL |
| `/404.html` | `200` or `404` and `text/html` | `404.html` |

Any other response fails the build. So does a response that takes more than 30 seconds, or that is larger than 16 MiB. A path whose last segment has a dot is a file; add a trailing slash to publish it as a page, such as `/v1.2/`.

A redirect page has a meta refresh, a canonical link and a script that keeps the query and the fragment of the old URL. A host that supports redirect rules can answer old URLs before the page loads. See [Deployment](/docs/deployment/#redirects).

## Requests

Russet sends each `GET` directly to the application router. It uses the scheme, host and port from `APP_URL`, without the deployment prefix. The request comes from `127.0.0.1`, with `Accept: text/html` for a page. It has no cookies or session from earlier requests.
