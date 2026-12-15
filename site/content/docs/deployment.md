---
title: Deployment
description: Build the site and serve it from any static host.
---

## Build

Set `APP_URL` **before** building any assets. For example, run `export APP_URL=https://example.org` in your build shell. Include the path if the host mounts the site below the root. Commit the lockfiles. Choose one row:

| Project | Build from a clean checkout |
|---|---|
| Cargo-only starter | `cargo run --release --locked -- russet:build` |
| Templates with Vite | `npm ci`, then your asset build (for example `npm run build`), then the Cargo command above |
| [Inertia reader](/docs/inertia/) | `npm ci`, then `npm run export`. This runs Vite and Cargo. |

Preview the result, then upload the **contents** of `_site/` without `.russet-manifest.json`. Exclude the manifest from the upload, not the local working directory. At `https://example.org/notes`, mount those files under `/notes/`. Do not create a second `notes/` inside `_site/`.

The host needs no Rust, no database and no application process. It must serve `about/index.html` for `/about/`, which every common static host does.

## The output

| File | What it is |
|---|---|
| `index.html`, `about/index.html`, ... | The pages. |
| `404.html` | The page for a missing URL, if you export `/404.html`. |
| `sitemap.xml` | Every page, without drafts, redirect pages, pages marked `noindex` and `/404.html`. |
| `_russet/inertia/` | Navigation JSON for exported Inertia pages. |
| `_russet/images/` | Generated image variants, when requested. |
| Feeds, such as `blog/atom.xml` | The feeds of your collections. |
| The files of `public/` | Copied as they are. |
| `.russet-manifest.json` | The list of pages. It marks the folder as output of Russet. |

Russet refuses to replace a folder that has files but no manifest, so it never deletes a folder that it did not make. Do not add files to `_site/` by hand. Hide the manifest from visitors.

## Deploy an Inertia build

Publish the HTML, `_russet/inertia/` and `build/assets/` from the same
export. Serve `.json` as `application/json`. Revalidate HTML and JSON on
each visit. Use long cache times only for files with a content hash in
the name. Keep the previous assets available for open tabs.

The renderer runs only at build time. Do not upload `bootstrap/ssr/`.
To roll back, restore the complete previous export, including its assets
and navigation files.

## Redirects

A route that redirects is published as a redirect page, so redirects work on any host. A host with redirect rules can answer old URLs with a real `301` first. A build task can write those rules from your routes. See [Extending](/docs/extending/#build-tasks).

## Caddy

```text title="Caddyfile"
{
	admin off
	auto_https off
}

:{$PORT:8080} {
	root * /srv
	encode zstd gzip
	file_server {
		hide .russet-manifest.json
	}
	handle_errors 404 {
		rewrite * /404.html
		file_server
	}
}
```

## A container

This `Dockerfile` builds the site in one stage, and serves it with Caddy in the next. It is the `Dockerfile` of the starter:

```dockerfile title="Dockerfile"
FROM rust:1.99-bookworm AS build
WORKDIR /app
COPY . .
ARG APP_URL
ENV CARGO_PROFILE_DEV_DEBUG=0
RUN --mount=type=cache,target=/app/target \
    --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    APP_URL="${APP_URL:?Set APP_URL to the public origin}" cargo run --locked -- russet:build && rm _site/.russet-manifest.json

FROM caddy:2-alpine
COPY Caddyfile /etc/caddy/Caddyfile
COPY --from=build /app/_site /srv
EXPOSE 8080
```

Build it with `docker build --build-arg APP_URL=https://example.org -t notes .`.

## In CI

Run the [validation commands](/docs/validation/) on each pull request. They fail on render errors and broken internal links.

## Interrupted builds

Russet stages the site beside the output. It moves the previous directory
aside before installing the replacement and tries to restore it if the
second rename fails. Readers may briefly see a missing path between
renames. For continuous availability, deploy the completed site using
your host's release mechanism. See [recovery after an interruption](/docs/guides/troubleshooting/#the-output-cannot-be-replaced).

## Hosting recipes

Follow the [hosting recipes](/docs/hosting/) for Caddy, Docker, Railway, GitHub Pages, Cloudflare Pages and Netlify.
