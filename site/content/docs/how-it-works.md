---
title: How a build works
label: How it works
description: The steps of russet:build, from the export plan to the published output.
---

Follow a page through `russet:build`. The [build service](https://github.com/chambaz/russet/blob/main/src/build.rs) coordinates these stages. A render or validation failure stops publication.

## 1. Plan

Russet boots the application and reads the configuration. It then makes the export plan: the list of pages and files to publish, and the output file of each one.

The build reads Markdown and site data into a snapshot. It validates front matter, filters drafts and indexes entries. Handlers, providers and tasks see the same content during this build. That snapshot does not freeze external databases or APIs.

The plan has:

- the routes that [`export_routes`](/docs/routes/#export-every-route) finds, and the paths from `route`, `routes_from` and route providers;
- the listing pages, entries, bundle files and feeds of each [collection](/docs/collections/);
- the files of `public/`.

Russet checks the plan before it renders a page. Two sources that write the same file are an error. So is a file with the same path as a directory, such as `blog` and `blog/index.html`. Paths are compared without ASCII letter case, because some file systems ignore it.

## 2. Render

After [BeforeRender tasks](/docs/extending/#build-tasks), Russet sends each anonymous `GET` directly through the application router, middleware, handlers and views. No Laravel HTTP server is required. The default is one request at a time. [Concurrent rendering](/docs/configuration/#concurrent-rendering) overlaps independent waits while keeping results in plan order.

For [Inertia](/docs/inertia-navigation/), a separate local renderer produces the React HTML. The middleware captures the page object during that same Laravel request. Russet validates the captured object against the document and writes the corresponding JSON. These files do not count as extra routes.

A page must return status `200` with the content type `text/html`. A path with a file extension, such as `/feed.json`, can return any content type. A route that redirects is published as a redirect page. The custom error page at `/404.html` may return 404. Any other status fails the build. See [Export routes](/docs/routes/#what-a-route-can-return).

## 3. Rewrite links

Russet rewrites the links of each HTML page for the published site. `/about` becomes `/about/`, and a site below `/docs` gets the prefix: `/docs/about/`. It also records each link, and each `id` of the page. See [Links and URLs](/docs/links/).

With [crawling](/docs/routes/#follow-links) enabled, links can add more requests to the queue. A provider enumerates paths before rendering. Crawling can discover a path only if a rendered page links to it.

## 4. Add files

`AfterRender` tasks can change the rendered pages. Russet copies assets and writes the sitemap, then runs `BeforePublish` tasks. Tasks that can change HTML trigger another scan so validation sees the final links and IDs.

## 5. Publish

Russet checks every recorded link against the output. It reports each link to a path that is not in the output, and each link to a heading that the page does not have.

Unless you select warning-only builds, a broken internal link stops publication. The build writes all files to a staging folder next to the output. When every step succeeds, the staging folder replaces `_site/`. Pages that you removed from the site disappear from the output.

Two builds of the same output cannot run at the same time: the second fails. A lock file in the temporary folder of the system prevents it. If the new directory cannot be installed, Russet tries to restore the previous one. See [interrupted builds](/docs/deployment/#interrupted-builds).

## A check

`laravel russet:check` runs the same steps in a temporary folder, and does not change the output. It fails if a page has a broken link, so you can run it in CI. See [Commands](/docs/commands/#russetcheck).
