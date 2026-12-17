---
title: Installation
description: Add Russet to a Laravel Rust application, and publish your first page.
---

Choose **one** path. For a new site, install the standalone CLI below. If you have a Laravel Rust app, [add the package](#add-the-package) instead. To build a [React site](/docs/inertia/), install the CLI and follow that tutorial.

## Start a new site

You need Rust 1.99 or later, Cargo and Git. Run these commands in a directory where you want to create `notes/`:

```sh
cargo install russet --version '=0.3.0' --locked
```

If you came from a tutorial, return to it now. To try the default starter, run:

```sh
russet new notes
cd notes
cargo run -- russet:build
cargo run --locked -- russet:serve --port 4400
```

Open [the first post](http://127.0.0.1:4400/posts/hello/). You should see **First light**. Stop the preview with Ctrl+C. The starter pins the same version as the CLI. Commit `Cargo.lock` to keep the same dependencies on each build.

Next, [create and preview a Markdown draft](/docs/creating-content/).

Change the title in `content/posts/hello.md`, run `cargo run --locked -- russet:build` and preview again. Check both the home page and the post. Continue to [Project structure](/docs/structure/).

## Optional agent skill

You can install the skill in a new or existing project. The `npx` installer requires Node.js and npm. From your application directory, run:

```sh
npx skills add chambaz/russet
```

Select your coding agent when prompted. The [skill](https://github.com/chambaz/russet/tree/main/skills/russet) includes guides for route export, Markdown, templates, Inertia and deployment. Try asking your agent to add a draft to a collection and verify that it stays out of the public build.

## Requirements

- A Laravel Rust 0.3.0 application. To make one, follow the [Laravel Rust installation guide](https://laravel.com/rust/docs/installation).
- Rust 1.99 or later.
- Optional: the [Laravel CLI](https://laravel.com/rust/docs/installation#installing-the-laravel-cli). `laravel russet:build` runs the application command, just like `cargo run -- russet:build`. The standalone `russet` CLI only creates projects.

Russet does not need Node.js, a database or Redis. If your application uses Vite, Node.js builds the assets, as it does without Russet.

## Upgrade to 0.3

Change the `russet` version in `Cargo.toml` to `=0.3.0`. For React, also run `npm install --save-exact russet-inertia@0.3.0`. Reinstall the CLI above to generate new projects.

- Remove the `highlighting` feature, `Highlighting` imports, `syntax_highlighting` and `get_highlighting` calls, and links to the Giallo stylesheets. Choose how to [style code blocks](/docs/markdown/#syntax-highlighting) in your application.
- Review existing `aliases` in front matter. They now generate [redirect pages](/docs/collections/). Rename the field if you use it for custom data.
- Relative links to a unique visible Markdown source now use its permalink. Use a path starting with `/` for a Markdown download.
- If you use 0.1, also review the [0.2 changes to heading IDs and relative links](https://github.com/chambaz/russet/blob/v0.3.0/CHANGELOG.md#020).

Run `cargo check`, then `cargo run --locked -- russet:check --seo` or use the [Inertia wrapper](/docs/commands/#check-an-inertia-export). Commit the updated lockfiles.

## Add the package

Add Russet to your Laravel Rust application:

```shell
cargo add russet@=0.3.0
```

## Register the service provider

Find `Application::configure()` (usually in `src/app.rs` or `src/lib.rs`). Merge these calls into the builder. This example publishes only your existing public home route. If it needs a login, choose a public route instead.

```rust title="src/app.rs"
use russet::{RussetConfig, RussetServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(RussetServiceProvider);
    })
    .with_config(|config, _| {
        config.section_mut::<RussetConfig>().route("/");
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

Follow [Build your first Inertia site](/docs/inertia/) for the dependencies, middleware, Vite configuration and npm scripts. The guide uses Russet `0.3.0`, `russet-inertia` `0.3.0` and Inertia `3.8`.

## Next steps

- [Export routes](/docs/routes/) with parameters, such as one page for each product.
- Add a [Markdown collection](/docs/collections/), such as a blog.
- [Deploy](/docs/deployment/) the site.
