---
title: Introduction
description: Russet publishes a Laravel Rust application as a static website.
---

Russet uses your [Laravel Rust](https://laravel.com/rust) application's router to render pages and save them as static files. Any static host can serve the result. The server needs no Rust, database or application process.

You build the site as an ordinary Laravel Rust application: routes, handlers, middleware, MiniJinja views and services. While you work, the application runs as a server. When you publish, `laravel russet:build` writes each page to `_site/`.

> [!NOTE]
> Russet 0.1.0-rc.7 is a release candidate for Laravel Rust 0.3.0. It is an independent project, not an official Laravel package.

```text
Laravel routes and Markdown collections
              ↓
     MiniJinja or React
              ↓ russet:build
HTML, assets, feeds and navigation JSON
              ↓
          Static host
```

## What it does

- **Exports routes.** Each page is a route of your application. Russet sends each route an anonymous `GET` request in the same process, and saves the response. See [Export routes](/docs/routes/).
- **Publishes Markdown.** Russet creates a page for each published entry. You can include entries in feeds and the sitemap. See [Markdown collections](/docs/collections/).
- **Fixes links.** Links in each page get the URL that the published site uses. The build reports missing internal pages, files and heading anchors in supported HTML attributes. See [Links and URLs](/docs/links/).
- **Builds safely.** A build writes to a staging folder. It replaces the output only if every page succeeds. See [Deployment](/docs/deployment/).
- **Adds optional interactivity.** [Inertia and React](/docs/inertia/) can keep a layout on screen while the visitor moves between pages. Node runs at build time.
- **Prepares files for readers.** Generate [responsive images](/docs/assets/), a [search index](/docs/search/) and [social metadata](/docs/seo/).

## When to use it

Russet suits a site whose pages are the same for every reader: a personal site, a blog, documentation, a product site or a portfolio. Because each page is a route, a handler can read a database or an API at build time, and the published page has the result.

A static host cannot run a handler when a visitor submits a form or signs in. You can keep these routes in a [live application](/docs/hybrid/) and publish the public pages separately.

## Next steps

1. [Create a site or add Russet to an existing app](/docs/installation/).
2. Build a [portfolio](/docs/tutorial/) and read [how a build works](/docs/how-it-works/).
3. [Export routes](/docs/routes/) and add [Markdown collections](/docs/collections/).

## Example applications

Explore [four working sites](/docs/examples/): Sidereal's star catalog, Dayline's timetables, Monochrome's photo archive and Mise's private kitchen. For a smaller project, try one of these examples in the Russet repository:

- Start with the [personal site](https://github.com/chambaz/russet/tree/main/examples/personal-site) for routes and a small blog.
- Try the [documentation manual](https://github.com/chambaz/russet/tree/main/examples/documentation) for nested pages, heading navigation, code themes and browser search.
- Explore the [publication](https://github.com/chambaz/russet/tree/main/examples/publication) for author data, responsive covers, topic archives and feeds with different limits.
