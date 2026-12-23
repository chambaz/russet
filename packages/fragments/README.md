# Live HTML fragments

Publish the page and its fallback as static HTML. Send only the request for
the live region to Laravel. For example, a reading list can show saved posts
from the current session without putting them in the export.

```html
<html lang="en" data-base-path="{{ site.base_path }}">
  <head><script type="module" src="/reading.js"></script></head>
  <body>
    <section aria-label="Saved posts" aria-live="polite">
      {{ live_fragment("/account/list", "Your saved posts are unavailable.") }}
    </section>
    <a href="/blog/">Browse all posts</a>
  </body>
</html>
```

The MiniJinja helper calls `russet::fragments::placeholder`. Both arguments
are plain text. Use a literal application path without the mount, percent
escapes, spaces, dot segments, query or hash. Reserve enough space for the
result. The fallback stays readable without JavaScript or a live server.

## Serve the loader

The crate includes the ES module as `russet::fragments::LOADER`. Serve it at
`/fragments.js` with `Content-Type: text/javascript`. Export that route and
your entry point `/reading.js` with `site.route(...)`. In `reading.js`:

```js
import { mountFragments } from './fragments.js'

let task = mountFragments()
window.addEventListener('pagehide', () => task.abort())
window.addEventListener('pageshow', event => {
  if (event.persisted) task = mountFragments()
})
```

`mountFragments(root, { base })` scans descendants once. The defaults are
`document` and the `data-base-path` above (or `/`). The base must start and
end with `/`. The loader skips busy and loaded nodes. `task.finished` settles
after all attempts. `task.abort()` cancels pending work, restores fallbacks
and permits a fresh mount. Call it before a session change or component
unmount. For Inertia, mount in a page effect and return `task.abort` for
cleanup. Give the loader its own container outside React-managed children.

## Serve the live response

Route the mounted `/account/list` to a live `web` GET handler. Keep it out
of the export and any shared cache. Authorize each request, read the session
without changing it, and render an escaped partial. Return 401 or 403 when
access ends. `ignore_link` does not enforce access control.

Return HTTP 200 with these headers:

```http
Content-Type: text/html; charset=utf-8
X-Russet-Fragment: 1
Cache-Control: private, no-store
```

The marker distinguishes a fragment from a login page or a host fallback.
Only use trusted templates and trusted marker paths. The loader inserts
HTML without sanitizing it. Apply your normal CSP, allow same-origin scripts
and connections, and limit the number of markers in each page.

Each request sends same-origin cookies, bypasses the HTTP cache and rejects
redirects. A timeout (10 seconds), invalid UTF-8, a body over 256 KiB or
another failure leaves the fallback in place. Listen for the bubbling
`russet:fragment-loaded` and `russet:fragment-error` events. Call
`mountFragments` again to retry failed nodes.

See `examples/personal-site/examples/fragments.rs`. From `examples/personal-site`,
copy `.env.example` to `.env`, run `npm ci` and `npx playwright install chromium`,
then run `python3 fragments.py` to test a mounted export and a live session.
