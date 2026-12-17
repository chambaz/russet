# Setup and routes

## New project

`russet new` pins the starter to the CLI version, so install the version you want. This example uses the latest release:

```sh
cargo install russet --locked --no-default-features
russet new notes
cd notes
cargo run -- russet:build
```

Keep the generated `Cargo.lock`. The standalone CLI creates projects. Run application commands with `cargo run --locked -- russet:…` or `laravel russet:…`.

## Existing Laravel Rust project

Check the framework version against the [installation requirements](https://www.russet.site/docs/installation/). Add the compatible `russet` dependency. In the existing `Application::configure()` chain, merge these calls into the provider and configuration callbacks:

```rust
use russet::{RussetConfig, RussetServiceProvider};

// In with_providers:
providers.add(RussetServiceProvider);

// In with_config:
config.section_mut::<RussetConfig>().route("/about");
```

Register the corresponding public GET handler in Laravel. `.route("/about")` selects it for export. Both `/about` and `/about/` write `about/index.html`.

## A route works in development but is missing from the export

1. Look for the concrete path in `cargo run --locked -- russet:list`. For the Inertia starter, use `npm run render -- cargo run --release --locked -- russet:list` instead. Use the same wrapper for checks and builds.
2. For a fixed set of parameter values, use `.routes_from("/projects/{slug}", ["rust", "laravel"])`. For data-driven paths, implement `RouteProvider::paths` and register the provider with `.route_provider(...)`. Return concrete application paths without the deployment prefix.
3. Check the handler response. A sign-in redirect can become a public redirect page. Keep authenticated pages and request-time mutations on a live server.
4. Recheck the list and build. Inspect the generated page, including its title and destination links.

Keep the selection explicit by default. `.export_routes(true)` selects eligible parameterless routes. `.crawl(true)` follows links from selected pages and can discover parameter values. Enable either only when all pages it can reach are safe to publish.

[Route selection and provider examples](https://www.russet.site/docs/routes/)
