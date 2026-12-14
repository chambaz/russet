<img src="https://raw.githubusercontent.com/chambaz/russet/main/site/public/russet.svg" alt="" width="96" height="80">

# Russet

**Static publishing for Laravel Rust.**

Russet publishes a [Laravel Rust](https://laravel.com/rust) application as a static website. It renders your routes and Markdown collections through the application router, and writes HTML that any static host can serve.

**Documentation: [russet.up.railway.app](https://russet.up.railway.app)**

> [!NOTE]
> Russet 0.1.0-rc.5 is a release candidate for Laravel Rust 0.3.0. It is an independent project, not an official Laravel package.

| Russet | Laravel Rust | Minimum Rust |
|---|---|---|
| 0.1.0-rc.5 | 0.3.0 | 1.99 |

Try the [personal site](https://github.com/chambaz/russet/tree/main/examples/personal-site) with Cargo, or
follow the [portfolio tutorial](https://russet.up.railway.app/docs/tutorial/).

The repository also includes an optional [React and Inertia edition](https://github.com/chambaz/russet/tree/main/packages/inertia).
It renders public pages during the build and publishes HTML and navigation JSON
for a static host. Pair the `inertia` feature with `@russet/inertia`
`0.1.0-rc.1` and Inertia `3.8`. The portfolio uses the local browser package.
Builds fail on broken internal links by default. Use
`fail_on_broken_links(false)` to publish with warnings.

## Quick start

```sh
cargo install russet --version '=0.1.0-rc.5' --locked --no-default-features
russet new notes
cd notes
cargo run -- russet:build
```

Commit `Cargo.lock`. See [the migration guide](https://russet.up.railway.app/docs/guides/zola/).


Add the package to a Laravel Rust application:

```sh
cargo add russet@=0.1.0-rc.5
```

Register the service provider, and publish every route without parameters:

```rust
use russet::{RussetConfig, RussetServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(RussetServiceProvider);
    })
    .with_config(|config, _| {
        config.section_mut::<RussetConfig>().export_routes(true);
    })
```

Build the site with the [Laravel CLI](https://laravel.com/rust/docs/installation#installing-the-laravel-cli):

```sh
laravel russet:build   # write the site to _site/
laravel russet:serve   # preview it on http://127.0.0.1:8080
```

Upload `_site/` to any static host. Read the [installation guide](https://russet.up.railway.app/docs/installation/) for the next steps.

## Features

- [Route export](https://russet.up.railway.app/docs/routes/): routes, redirects and files, with route providers for pages with parameters, and opt-in crawling.
- [Markdown collections](https://russet.up.railway.app/docs/collections/): typed front matter, page bundles, pagination, taxonomies such as tags, and RSS and Atom feeds.
- [Markdown](https://russet.up.railway.app/docs/markdown/): syntax highlighting, heading anchors, GitHub alerts and safe defaults.
- [Links](https://russet.up.railway.app/docs/links/): deployment prefixes, trailing slashes, and validation of internal HTML links and anchors.
- [Development](https://russet.up.railway.app/docs/development/): content reload, live reload and drafts in the application server.
- [Deployment](https://russet.up.railway.app/docs/deployment/): staged builds that replace the output only when every page succeeds.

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
Dependencies retain their own licenses. The default `highlighting` feature uses
[Giallo](https://crates.io/crates/giallo) (EUPL-1.2). To omit it, set
`default-features = false` as the starter does.
