---
name: russet
description: Build and debug static sites with Russet for Laravel Rust. Use for russet new, RussetConfig, russet:* commands, exporting routes, Markdown collections, MiniJinja templates, russet-inertia, or broken links and missing assets in a Russet export.
license: MIT
---

# Russet

Russet renders public pages through a Laravel Rust application at build time. The static host serves the resulting files. Change the application, content or build steps, then regenerate the output.

## Start with the application

1. Find the app's `Cargo.toml`, `Cargo.lock` and `RussetConfig`. Check the resolved `russet` version, enabled features and any frontend scripts. In a workspace, run commands from the application directory.
2. Identify who owns the URL: a Laravel route, a collection, a generated file or a public asset. Check the path in the app separately from the public URL under `APP_URL`.
3. Read only the guides needed for the task. Resolve these links relative to this skill file.

| Task | Guide |
|---|---|
| Start a site, register the provider, export a dynamic route or diagnose a missing page | [Setup and routes](references/routes.md) |
| Create a draft or bundle, move a post, resolve a Markdown link or preserve an old URL | [Collections and authoring](references/content.md) |
| Query entries, add previous/next links, render images or build search | [Templates and data](references/templates.md) |
| Set up React, render Inertia pages or debug client navigation | [Inertia](references/inertia.md) |
| Check links, preview output, debug a subpath or publish files | [Validation and deployment](references/publishing.md) |

## Verify the change

Use the project's build scripts when available. For a locked MiniJinja app, run `cargo run --locked -- russet:check --seo`. For Inertia, run the check through the project's renderer wrapper. Even `russet:list` executes handlers, so use a build environment with public, reproducible data.

For a publishing change, build with the intended `APP_URL` and drafts disabled. Inspect the affected output and follow a link to it. Report the commands, the URLs checked and any checks that could not run.

The guides mark features introduced in Russet 0.3. For an older app, check the installed API before suggesting an upgrade. See the [user guides](https://www.russet.site/docs/) and [versioned Rust API](https://docs.rs/crate/russet) for details.
