# Collections and authoring

Find the collection registration before choosing a filename. For example, `config.section_mut::<RussetConfig>().collection(MarkdownCollection::new("posts"))` reads `content/posts/` and publishes `/posts/{slug}/`. Add `.index("/posts/", "posts.index")` to the collection if it needs a listing and supply the corresponding view.

## Create and preview

```sh
cargo run --locked -- russet:make posts "Second light" --bundle
cargo run --locked -- russet:build --drafts
cargo run --locked -- russet:serve --drafts
```

This creates `content/posts/second-light/index.md` in the default layout. Put related public files beside it. Omit `--bundle` for a single `.md` file. For required custom fields, inspect `resources/stubs/russet/` and the collection's front matter type. Use root `_index.md` for a listing introduction.

Keep a draft private unless publication was requested. Check `draft`, the date and `RUSSET_DRAFTS` if visibility differs from expectations. Rebuild without drafts before publishing.

## Move a page in 0.3

Keep the source filename stable when only the public URL changes. For example, in `content/posts/intro.md`:

```markdown
---
title: Getting started
slug: start
aliases: ["/posts/intro/"]
---
Read [the guide](guide.md#install).
```

- The alias produces a static redirect to `/posts/start/`. Test it on the built site with `russet:serve`. It does not register a Laravel route.
- Use application paths starting with `/` that produce HTML. Exclude the mount, query, fragment and `/404.html`. Check for collisions across routes, assets and other collections. Review imported Zola `aliases` before upgrading: existing values now take effect.
- Relative Markdown links resolve from the source directory to a unique visible source. Include `.md` or `index.md`. Queries and fragments survive. If the source moves, update inbound source links too.
- Unmatched or ambiguous links remain ordinary URLs. For a downloadable Markdown file, link to a public path such as `/downloads/guide.md`. Check the published fragment and run a production check to catch links to drafts.

[Collections](https://www.russet.site/docs/collections/) · [Authoring](https://www.russet.site/docs/creating-content/) · [Links](https://www.russet.site/docs/links/)
