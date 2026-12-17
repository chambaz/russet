---
title: Links and URLs
description: The site URL, how the build rewrites links, and how it checks them.
---

## The site URL

`APP_URL` is the public URL of the site. The build uses it for the sitemap, feeds, absolute links and canonical links. It must be an absolute `http` or `https` URL, without a query or credentials.

A site can be below a path, such as `https://example.com/docs`. The path is the deployment prefix. Write links in your application without it; the build adds it.

This rule also applies to absolute links to the same site. For example, the application URL `https://example.com/docs/start` becomes `https://example.com/docs/docs/start/`. The first `docs` is the deployment prefix. The second is part of the route.

`russet:build` warns if `APP_URL` is a local address, such as `http://localhost:3000`.

## Link to a Markdown file

In collection Markdown, link to another source file relative to the file you are editing:

```markdown
[Install](./installation.md)
[Routes](../reference/configuration.md#routes)
[Example](../examples/first/index.md)
```

Russet looks up the file in the current content snapshot and uses its published permalink. This works across collections, even if a custom slug or permalink changes the URL. Queries and fragments stay on the link. The export adds the deployment prefix and checks the fragment.

Use the exact filename, including `.md` or `index.md`. A root `_index.md` can link to a collection listing when one is configured. If no visible source matches, or more than one collection publishes that file, Russet treats the link as an ordinary URL. This allows links to Markdown downloads. A link to a draft normally fails production link checks. Images, raw HTML, absolute URLs and paths starting with `/` keep their usual behavior.

## Rewritten links

Each link of a published page to the site is rewritten to the URL that the published site uses:

| In the application | Published, with `APP_URL=https://example.com/docs` |
|---|---|
| `/about` | `/docs/about/` |
| `/about?tab=2#team` | `/docs/about/?tab=2#team` |
| `https://example.com/about` | `https://example.com/docs/about/` |
| `/css/site.css` | `/docs/css/site.css` |
| `/LICENSE`, a file in `public/` | `/docs/LICENSE` |
| `https://laravel.com` | Not changed |

A path that ends in a segment with a dot is a file. A path to a file of the output keeps its form, even without an extension. Every other path is a page, and gets a trailing slash.

These attributes are rewritten: `href`, `src`, `srcset`, `poster` and `action`. So are `imagesrcset` of `<link>`, `data` of `<object>`, `formaction` of buttons, and `xlink:href` of SVG `<use>` and `<image>`. So is the `content` of a `<meta>` element that is an absolute URL of the site, such as `og:url`. A relative link resolves from the published URL of its page, or from `<base href>`, as a browser resolves it. Inline CSS url() references and meta refresh destinations are rewritten. External stylesheets and JavaScript remain unchanged.

## Broken links

The build records each link of each page, and each `id` of each page. After it writes all files, it reports:

- each link to a path that is not in the output, such as `/about/team/`;
- each link to an `id` that its page does not have, such as `/about/#team`.

`#top` needs no `id`. A link with a percent-encoded path, such as `/files/My%20Photo.png`, is checked by its decoded name.

The checker identifies a document by its output file. A heading on `/about/`
can also be reached through `/about/index.html#team`. Query parameters do
not select another document. A link such as `?print=true#team` still needs a
matching heading. Feed content resolves these references to absolute article URLs.

The checker validates local page and resource paths in supported attributes,
including individual local candidates mixed with data URIs in `srcset`. It
checks fragments on anchor links to rendered HTML pages. External sites, form
actions, URLs in external CSS and JavaScript, and links inside feed XML are outside
the check. A repeated problem reports its first referring page.

### Suggested fixes

For `/docs/instalation/`, the next line might say `Did you mean /docs/installation/?`. Russet compares the final segment with published HTML siblings, excluding redirects, ignored paths and the error page. For `#quickstart` it checks only IDs on the resolved page, even through a redirect. A suggestion preserves the original referring URL path for a fragment. Use the application path in your source; the build adds the mount.

Russet prefers a unique case-only match. It allows one edit for 3–5 characters, two for 6–11 and three for 12–128. It skips other lengths, ties and incomplete searches. After 50,000 candidate visits per report it stops suggesting fixes but still reports every broken link. The optional `suggestion` field in JSON carries the same hint. Russet never changes the source.

Both `russet:build` and `russet:check` fail on broken links by default. To publish
with warnings while keeping the check command strict, use the following setting.

```rust
config.section_mut::<RussetConfig>().fail_on_broken_links(false);
```

## Server routes

Use `.ignore_link("/login")` for one server-only URL or `.ignore_link_prefix("/api/")` for a subtree. Both skip crawling and validation, including fragments, in builds and checks. Links still receive the deployment prefix. A prefix matches whole path segments, so `/api/` does not exempt `/apiculture/`.
