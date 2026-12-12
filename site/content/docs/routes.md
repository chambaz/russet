---
title: Export routes
description: Select the routes of your application that the build publishes.
---

Each published page is a route of your application. Russet publishes only the routes that you select, so the site never contains a page by accident.

## Export every route

`export_routes(true)` publishes every route that a build can request without more information:

- each `GET` route without parameters, such as `route.get("/about", about::show)`;
- each redirect route without parameters, such as `route.permanent_redirect("/old", "/new")`.

```rust
config.section_mut::<RussetConfig>().export_routes(true);
```

Routes below `/_` are internal to Laravel, and are left out. So are routes for a domain.

A path can have letters, digits, `-`, `_`, `.`, `~` and the other characters that a URL path allows without encoding, such as `@` in `/@adam`. A route with another character, such as a space, a quote, `:` or `*`, fails the build, and the error names the route. `:` and `*` are left out because Windows does not allow them in file names.

> [!WARNING]
> Turn on `export_routes` only if every route without parameters is public. A build sends anonymous requests, so a route that needs a signed-in user fails the build. A route that changes data, such as a `GET` route that counts visits, runs once for each build.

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
    .routes_from("/projects/{slug}", ["rust", "laravel", "static-sites"]);
```

When the values come from your application, such as products in a database, write a route provider. Russet calls it at the start of each build:

Here is a provider backed by a local text file. Add `async-trait` with
`cargo add async-trait`. Create `projects.txt` at the application root with
one slug per line, such as `rust` and `laravel`. Keep the project handler
from the [tutorial](/docs/tutorial/) and replace `routes_from` with
`.route_provider(Projects)`. The provider runs once at the start of each build.

```rust
use laravel::Application;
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

## Conflicting routes

If a native handler takes the URL of a Markdown entry or another managed
target, the build stops even when that handler returns a successful response.
Move one of the routes. Middleware that replaces a managed response must
preserve its response extensions so Russet can verify its source.

## Follow links

`crawl(true)` also publishes each page that a published page links to with `<a href>`. The routes that you select are the start. This finds pages with parameters without a provider, such as each post that a listing links to.

A link that the application cannot render fails the build, and the error names the page with the link. Turn on `crawl` only if every page that a link can reach is public.

The crawler follows at most 10,000 new pages and 32 links from a planned
page. Repeated URLs and planned targets do not use the page allowance.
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

Each request is a `GET` request to `APP_URL`, from `127.0.0.1`, with `Accept: text/html` for a page. It has no cookies and no session from earlier requests. Handlers, middleware and services run as they do for a browser.
