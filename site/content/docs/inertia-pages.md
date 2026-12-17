---
title: Markdown and mixed pages
description: Keep the Markdown archive in MiniJinja and render selected posts with React.
---

## Add a collection to the reader

Continue from the [React tutorial](/docs/inertia/). The starter already has `content/posts/hello.md`. In `src/lib.rs`, replace `.route("/moon");` with:

```rust
.route("/moon")
.collection(
    russet::MarkdownCollection::new("posts")
        .template("russet::post")
        .inertia_template("Post")
        .inertia_fields(["minutes"])
        .index("/posts/", "russet::collection"),
);
```

Leave `hello.md` as it is and create a second entry:

```markdown title="content/posts/eclipse.md"
---
title: Lunar eclipse
template: Post
minutes: 2
---

During a lunar eclipse, the Moon passes through Earth's shadow.
```

The template name is case-sensitive. A post without `template`, or with `template: russet::post`, keeps the MiniJinja view. The two renderer names must differ. You can call `.template()` and `.inertia_template()` in either order.

## Resolve both components

In `resources/js/app.tsx`, add this component before `createInertiaApp`. The collection supplies the rendered body as `content`. Only render HTML from a trusted source. Leave [raw HTML](/docs/markdown/#safety) disabled for untrusted Markdown.

```tsx
type PostProps = {
  page: { title: string; data: { minutes?: number } }
  content: string
}

function Post({ page, content }: PostProps) {
  const { russet } = usePage<{ russet?: { base: string } }>().props
  return (
    <main>
      <a href={published(russet?.base ?? '/', '/posts/')}>Archive</a>
      <h1>{page.title}</h1>
      {page.data.minutes && <p>{page.data.minutes} min</p>}
      <div dangerouslySetInnerHTML={{ __html: content }} />
    </main>
  )
}
```

Replace `resolve: () => Article,` with:

```tsx
resolve: (name) => {
  if (name === 'Article') return Article
  if (name === 'Post') return Post
  throw new Error(`Unknown page: ${name}`)
},
```

Run `npm run export` and preview as before. Open `/reader/posts/`. Both articles have HTML. Only the eclipse article also has a file under `_site/_russet/inertia/posts/`. The archive link is an ordinary anchor because the archive has no navigation JSON.

## Choose other page types

Each renderer can be selected independently. Register each component name in your resolver.

| Collection setting | Component props |
|---|---|
| `.inertia("Post")` for all entries | `page`, `content` |
| `.index_inertia("/posts/", "Archive")` | `posts`, `pagination`, `section` |
| `.taxonomy(russet::Taxonomy::new("tags").inertia_views("Tags", "Tag"))` | `terms` on `Tags`; `term`, `posts`, `pagination` on `Tag`. Both get `taxonomy`. |

These pages also receive `collection`, `current` (application path) and `site` (application name). Use `published` with application permalinks in React. `.inertia_fields()` selects **extra** front matter for `page.data` and listing summaries. Each selected field includes all its nested values. This filter does not apply to props you return from your own controllers.

On entry pages, `page.previous` and `page.next` follow [collection order](/docs/templates/#entry-pages). Each is `null` at the corresponding boundary or an object with `title`, `slug` and `permalink`. Use `published` for the URL. For a neighbor rendered by a regular template, use an ordinary anchor.

Dedicated feed and bundle file routes skip the web group. With a `{path}` wildcard, entries and downloads share a route and its middleware. Make sure that middleware also accepts file responses.
