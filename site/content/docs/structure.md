---
title: Project structure
description: Find the source of the home page, change a post and inspect the output.
---

Open the `notes/` directory from [Installation](/docs/installation/). Run all application commands from here.

```text
notes/
├── Cargo.toml             Rust packages and features
├── src/
│   ├── main.rs            Starts the application
│   └── lib.rs             Registers routes, collections and feeds
├── content/posts/
│   ├── _index.md          Introduction to the listing
│   └── hello.md           First post
├── data/site.toml         Site title and description
├── resources/views/       MiniJinja templates
├── public/                Files copied to the output
└── _site/                 Created by the build
```

## Follow a post

To add a post, follow [Creating content](/docs/creating-content/). The optional `resources/stubs/russet/posts.md` supplies defaults for new posts.

1. In `src/lib.rs`, find `MarkdownCollection::new("posts")`. This registers `content/posts/`. A new directory alone does not register a collection.
2. `.index("/", "home")` renders `resources/views/home.html` at `/`. The template reads `section` from `_index.md` and loops over `posts`.
3. `.template("article")` renders each post with `resources/views/article.html`. Both templates extend `base.html`, which reads `site.title` from `data/site.toml`.
4. Copy `content/posts/hello.md` to `content/posts/second.md`. Give it a new title and a past date. Run `cargo run --locked -- russet:build`.
5. Inspect `_site/index.html`, `_site/posts/second/index.html` and `_site/atom.xml`. The build created the second post's page and updated the home page and Atom feed. Edit the source files; the next build replaces `_site/`.

## Optional files

Add `.env` beside `Cargo.toml` for [local settings](/docs/development/). Set `APP_URL` before publishing. The [React tutorial](/docs/inertia/) adds `package.json`, `vite.config.js`, `resources/js/` and a root view. The starter works without them.
