---
title: Installation
description: Add Russet to a Laravel Rust application, and publish your first page.
---

## Start a new site

```sh
cargo install russet --version '=0.1.0-rc.5' --locked --no-default-features
russet new notes
cd notes
cargo run -- russet:build
```

The starter pins the same version as the CLI. Commit `Cargo.lock` to keep the same dependencies on each build. Preview with `cargo run --locked -- russet:serve --port 4400`. Set `APP_URL` before deployment. See the [Zola migration guide](/docs/guides/zola/).

## Requirements

- A Laravel Rust 0.3.0 application. To make one, follow the [Laravel Rust installation guide](https://laravel.com/rust/docs/installation).
- Rust 1.99 or later.
- The [Laravel CLI](https://laravel.com/rust/docs/installation#installing-the-laravel-cli), which runs the commands of your application. Without it, run each command with Cargo: `cargo run -- russet:build` instead of `laravel russet:build`.

Russet does not need Node.js, a database or Redis. If your application uses Vite, Node.js builds the assets, as it does without Russet.

## Add the package

To try the release candidate in an existing application, pin the exact version:

```shell
cargo add russet@=0.1.0-rc.5
```

## Register the service provider

Add `RussetServiceProvider` to your application in `src/app.rs`. Then turn on `export_routes`, which publishes every route without parameters:

```rust title="src/app.rs"
use russet::{RussetConfig, RussetServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(RussetServiceProvider);
    })
    .with_config(|config, _| {
        config.section_mut::<RussetConfig>().export_routes(true);
    })
```

The provider adds the `russet:*` commands, the collection routes and the content repository. It does not change your routes or handlers.

## Set the site URL

Russet uses `APP_URL` for absolute links, the sitemap and feeds. Set it to the public URL of the site:

```ini title=".env"
APP_URL=https://example.com
```

If the site is below a path, such as `https://example.com/docs`, include the path. See [Links and URLs](/docs/links/#the-site-url).

## Build the site

```shell
laravel russet:build
```

Russet renders each page and writes the site to `_site/`. Add `_site/` to `.gitignore`.

## Preview the build

```shell
laravel russet:serve
```

This serves `_site/` on `http://127.0.0.1:8080`. To work on the site, run the application as a server instead, with `laravel serve`. See [Development](/docs/development/).

## Optional React edition

The [portfolio tutorial](/docs/tutorial/) includes an Inertia edition in the
repository checkout. Use Node 24 and `npm ci` in `examples/personal-site/`.
The example enables `inertia` on both Laravel Rust and Russet. The commands
above install the Cargo-only edition. For React, pair Russet `0.1.0-rc.5`
with `@russet/inertia` `0.1.0-rc.1` and Inertia `3.8`. The portfolio uses
the local copy of the browser package in `packages/inertia/`.

## Next steps

- [Export routes](/docs/routes/) with parameters, such as one page for each product.
- Add a [Markdown collection](/docs/collections/), such as a blog.
- [Deploy](/docs/deployment/) the site.
