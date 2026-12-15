---
title: Data-driven pages
description: Turn one JSON catalog into an index and a page for each record.
---

The [portfolio](/docs/tutorial/) lists the same project names in a template and in Rust. When that list changes often, read it once and share it between the route provider and the handlers.

## Load the records

Start a separate [starter](/docs/installation/) and add two dependencies:

```sh
russet new atlas
cd atlas
cargo add async-trait serde_json
```

Create `catalog.json` next to `Cargo.toml`. Use a stable ID as the key so you can change a name without breaking a link.

```json title="catalog.json"
{
  "24436": "Rigel",
  "27989": "Betelgeuse"
}
```

## Share one catalog

Replace `src/lib.rs`. `include_str!` embeds the file when Cargo compiles the app. Run Cargo again after changing it. A sorted map gives the provider and the index the same order.

```rust title="src/lib.rs"
use laravel::{Application, container::Inject, foundation::ApplicationBuilder, prelude::*};
use russet::{RouteProvider, RussetConfig, RussetServiceProvider};
use std::collections::BTreeMap;

type Stars = BTreeMap<String, String>;
struct StarPages;

#[async_trait::async_trait]
impl RouteProvider for StarPages {
    async fn paths(&self, _: &Application) -> russet::Result<Vec<String>> {
        let stars = laravel::resolve::<Stars>().await?;
        Ok(stars.keys().map(|id| format!("/stars/{id}")).collect())
    }
}

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_services(|s| {
            let stars: Stars = serde_json::from_str(include_str!("../catalog.json"))
                .expect("catalog.json must map star IDs to names");
            s.instance(stars);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>().route("/").route_provider(StarPages);
        })
        .with_routing(|r, _| {
            r.routes(|r| {
                r.get("/", |stars: Inject<Stars>| async move {
                    view("atlas", data! { stars => &*stars })
                });
                r.get("/stars/{id}", star);
            });
        })
}

async fn star(Params(id): Params<String>, stars: Inject<Stars>) -> laravel::Result<laravel::view::View> {
    let name = stars.get(&id).ok_or_else(|| laravel::abort(404))?;
    Ok(view("star", data! { name, id }))
}
```

## Render the index and detail pages

Create these two standalone views. The original starter layout links to a feed that this catalog does not publish.

```html title="resources/views/atlas.html"
<!doctype html>
<html lang="en"><title>Star atlas</title>
<h1>Star atlas</h1>
<ul>
{% for id, name in stars | items %}
  <li><a href="/stars/{{ id }}/">{{ name }}</a></li>
{% endfor %}
</ul>
</html>
```

```html title="resources/views/star.html"
<!doctype html>
<html lang="en"><title>{{ name }}</title>
<a href="/">Star atlas</a>
<h1>{{ name }}</h1>
<p>Hipparcos {{ id }}</p>
</html>
```

Run `cargo run -- russet:list`. Check for `/`, `/stars/24436/` and `/stars/27989/`. Run `cargo run -- russet:build` and open `_site/stars/24436/index.html` in a text editor. The name is already in the HTML.

## Use a database or API

Replace the embedded file with a service that reads the public records. Let the provider return paths and the handler look up the record for each path. For a remote catalog, fetch a stable snapshot before the build if the data could change between requests. Keep the credentials in the build environment. A changed record needs a new export.

The [Sidereal catalog](https://github.com/chambaz/russet-examples/blob/main/sidereal/src/catalog.rs) also provides [search documents](/docs/configuration/#include-application-routes). Selecting a path for search does not publish it.
