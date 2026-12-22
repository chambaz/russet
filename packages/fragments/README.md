# Experimental hybrid fragments

This branch explores **explicit, live HTML fragments inside a static Laravel
Rust page**. It does not attempt to cache authenticated content, implement React
islands, or silently change route rendering.

## Static page

Use `russet::fragments::placeholder("/account/menu", "Account menu unavailable")`
to generate a safely escaped, inert placeholder. Render its returned HTML as
trusted application markup in a MiniJinja view or Laravel handler.

The produced markup is equivalent to:

```html
<div data-russet-fragment="/account/menu" aria-busy="true">Account menu unavailable</div>
```

A page remains useful with JavaScript disabled. The fetch target is an unprefixed
application path; the browser loader applies the published site's mount.

## Live Laravel handler

Register **a separate GET handler** for `/account/menu` that returns a trusted
HTML fragment rather than a whole document. Ensure that it:

- authenticates and authorizes every request independently;
- never changes state in response to a GET request;
- emits `Content-Type: text/html; charset=utf-8`;
- sets `Cache-Control: private, no-store` for user-specific output;
- applies the application's normal output escaping and CSP policy;
- is NOT selected for static export.

Do not rely on `ignore_link` for access control. Configure the hybrid host so
this route reaches the live Laravel handler.

## Browser enhancement

Load `packages/fragments/loader.js` as a browser module (copy or bundle it
with the application):

```js
import { mountFragments } from './fragments/loader.js'
const task = mountFragments()
await task.finished
// On navigation away before completion: task.abort()
```

The loader fetches only explicitly marked same-origin GET routes, includes
same-origin cookies, disallows redirects, requires HTML and leaves fallback
content intact on failure. It does not modify the document on import. Call it
again after an Inertia navigation for the new page's markers.

The server endpoint must return **trusted, escaped HTML**; the loader is not an
HTML sanitizer. Do not point it at third-party HTML or user-controlled markup.

## Known limits

- This is a narrow **HTML fragment** primitive, not SSR/streaming, a React
  component framework or server-side partial prerendering.
- The placeholder alone is not automatically registered as a MiniJinja helper.
- Live fragments are fetched after the initial static HTML loads, so layout
  shifts and progressive enhancement must be considered by the application.
- The first implementation has no configurable batching, retry or polling.
- A browser test with an actual Laravel live handler and deployed mount is still
  required before publishing this as a supported Russet feature.
