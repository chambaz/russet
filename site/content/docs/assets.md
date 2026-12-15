---
title: Assets and images
description: Publish shared files, bundle a photo with a post and serve images at two sizes.
---

## Shared files

Put `site.css` in `public/` and link it from a MiniJinja layout:

```html
<link rel="stylesheet" href="{{ asset_url('site.css', fingerprint=true) }}">
```

The build copies `public/site.css` to `_site/site.css`. The helper adds a query string based on the file's SHA-256 digest. Changing the file changes the URL. This is different from a Vite chunk with a hash in the filename. Use immutable caching only for names that change with the content.

Add another input folder with `.asset_dir("static")` on `RussetConfig`. Both directories publish into the same output root. Give each file a unique destination. Keep private files outside these directories and [page bundles](/docs/collections/#page-bundles).

## Image variants

Enable the optional `images` Cargo feature on the Russet dependency. It adds PNG, JPEG and WebP decoding and encoding. In the starter, create `content/posts/valley/index.md` with a `title` and `cover: cover.png` in its YAML front matter. Put `cover.png` beside it. In the article template, render the image only for posts with a cover:

```jinja
{% if page.data.cover is defined %}
{% set cover = resize_image(path=page.data.cover, width=640, height=360, mode="crop", format="webp") %}
<img src="{{ cover.url }}" width="{{ cover.width }}" height="{{ cover.height }}" alt="The valley at dawn">
{% endif %}
```

Relative paths use the current page bundle. In a listing, pass the entry that owns the file:

```html
{% for post in posts %}
  {% if post.data.cover is defined %}
  {% set thumb = resize_image(entry=post, path=post.data.cover, width=540, format="jpeg", quality=82) %}
  <img src="{{ thumb.url }}" width="{{ thumb.width }}" height="{{ thumb.height }}" alt="{{ post.title }}">
  {% endif %}
{% endfor %}
```

Use a leading slash for shared assets, such as `/photos/sky.jpg`. A missing relative image fails the render even if a public file has the same name.

Set the width and optional height to values from 1 to 8192 pixels. Without a height the aspect ratio determines it. With both dimensions, fit preserves the entire image inside the box and crop fills it from the center. PNG and the default WebP are lossless. A small WebP can be larger than the original JPEG. For photographs, try JPEG and compare file sizes. Only JPEG accepts `quality=1` through `quality=100` and defaults to 85.

The cache lives in `target/russet-images`. Source bytes and options determine each variant's name. Only variants requested during the build appear under `/_russet/images/`. Originals remain public like other assets. In development, render the page before requesting a generated image.

## Responsive photos

In the starter, put a large JPEG at `public/photos/sky.jpg`. Add `features = ["images"]` to the `russet` dependency in `Cargo.toml`. Insert this in the content block of `resources/views/home.html`:

```jinja
{% set small = resize_image(path="/photos/sky.jpg", width=480, format="jpeg") %}
{% set large = resize_image(path="/photos/sky.jpg", width=960, format="jpeg") %}
<img src="{{ small.url }}"
     srcset="{{ small.url }} 480w, {{ large.url }} 960w"
     sizes="(max-width: 960px) 100vw, 960px"
     width="{{ large.width }}" height="{{ large.height }}"
     style="max-width:100%;height:auto" alt="Orion above a snowy ridge">
```

Run `cargo run -- russet:build`. Check both files under `_site/_russet/images/`. Preview the site, select the image in your browser's developer tools and enter `$0.currentSrc` in the console. The browser chooses a candidate based on the displayed size and pixel density.

## Vite assets

For a template site with Vite, build the assets into `public/` before running Russet. External CSS and JavaScript are copied without rewriting. Use relative URLs inside CSS or configure the bundler for the [deployment prefix](/docs/links/#the-site-url). For React use the [Inertia export script](/docs/inertia/#what-the-scripts-run) instead.
