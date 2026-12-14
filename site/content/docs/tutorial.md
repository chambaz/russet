---
title: Publish a portfolio
label: Portfolio tutorial
description: Start with a Laravel Rust application, publish three projects and add a paginated journal.
---

## Start a site

Follow [Installation](/docs/installation/) to create a Laravel Rust 0.3.0
application and add Russet. For a finished version, clone the repository
and run the [personal site](https://github.com/chambaz/russet/tree/main/examples/personal-site).
All paths below are relative to the application folder.

## Add the handlers

The following complete application uses the same routes in development and
during a build. In a minimal application put this in `src/main.rs`. If you
already have an application, merge the provider, configuration and routes
into your existing builder. Keep a single handler for each URL.

```rust title="src/main.rs"
use laravel::{Application, prelude::*, view::View};
use russet::{MarkdownCollection, RussetConfig, RussetServiceProvider};

fn main() -> std::process::ExitCode {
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
        .run()
}

async fn home() -> View {
    view("home", ())
}

async fn project(Params(slug): Params<String>) -> View {
    view("project", data! { slug })
}
```

## Share a layout

Create these three files. The archive and article pages use the built-in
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

Create `content/blog/`. Save the following post and make two more with
different filenames, dates and titles.

```markdown title="content/blog/first.md"
---
title: My first project
date: 2025-01-01
tags: [rust]
---

Read about [the project](/projects/rust/).
```

The archive at `/blog/` now links to page two. The tag archive is at
`/tags/rust/`. To require an author for every post, add an `author` field
to each file and follow the [typed front matter example](/docs/collections/#front-matter).

## Check and publish

Set `APP_URL` in your application's environment to the public address,
including a path prefix if needed. For local experiments, use
`APP_URL=http://127.0.0.1:4400`.

```sh
cargo run -- russet:list
cargo run -- russet:check
cargo run -- russet:build
cargo run -- russet:serve --port 4400
```

Open the preview address printed by the last command. Follow a project link,
visit both journal pages and check the feed. Press Ctrl+C to stop the server.
If you used a local URL, set the public URL and rebuild. Upload the contents
of `_site/` using the [deployment guide](/docs/deployment/).

## Try the React edition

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
