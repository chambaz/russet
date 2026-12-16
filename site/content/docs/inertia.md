---
title: Build your first Inertia site
label: First React site
description: Publish two React pages with a shared reading setting. Start with an empty directory and the released packages.
---

Use Inertia when a visitor should keep part of the interface while moving between pages. Here, the visitor can turn on large text and follow a link without losing that setting. The articles also work with JavaScript disabled.

For a site with ordinary links and templates, follow the [Cargo-only tutorial](/docs/tutorial/). You can add Inertia to selected routes later.

## Create the project

Install the [0.2.0 CLI](/docs/installation/) to skip manual setup.
With Node 24 and npm 11.10 or later, run:

```sh
russet new reader --inertia
cd reader
cargo generate-lockfile
npm install
```

Continue to [Export and preview](#export-and-preview). This starter also
includes a **First light** link to a Markdown post, an Atom feed and a 404 page.
Try `cargo run -- russet:make posts "Second light"` even before installing JavaScript dependencies. After installing them, run `npm run render -- cargo run --release --locked -- russet:build --drafts` and `cargo run --release --locked -- russet:serve --drafts --port 4400`. Open `/posts/second-light/` under your mount. The React links are hand-written. Set `draft: false` before a normal export.

The manual tutorial below builds only the two React pages. It does not register the starter's Markdown collection, feed or error page.

## Manual setup

Install the [Russet CLI](/docs/installation/#start-a-new-site), Node 24 and npm 11.10 or later. From the parent directory run:

```sh
russet new reader
cd reader
```

Keep the generated `src/main.rs`. Replace the files below in this new project. In an existing app, merge the dependencies, plugins and builder calls instead. Register the provider and middleware only once.

```toml title="Cargo.toml"
[package]
name = "reader"
version = "0.1.0"
edition = "2024"

[lib]
name = "app"

[dependencies]
laravel-rust = { version = "=0.3.0", default-features = false, features = ["minijinja", "inertia"] }
russet = { version = "=0.2.0", default-features = false, features = ["inertia"] }
```

## Install the browser and build tools

Create `package.json` in the same directory as `Cargo.toml`.

```json title="package.json"
{
  "private": true,
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build:ssr": "vite build && vite build --ssr",
    "export": "node node_modules/russet-inertia/export.mjs --release",
    "render": "node node_modules/russet-inertia/export.mjs"
  },
  "dependencies": {
    "@inertiajs/core": "3.8.0",
    "@inertiajs/react": "3.8.0",
    "@inertiajs/vite": "3.8.0",
    "@vitejs/plugin-react": "6.1.1",
    "laravel-vite-plugin": "3.2.0",
    "react": "19.3.0",
    "react-dom": "19.3.0",
    "russet-inertia": "0.2.0",
    "vite": "8.3.8"
  }
}
```

Run these commands once. The exporter uses `cargo run --locked`, so the first build needs a Cargo lockfile. Commit both lockfiles. Add `public/build/`, `public/hot` and `bootstrap/ssr/` to `.gitignore`. On a fresh checkout use `npm ci` instead of `npm install`.

```sh
cargo generate-lockfile
npm install
```

The Laravel plugin produces the browser manifest. The Inertia plugin uses the same entry point for server-side rendering (SSR). Bundle the server dependencies so the renderer can run from `bootstrap/ssr/app.js`.

```js title="vite.config.js"
import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import inertia from '@inertiajs/vite'
import laravel from 'laravel-vite-plugin'

export default defineConfig(({ isSsrBuild }) => ({
  plugins: [laravel({ input: 'resources/js/app.tsx' }), inertia(), react()],
  ssr: isSsrBuild ? { noExternal: true } : undefined,
}))
```

## Register the routes

Replace `src/lib.rs`. The router defines how to answer a request. The two `.route()` calls select the public pages to export. Use the web group so both handlers run through Inertia.

```rust title="src/lib.rs"
use laravel::{Application, foundation::ApplicationBuilder, inertia::{self, props}};
use russet::{RussetConfig, RussetServiceProvider};

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers.add(RussetServiceProvider);
        })
        .with_config(|config, _| {
            config.section_mut::<RussetConfig>()
                .inertia(true)
                .route("/")
                .route("/moon");
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(PublicPages));
            });
        })
        .with_routing(|routing, _| {
            routing.web(|web| {
                web.get("/", || async {
                    article("/", "Night sky", "Explore the night sky.", "/moon/", "Moon")
                });
                web.get("/moon", || async {
                    article("/moon/", "Moon", "A guide to the Moon.", "/", "Night sky")
                });
            });
        })
}

fn article(current: &str, title: &str, description: &str, path: &str, next: &str) -> inertia::Page {
    let root = laravel::config().app.url.trim_end_matches('/').to_owned();
    laravel::head::merge(laravel::head::Head::new()
        .title(title.to_owned())
        .description(description.to_owned())
        .canonical_url(format!("{root}{current}")));
    inertia::render("Article", props! {
        title => title.to_owned(),
        description => description.to_owned(),
        path => path.to_owned(),
        next => next.to_owned()
    })
}

struct PublicPages;

impl inertia::Middleware for PublicPages {
    fn configure(&self, config: inertia::Config) -> inertia::Config {
        russet::inertia::configure(config)
    }

    fn root_view(&self, page: &inertia::RootPage<'_>) -> laravel::Result<laravel::view::Html> {
        russet::inertia::capture(page)?;
        let assets = russet::inertia::vite(["resources/js/app.tsx"])?;
        page.view("app").with_html("assets", assets).render()
    }
}
```

During export, `configure` sets the published URL and shares the deployment path. `capture` reads the page object from the same request that produces the HTML. It fails the build if SSR did not run. `vite` generates asset tags for the deployment path.

## Render the page

Create the root view. Keep `{{ inertia_head }}` in the head and `{{ inertia }}` in the body.

```html title="resources/views/app.html"
<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <link rel="icon" href="data:,">
  {{ vite_react_refresh() }}
  {{ assets }}
  {{ inertia_head }}
</head>
<body>{{ inertia }}</body>
</html>
```

Create `resources/js/` and add the following file. The name `Article` matches the first argument of `inertia::render`. The shared layout owns the reading setting.

```tsx title="resources/js/app.tsx"
import { createInertiaApp, Link, usePage } from '@inertiajs/react'
import { useState, type ReactNode } from 'react'
import { published, staticOptions } from 'russet-inertia'

type ArticleProps = { title: string; description: string; path: string; next: string }

function Article({ title, description, path, next }: ArticleProps) {
  const { russet } = usePage<{ russet?: { base: string } }>().props
  return (
    <article>
      <h1>{title}</h1>
      <p>{description}</p>
      <Link href={published(russet?.base ?? '/', path)}>{next}</Link>
    </article>
  )
}

function Reader({ children }: { children: ReactNode }) {
  const [large, setLarge] = useState(false)
  return (
    <main style={{ fontSize: large ? '150%' : '100%' }}>
      <button aria-pressed={large} onClick={() => setLarge(!large)}>Large text</button>
      {children}
    </main>
  )
}

Article.layout = (page: ReactNode) => <Reader>{page}</Reader>

void createInertiaApp({
  serverHead: true,
  ...staticOptions(),
  resolve: () => Article,
})
```

`serverHead: true` lets Laravel manage the document head. This site has one component. For more components, resolve each by its name. See [mixed pages](/docs/inertia-pages/).

## Export and preview

Stop the Vite development server first. Run these commands in the same shell:

```sh
export APP_URL=http://127.0.0.1:4400/reader
npm run export
cargo run --release --locked -- russet:serve --port 4400
```

Open [the reader](http://127.0.0.1:4400/reader/) and the browser's Network tab. Select **Large text**, then **Moon**. The button stays pressed. Look for `/reader/_russet/inertia/moon/index.json`. Refresh `/reader/moon/?ref=demo` with JavaScript disabled. You should still see the Moon heading and a link home. A refresh resets the in-memory reading setting.

The prefix belongs in the URL, not in the output directory. Look for `_site/moon/index.html` and `_site/_russet/inertia/moon/index.json`. Set `APP_URL` to the public URL and export again before [deployment](/docs/deployment/#deploy-an-inertia-build).

## What the scripts run

`npm run export` runs `build:ssr`, checks the Vite manifest and starts the local renderer on port 13714. After the health check, it runs `cargo run --locked --release -- russet:build`, then stops the renderer. `--release` selects the optimized Cargo profile. If your **application** also defines an optional `inertia` feature, add `--features inertia` after `--release`. This example enables the dependency features directly.

`npm run render --` accepts a complete command instead. Keep Cargo flags before the second `--` and Russet flags after it:

```sh
npm run render -- cargo run --release --locked -- russet:check --seo
npm run render -- cargo run --release --locked -- russet:list
npm run render -- cargo run --release --locked -- russet:build --drafts
```

Next: [how static navigation works](/docs/inertia-navigation/) or [run the development server](/docs/development/#develop-with-inertia).
