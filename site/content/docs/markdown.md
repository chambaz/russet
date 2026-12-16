---
title: Markdown
description: Use Markdown extensions, style code blocks and control how Russet handles HTML and links.
---

Russet uses [pulldown-cmark](https://github.com/pulldown-cmark/pulldown-cmark), which follows CommonMark. It also supports tables, strikethrough, task lists, footnotes and GitHub alerts.

## Alerts

```markdown
> [!NOTE]
> Text of the note.
```

The types are `NOTE`, `TIP`, `IMPORTANT`, `WARNING` and `CAUTION`. An alert becomes `<blockquote class="markdown-alert-note">`, which your CSS can style. To give it a title, start it with a bold line.

## Code blocks

Russet escapes code as text. If you name a language after the opening backticks, Russet adds a `language-*` class to `<code>`. For example:

````markdown
```rust
fn main() {}
```
````

The result is:

```html
<pre tabindex="0"><code class="language-rust">fn main() {}
</code></pre>
```

A fence can have a title, such as `` ```rust title="src/lib.rs" ``. Russet wraps the block in a `<figure class="code-block">` with the title in a `<figcaption>`. The `tabindex` lets keyboard users scroll long lines.

### Syntax highlighting

Style `pre` and `pre > code` in your CSS. For syntax colors, run a highlighter in your application. This site runs [Shiki](https://shiki.style/) after `russet:build`, before deployment. Its [build script](https://github.com/chambaz/russet/blob/main/site/scripts/highlight.mjs) reads the language class and replaces only the text inside `<code>` with colored spans. Unknown languages stay plain. The browser does not load a highlighter.

On Russet 0.2.0, set `default-features = false` on the `russet` dependency to omit the bundled highlighter. The starter already does this.

## Headings

Each heading gets an `id`, as GitHub makes it: `## Getting started` gets `id="getting-started"`. A second heading with the same text gets `-1`. To set the `id`, write `## Getting started {#start}`. Classes, such as `{.lead}`, are kept. Other heading attributes are dropped.

The headings of an entry are in `page.toc`, for a table of contents. An entry also has `page.word_count` and `page.reading_time` in minutes.

## Typography

`smart_punctuation(true)` writes typographic quotes, dashes and ellipses: `'` becomes `’`, `"a"` becomes `“a”`, `--` becomes `–` and `...` becomes `…`.

## Safety

Raw HTML in Markdown is escaped, so `<script>` shows as text. For files that you trust, keep raw HTML:

```rust
MarkdownCollection::new("blog").raw_html(true)
```

Links and images with `javascript:` or `vbscript:` point to `#`. So do `data:` links. A `data:image/` URL is allowed in an image.

## The markdown filter

Any view can convert text to HTML with the `markdown` filter, with the same rules:

```html
{{ project.description | markdown }}
{{ "Made with **care**" | markdown(inline=true) }}
```

With `inline=true`, a single paragraph has no `<p>` around it.
