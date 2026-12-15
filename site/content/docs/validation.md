---
title: Validation and testing
description: Check the pages visitors will receive before replacing a published site.
---

## Check a template site

From a starter with a committed lockfile:

```sh
export APP_URL=https://example.org/notes
cargo run --locked -- russet:list
cargo run --locked -- russet:check --seo --json > report.json
cargo run --locked -- russet:build --timings
cargo run --locked -- russet:serve --port 4400
```

`list` renders pages and reports what it finds. `check` renders into a temporary directory and fails on broken links even when builds allow warnings. Check the exit code before reading the report. A render failure can leave the report empty. Inspect `broken_links`, `seo_warnings` and `timings_ms` in CI. SEO warnings are advisory.

Open `http://127.0.0.1:4400/notes/posts/hello/`. Refresh, follow the link home and open the Atom feed. Check that the canonical URL and feed links use the public address. Visit `/notes/missing/` and check the HTTP status as well as the error page.

## Check an Inertia site

For the [reader](/docs/inertia/), run `npm ci` on a clean checkout. Set `APP_URL` and use `npm run render -- cargo run --release --locked -- russet:check --seo` before `npm run export`. The wrapper also prints Vite and renderer logs, so its standard output is not a standalone JSON report.

Test a normal link and an Inertia link. The first loads a document. The second requests JSON and keeps the layout. Copy the resulting URL into a new tab and refresh it. Check the query, fragment, title and page content. Disable JavaScript and confirm that the article and links remain readable.

## Exercise a failure

In a disposable copy of the notes starter, build once. Add `[Missing](/does-not-exist/)` to `content/posts/hello.md`. Repeat `russet:check` and `russet:build`. Both should report the referring page and fail. The last successful `_site/` should still work. Remove the link and run the check again.

The link checker covers [specific HTML attributes](/docs/links/#broken-links). It cannot exercise search, a menu or a browser's Back button. Keep a browser test for those interactions. See [Sidereal's checks](https://github.com/chambaz/russet-examples/blob/main/sidereal/scripts/browser.mjs).
