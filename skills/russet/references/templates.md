# Templates and data

Check the collection's `.template(...)` and `.index(...)` settings. A view named `posts.show` maps to `resources/views/posts/show.html`. To customize the default `russet::post`, use `resources/views/vendor/russet/post.html`.

## Live HTML

When the crate includes `russet::fragments`, render `{{ live_fragment("/account/list", "Saved posts unavailable") }}` and export `fragments::LOADER` as JavaScript. Keep the authenticated handler live. Require trusted HTML, `X-Russet-Fragment: 1` and `Cache-Control: private, no-store`. Abort the mount on session change or unmount.

## Entry navigation in 0.3

Use the current `ContentRepository` snapshot in a handler. Choose the lookup by the input you have:

| Input | Call |
|---|---|
| Collection and slug | `content.find("posts", "start")` |
| Collection and source file | `content.by_path("posts", "intro.md")` |
| Exact application path | `content.by_permalink("/posts/start/")` |

`by_path` takes a path relative to the collection. Use the full filename when `guide.md` and `guide/index.md` both exist. Omit the deployment prefix from permalink lookups. Handle missing or ambiguous results.

`previous(entry)` and `next(entry)` follow the full listing across pagination. For distinct dates, previous is newer and next is older. Undated entries come last. Equal dates sort by slug.

```jinja
{% if page.previous %}
  <a rel="prev" href="{{ page.previous.permalink }}">{{ page.previous.title }}</a>
{% endif %}
{% if page.next %}
  <a rel="next" href="{{ page.next.permalink }}">{{ page.next.title }}</a>
{% endif %}
```

MiniJinja and Inertia neighbors expose only `title`, `slug` and `permalink`. Test the first and last entries with drafts hidden. Use `pagination.next` for another listing page.

## Assets and discovery

- Read custom fields from `page.data`. For a bundle cover, enable `images` and use `resize_image(path=page.data.cover, width=640)` when a cover exists. Use a leading slash for a shared image. Originals remain public.
- Use `{{ asset_url('site.css', fingerprint=true) }}` for `public/site.css`. Build CSS before exporting. In 0.3, style code fences in the app or run an application highlighter after export.
- To index posts, add `.search(russet::Search::new("/search.json").collection("posts"))` to `RussetConfig`. Result URLs already include the mount. `search: false` excludes an entry from search only. Inspect the JSON and follow a result in the browser.

[Templates](https://www.russet.site/docs/templates/) · [Assets](https://www.russet.site/docs/assets/) · [Search](https://www.russet.site/docs/search/)
