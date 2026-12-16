---
title: Hosting recipes
description: Choose a host for a completed export or build the starter in a container.
---

Start with the [deployment steps](/docs/deployment/). The examples assume the [starter](/docs/installation/) with `Cargo.lock` committed. For React, use `npm ci` and `npm run export` with Node 24 and Rust in the build environment. A web server only needs the resulting files.

## Caddy and Docker

Both generated starters include `404.html`. Configure the host to serve it with HTTP **404** for unknown paths. Test `/missing/path/` under your mount with JavaScript disabled. Check the status, stylesheet and home link. Opening `/404.html` directly does not test the fallback. The error page needs no Inertia navigation JSON.

For a root deployment with Caddy, copy the export to `/srv` and use the [Caddyfile](/docs/deployment/#caddy). To serve a site mounted at `/notes/` instead, build with `APP_URL=https://example.org/notes` and strip the prefix once:

```text
example.org {
    redir /notes /notes/
    handle_path /notes/* {
        root * /srv
        file_server {
            hide .russet-manifest.json
        }
    }
    handle_errors 404 {
        root * /srv
        rewrite * /404.html
        file_server
    }
}
```

For the Cargo starter, use the included `Dockerfile` and `Caddyfile` from the project root:

```sh
docker build --build-arg APP_URL=https://example.org -t notes .
docker run --rm -p 127.0.0.1:8080:8080 notes
```

Open `http://127.0.0.1:8080/posts/hello/`. Request `/missing/` and check for HTTP 404. `Dockerfile.node` expects an `assets` script that writes to `public/`. It does not start SSR. For an Inertia build, see [Sidereal's Dockerfile](https://github.com/chambaz/russet-examples/blob/main/sidereal/Dockerfile).

## Railway

1. Commit the starter, including its Dockerfile, Caddyfile and lockfile. Create a service from the GitHub repository. Set its root directory to the folder containing the Dockerfile.
2. Configure a public domain. Set the service variable `APP_URL` to its full HTTPS URL. The Dockerfile declares `ARG APP_URL` so the build can read it.
3. Deploy. The starter's Caddyfile listens on `PORT` with a default of 8080. Use `/` as the health check. If you change the public URL, rebuild the site.

## GitHub Pages

For a project at `https://owner.github.io/notes/`, set **Settings → Pages → Source** to **GitHub Actions**. Add this workflow. `configure-pages` reads the actual Pages URL, including the repository path or custom domain.

```yaml title=".github/workflows/pages.yml"
name: Publish
on:
  push:
    branches: [main]
permissions:
  contents: read
  pages: write
  id-token: write
jobs:
  publish:
    runs-on: ubuntu-latest
    environment: github-pages
    steps:
      - uses: actions/checkout@v7
      - uses: dtolnay/rust-toolchain@stable
      - uses: actions/configure-pages@v6
        id: pages
      - run: cargo run --release --locked -- russet:build
        env:
          APP_URL: ${{ steps.pages.outputs.base_url }}
      - run: rm _site/.russet-manifest.json
      - uses: actions/upload-pages-artifact@v5
        with:
          path: _site
      - uses: actions/deploy-pages@v5
```

The runner discards the workspace after deployment. Keep the manifest in reusable build directories. Check the published `/notes/posts/hello/` URL directly.

## Cloudflare Pages

Check for `_site/404.html` first. The starter exports it. The [React reader](/docs/inertia/) only exports two articles, so add a standalone file to `public/` before rebuilding that project:

```html title="public/404.html"
<!doctype html>
<html lang="en"><title>Page not found</title>
<h1>Page not found</h1>
<a href="/">Return home</a></html>
```

This file assumes a root deployment. Use either the file or a `/404.html` route, never both. Without a top-level `404.html`, Pages can return the home page for missing URLs.

Create a Direct Upload project and note its project name and domain. For a project named `my-notes`, run these commands in a shell with Node and Rust:

```sh
export APP_URL=https://my-notes.pages.dev
cargo run --release --locked -- russet:build
upload=$(mktemp -d)
cp -R _site/. "$upload/"
rm "$upload/.russet-manifest.json"
npx wrangler login
npx wrangler pages deploy "$upload" --project-name=my-notes --branch=main
```

Use the project's production branch.

## Netlify

For a manual deployment, create a site, set the name and use its public URL. With a site named `my-notes`:

```sh
export APP_URL=https://my-notes.netlify.app
cargo run --release --locked -- russet:build
upload=$(mktemp -d)
cp -R _site/. "$upload/"
rm "$upload/.russet-manifest.json"
npx netlify-cli login
npx netlify-cli link
npx netlify-cli deploy --dir="$upload"
```

Check the draft URL. The canonical links point to `APP_URL`. To publish the same files, run `npx netlify-cli deploy --dir="$upload" --prod`. Avoid a catch-all rewrite to `index.html`: each page has its own HTML.

On any host, refresh a nested page, check a missing URL and inspect the sitemap. For React, check the [navigation response](/docs/inertia-navigation/#visit-through-a-link) too.
