---
title: Development
description: Work on the site with the application server, live reload and drafts.
---

While you work, run the application as a server:

```shell
laravel serve
```

If your application has a `dev` script in `package.json`, such as one that also runs Tailwind CSS or Vite, `laravel dev` runs it.

For local work, set these values in `.env`. Laravel Rust refuses requests for a host that is not the host of `APP_URL`, so `APP_URL` must be the local address:

```ini title=".env"
APP_URL=http://127.0.0.1:8000
APP_ENV=local
APP_DEBUG=true
```

Set `APP_URL` to the public URL again before you build for deployment.

Each page is rendered on request, through the same routes, handlers and views that the build uses. Build the site only to check the static output.

## Develop with Inertia

In the React portfolio, set `APP_URL` as shown above. If `.env` has no
`APP_KEY`, run `cargo run --locked --features inertia -- key:generate` once
for the web session. Run `npm run dev -- --host 127.0.0.1` in one terminal and
`cargo run --locked --features inertia -- serve --port 8000` in another. Live pages use
Laravel for visits. Only exported pages read navigation JSON. Stop Vite
before you run `npm run export`, then preview the result with `russet:serve`.

## Debug mode

With `APP_DEBUG=true`, the server helps you while you edit:

- **Content reload.** When a file of a collection changes, the next request reads the content again. A file with an error shows the error page until you fix it.
- **Live reload.** Each HTML page gets a small script. Once a second, it asks the server for the version of the project, and reloads the page when the version changes.

Tabs share a version scan for up to 250 milliseconds. The next page request still checks content immediately.

The version changes when a file of the project changes, such as content, a view, a file in `data/` or a file in `public/`. It also changes when the server restarts. Changes in `src/`, `target/`, `node_modules/`, `storage/`, hidden folders and the output folders are ignored. A change to Rust code needs a new build of the application: restart the server. Open pages reload when the server is back.

A build never has the script, even in debug mode. Without debug mode, the server reads the content once and adds no script.

> [!NOTE]
> The script is an inline `<script>`. If your application sends a Content Security Policy that blocks inline scripts, live reload does not work.

## Drafts

Set `RUSSET_DRAFTS=true` to show drafts and future-dated entries in the server. A build includes them only with `--drafts`:

```shell
laravel russet:build --drafts
laravel russet:serve --drafts
```

These commands use `_site-drafts/`, so a draft build never replaces the real output.

## Check before you deploy

```shell
laravel russet:check
```

This renders every page and checks internal links, without a change to the output. Run it in CI. See [Commands](/docs/commands/).
