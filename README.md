<img src="https://raw.githubusercontent.com/chambaz/russet/main/site/public/russet.svg" alt="" width="96" height="80">

# Russet

**Static publishing for Laravel Rust.**

[![CI](https://github.com/chambaz/russet/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/chambaz/russet/actions/workflows/ci.yml)
[![Lean proofs](https://github.com/chambaz/russet/actions/workflows/lean.yml/badge.svg?branch=main)](https://github.com/chambaz/russet/tree/main/proofs)
[![russet on crates.io](https://img.shields.io/crates/v/russet)](https://crates.io/crates/russet)
[![russet-inertia on npm](https://img.shields.io/npm/v/russet-inertia?label=russet-inertia)](https://www.npmjs.com/package/russet-inertia)
[![API documentation](https://img.shields.io/docsrs/russet)](https://docs.rs/russet/latest/russet/)
[![Minimum Rust version](https://img.shields.io/crates/msrv/russet)](https://github.com/chambaz/russet/blob/main/Cargo.toml)
[![License](https://img.shields.io/crates/l/russet)](https://github.com/chambaz/russet/blob/main/LICENSE)

Russet publishes a [Laravel Rust](https://laravel.com/rust) application as a static website. It renders your routes and Markdown collections through the application router, and writes HTML that any static host can serve.

**Documentation: [www.russet.site](https://www.russet.site)**

> [!NOTE]
> Russet is an independent project, not an official Laravel package.

| Russet | Laravel Rust | Minimum Rust |
|---|---|---|
| 0.2.0 | 0.3.0 | 1.99 |

Try the [personal site](https://github.com/chambaz/russet/tree/main/examples/personal-site) with Cargo, or
follow the [portfolio tutorial](https://www.russet.site/docs/tutorial/).

Follow the [React and Inertia tutorial](https://www.russet.site/docs/inertia/) to add interactive pages.
It renders public pages during the build and publishes HTML and navigation JSON
for a static host. Pair the `inertia` feature with `russet-inertia`
`0.2.0` and Inertia `3.8`. The portfolio uses the local browser package.
Builds fail on broken internal links by default. Use
`fail_on_broken_links(false)` to publish with warnings.

## Quick start

```sh
cargo install russet --version '=0.2.0' --locked --no-default-features
russet new notes
cd notes
cargo run -- russet:build
```

Commit `Cargo.lock`. To preview a new Markdown post:

```sh
cargo run --locked -- russet:make posts "Second light"
cargo run --locked -- russet:build --drafts
cargo run --locked -- russet:serve --drafts
```

Open `/posts/second-light/`. Set `draft: false` in `content/posts/second-light.md`
and build without `--drafts` to include it in `_site/`.

For React, run `russet new reader --inertia` from the parent directory. This starter
includes two React pages with a shared layout and a Markdown post rendered
with MiniJinja. In `reader/`, run `cargo generate-lockfile`, `npm install`
and `npm run export` with Node 24. See the generated README for preview and
deployment commands. To upgrade an existing site, follow the
[0.2.0 migration notes](https://github.com/chambaz/russet/blob/v0.2.0/CHANGELOG.md#020).

## Agent skill

Install the [Russet skill](https://github.com/chambaz/russet/tree/main/skills/russet) from your application directory:

```sh
npx skills add chambaz/russet --skill russet
```

Try asking: “Check why the links work locally but break when I publish under `/notes/`.”

## Existing Laravel Rust application

Skip this section if you used `russet new`. Otherwise, add the package:

```sh
cargo add russet@=0.2.0 --no-default-features
```

Register the service provider and select a public page:

```rust
use russet::{RussetConfig, RussetServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(RussetServiceProvider);
    })
    .with_config(|config, _| {
        config.section_mut::<RussetConfig>().route("/");
    })
```

Build the site with the [Laravel CLI](https://laravel.com/rust/docs/installation#installing-the-laravel-cli):

```sh
laravel russet:build   # write the site to _site/
laravel russet:serve   # preview it on http://127.0.0.1:8080
```

Set `APP_URL` to the public URL before the final build. Upload the contents of `_site/` without `.russet-manifest.json`. Read the [deployment guide](https://www.russet.site/docs/deployment/) for the next steps.

## Features

- [Route export](https://www.russet.site/docs/routes/): routes, redirects and files, with route providers for pages with parameters, and opt-in crawling.
- [Markdown collections](https://www.russet.site/docs/collections/): typed front matter, page bundles, pagination, taxonomies such as tags, and RSS and Atom feeds.
- [Markdown](https://www.russet.site/docs/markdown/): code fences with captions, heading anchors, GitHub alerts and safe defaults.
- [Links](https://www.russet.site/docs/links/): deployment prefixes, trailing slashes, and validation of internal HTML links and anchors.
- [Development](https://www.russet.site/docs/development/): content reload, live reload and drafts in the application server.
- [Deployment](https://www.russet.site/docs/deployment/): staged builds that replace the output only when every page succeeds.

## Repository

| Folder | Contents |
|---|---|
| `src/` | The crate. |
| `site/` | The website and documentation, built with Russet. Railway deploys it from `main`. |
| `examples/personal-site/` | A small example application. |
| [Documentation](https://github.com/chambaz/russet/tree/main/examples/documentation) | Nested chapters, heading navigation, syntax themes and local search. |
| [Publication](https://github.com/chambaz/russet/tree/main/examples/publication) | Authors, bundles, image variants, paginated archives and two feeds. |

Run the checks of the crate:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Work on the website:

```sh
cd site
npm install
laravel dev       # the application server, with Tailwind CSS in watch mode
npm run check     # build the CSS, render every page and check internal links
```

See [Contributing](https://github.com/chambaz/russet/blob/main/CONTRIBUTING.md) for package and website checks and the [benchmark results](https://github.com/chambaz/russet/tree/main/benches).
Report security issues [privately](https://github.com/chambaz/russet/security/advisories/new).

## License

Russet is [MIT licensed](https://github.com/chambaz/russet/blob/main/LICENSE).
Dependencies retain their own licenses. For the published 0.2.0 release, the
commands above disable default features to omit Giallo (EUPL-1.2).
