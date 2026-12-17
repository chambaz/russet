---
title: Creating content
description: Create a Markdown draft, preview it locally and include it in a production build.
---

## Publish your first post

Start in the `notes/` project from [Installation](/docs/installation/). Its `src/lib.rs` registers the `posts` collection. Create a draft:

```sh
cargo run -- russet:make posts "Hello World"
```

Open `content/posts/hello-world.md`. Russet uses today's local date. For example, on December 15, 2026, the file starts like this:

```markdown
---
title: "Hello World"
date: 2026-12-15
draft: true
---
```

Write a paragraph below the closing fence. Build and serve the draft:

```sh
cargo run --locked -- russet:build --drafts
cargo run --locked -- russet:serve --drafts --port 4400
```

Open `http://127.0.0.1:4400/posts/hello-world/`. The file is `_site-drafts/posts/hello-world/index.html`. If `APP_URL` ends in `/notes`, open `/notes/posts/hello-world/` instead. The disk path stays the same.

Stop the preview with Ctrl+C. Set `draft: false`, save the file and run:

```sh
cargo run --locked -- russet:check --seo
cargo run --locked -- russet:build
```

Look for `_site/posts/hello-world/index.html`. A future date still keeps a post out of production. [Deploy](/docs/deployment/) the normal build when ready.

## Choose a filename and format

```text
russet:make COLLECTION TITLE [--slug SLUG] [--path DIRECTORY]
            [--bundle] [--publish] [--format yaml|toml]
```

Run the command through `cargo run --` or `laravel` in the application root. It creates one Markdown file in a [registered collection](/docs/collections/), using its configured directory. It does not run handlers, build the site or deploy it.

| Option | Effect |
| --- | --- |
| `--slug v2` | Use `v2` instead of deriving a name from the single-line title. |
| `--path archive/notes` | Create folders below the collection root. With `{slug}` they only organize files. With `{path}` they also appear in the URL. |
| `--bundle` | Write `index.md` in a new or empty folder for the page and its assets. Use a permalink that gives each entry its own directory. |
| `--publish` | Set `draft` to `false` for the next build. |
| `--format toml` | Use `+++` fences and TOML assignments. The built-in default is YAML with `---` fences. A custom stub sets its own format. |

For example, `cargo run -- russet:make posts "Release notes" --slug v2 --path archive --bundle --publish` creates `content/posts/archive/v2/index.md`. The starter publishes it at `/posts/v2/`.

With a `docs` collection and `/docs/{path}/`, `cargo run -- russet:make docs Installation --path guides/linux --format toml` creates `content/docs/guides/linux/installation.md` at `/docs/guides/linux/installation/`. In TOML, change `draft = true` to `draft = false`.

## Supply fields for a typed collection

Suppose your application registers `MarkdownCollection::new("recipes").front_matter::<Recipe>()`. If `Recipe` requires `servings: u32` and `ingredients: Vec<String>`, put these defaults in `resources/stubs/russet/recipes.md`:

```markdown
---
title: {{ title }}
date: {{ date }}
draft: {{ draft }}
servings: 4
ingredients: []
---
## Ingredients

## Method
```

Run `cargo run -- russet:make recipes "Soda bread"`. Check `content/recipes/soda-bread.md`. Russet validates required fields even for drafts.

Use each placeholder once, as the complete unquoted value of its own top-level field. For TOML use `title = {{ title }}`, `date = {{ date }}` and `draft = {{ draft }}`. Russet quotes the title and leaves the Markdown body untouched. Other fields, including `template`, follow the usual front matter rules. Do not specify a conflicting `slug` or `--format`.

## If creation fails

- **Unknown collection:** use its registered name, not its directory or URL. The portfolio tutorial registers `blog` instead of `posts`.
- **Invalid filename:** keep the original title and pass an explicit slug such as `--slug cafe`. Use lowercase ASCII letters, digits and single hyphens between words. Avoid reserved names, hidden folders, symlinks and `..`. Use `--bundle` for `index.md`.
- **URL conflict:** `russet:make` checks the new entry and its aliases against slugs and aliases in the same collection, including drafts and scheduled posts. Choose another slug or update the aliases. Russet never overwrites a file. Run `russet:check` to detect conflicts with other collections, assets and application routes.
- **Missing field:** add the field to the collection stub or write the entry [by hand](/docs/collections/#front-matter). Fix an invalid stub before trying again.
