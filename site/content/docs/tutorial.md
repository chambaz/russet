---
title: Publish a portfolio
label: Portfolio tutorial
description: Start with a Laravel Rust application, publish three projects and add a paginated journal.
---

## Start a site

Install the [standalone CLI](/docs/installation/#start-a-new-site). Start a separate project so you can replace the starter views without losing your work:

```sh
russet new portfolio
cd portfolio
```

Keep `src/main.rs` and `Cargo.toml`. Replace `src/lib.rs` and the views below. The new configuration registers `blog` instead of the starter's `posts`, so the old posts and Atom feed will no longer appear.

## Add the handlers

The router answers requests for `/projects/{slug}`. `routes_from` tells the build which three values to use. The collection registers its own routes.

```rust title="src/lib.rs"
use laravel::{Application, foundation::ApplicationBuilder, prelude::*, view::View};
use russet::{MarkdownCollection, RussetConfig, RussetServiceProvider};

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers.add(RussetServiceProvider);
        })
        .with_config(|config, _| {
            config.section_mut::<RussetConfig>()
                .route("/")
                .routes_from("/projects/{slug}", ["rust", "laravel", "russet"])
                .collection(MarkdownCollection::new("blog")
                    .index("/blog/", "russet::collection")
                    .paginate(2)
                    .taxonomy("tags")
                    .feed("/rss.xml"));
        })
        .with_routing(|routing, _| {
            routing.routes(|route| {
                route.get("/", home);
                route.get("/projects/{slug}", project);
            });
        })
}

async fn home() -> View {
    view("home", ())
}

async fn project(Params(slug): Params<String>) -> View {
    view("project", data! { slug })
}
```

## Share a layout

Replace `base.html` and `home.html`, then create `project.html` in `resources/views/`. The archive and article pages use the built-in
views until you [supply your own](/docs/templates/#default-views).

```html title="resources/views/base.html"
<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>My portfolio</title></head>
<body>
  <nav><a href="/">Home</a> <a href="/blog/">Journal</a></nav>
  <main>{% block content %}{% endblock %}</main>
</body>
</html>
```

```html title="resources/views/home.html"
{% extends "base" %}
{% block content %}
  <h1>Projects</h1>
  {% for slug in ["rust", "laravel", "russet"] %}
    <a href="/projects/{{ slug }}/">{{ slug }}</a>
  {% endfor %}
  <a href="/rss.xml">Subscribe</a>
{% endblock %}
```

```html title="resources/views/project.html"
{% extends "base" %}
{% block content %}<h1>{{ slug }}</h1>{% endblock %}
```

## Write the journal

Create `content/blog/` and add these three posts.

You can also [create a draft](/docs/creating-content/) with `cargo run -- russet:make blog "Fourth post"`. Preview it with `cargo run -- russet:build --drafts`. Leave it as a draft to keep the production pagination below.

```markdown title="content/blog/first.md"
---
title: My first project
date: 2025-01-01
tags: [rust]
---

Read about [the project](/projects/rust/).
```

```markdown title="content/blog/second.md"
---
title: Learning Laravel
date: 2025-01-02
tags: [laravel]
---

See [the Laravel project](/projects/laravel/).
```

```markdown title="content/blog/third.md"
---
title: Publishing the site
date: 2025-01-03
tags: [rust]
---

See [the Russet project](/projects/russet/).
```

The archive at `/blog/` now links to page two. The tag archive is at
`/tags/rust/`. To require an author for every post, add an `author` field
to each file and follow the [typed front matter example](/docs/collections/#front-matter).

## Check and publish

Set `APP_URL` in your application's environment to the public address,
including a path prefix if needed. For local experiments, use
the following commands:

```sh
export APP_URL=http://127.0.0.1:4400
cargo run -- russet:list
cargo run -- russet:check
cargo run -- russet:build
cargo run -- russet:serve --port 4400
```

Open the preview address printed by the last command. Follow a project link,
open **Journal** and select **Older** to see the second page. Return home and select **Subscribe** to check the RSS feed. Press Ctrl+C to stop the server.
Set the public URL and rebuild. Follow the [deployment guide](/docs/deployment/) to upload `_site/` without `.russet-manifest.json`.

## Try the React edition

To add React from scratch, follow [Build your first Inertia site](/docs/inertia/). The commands below are for the repository example only.

The [portfolio](https://github.com/chambaz/russet/tree/main/examples/personal-site)
also includes an optional Inertia edition. In that folder, use Node 24 to run:

```sh
npm ci
export APP_URL=http://127.0.0.1:4400/portfolio
npm run export
cargo run --locked -- russet:serve --port 4400
```

Open `/portfolio/projects/rust/`, select **Large text**, then follow **Blog**
and **Field notes**. The reading setting stays active. Reload with JavaScript
disabled to read the same article. Both editions use the same Markdown,
routes, feeds and download.

The `inertia` Cargo feature enables the Laravel middleware and switches the
collection views to React. The export script builds the browser assets, starts
the renderer, runs Cargo and stops the renderer. See the
[integration guide](https://github.com/chambaz/russet/tree/main/packages/inertia)
for the two middleware hooks, public props and cache settings.
