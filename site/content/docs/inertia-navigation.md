---
title: Static navigation
description: Follow one page from a Laravel request to two files on a static host.
---

## One request, two files

In the [reader tutorial](/docs/inertia/), the build requests `/moon` through Laravel. The handler returns an `Article` page. The local Node renderer turns its props into HTML. Russet captures the same page object for navigation, checks that it matches the data in the HTML and writes both files:

```text
_site/
├── moon/index.html
└── _russet/inertia/moon/index.json
```

`/reader/` is the mount path in `APP_URL`. The host serves `_site/` at that path.

## Direct visit

Open `/reader/moon/?ref=demo#top`. The browser requests the HTML. The page already contains the Moon heading and a link home. React attaches event handlers to that existing markup. This step is called hydration.

`staticOptions()` checks for the `russet-static` marker in the exported document. It passes the initial page and a static HTTP client to Inertia. It adds the query to the initial page URL so hydration preserves it. Inertia handles the fragment. With a custom root ID, pass the same ID to `staticOptions(id)` and `createInertiaApp`.

## Visit through a Link

Open the home page, open the browser's Network tab and select **Moon**. Inertia asks its HTTP client for the next page. The client fetches `/reader/_russet/inertia/moon/index.json`. Inertia changes the page and browser history. The `Reader` layout stays mounted, so the button keeps its state.

Use `useRemember` from `@inertiajs/react` for state that belongs to a particular history entry, such as a typed filter. A shared layout instead keeps its state as you visit other pages that use the same layout.

## Choose the right URL

| Destination | Use |
|---|---|
| Another exported Inertia page | `<Link href={published(base, '/moon/')}>Moon</Link>` |
| MiniJinja page, download or live route | A normal `<a>` with the published URL |
| External site | A normal `<a>` with its full URL |
| Live API | A separate client, such as `fetch` |

Read `base` from `usePage<{ russet?: { base: string } }>().props.russet?.base ?? '/'`. Pass an application path to `published` even when its first segment matches the mount. With a base of `/reader/`, `/reader/help/` becomes `/reader/reader/help/`. Russet does not edit the links inside your browser bundle.

## Visit live Inertia pages

If static and live pages share one origin, component resolver and asset
build, replace `staticOptions()` on both kinds of page:

```tsx
import { hybridOptions } from 'russet-inertia'

createInertiaApp({
  serverHead: true,
  ...hybridOptions({ base: '/reader/', livePaths: ['/account'] }),
  resolve: name => pages[name],
})
```

Route `/reader/account` and its children to Laravel. Return mounted URLs
and serve full documents on direct visits. The original Inertia client
handles sessions, forms and partial reloads there. `/reader/accounting/`
still uses public JSON without cookies. A missing snapshot opens the
document. It never adds a route to the live list.

Keep private routes out of the export. Establish a live session before
submitting a protected form. Set `.encrypt_history(true)` on private
Inertia responses. Call `router.clearHistory()` in the logout link's
`onBefore` handler so Back cannot restore private props. For logout to a static page, return
`inertia::location("/reader/")` after invalidating the session. This sends
409 with `X-Inertia-Location` so the browser loads the document. An ordinary
302 would return static HTML to an Inertia request.

## What stays static

Queries and fragments change what a visitor sees, not which snapshot gets loaded. For `/archive/?q=Yosemite`, build one archive page, then read `q` in the browser to filter the records. Read browser-only values after hydration so the first render matches the HTML.

Static Inertia supports full public GET visits. Resolve the data before rendering. Do not depend on form submissions, partial reloads, deferred or live props, session history, flash messages or merge instructions. An optional prop omitted from the initial page cannot be requested later. Use a [live endpoint](/docs/hybrid/) when the answer depends on the visitor.

**All props are public**, including shared props and nested values. Inspect the HTML and JSON before publishing. Do not include private records, credentials or session data.

## When navigation falls back

If the JSON is missing, served as HTML, invalid or from an incompatible asset version, the client returns Inertia's `409` location response. Inertia opens the destination as a document. HTTP and HTTPS links outside the mount also use document navigation. If every click reloads the page, [check the response and deployment](/docs/guides/troubleshooting/#an-inertia-page-fails-to-render).

During [development](/docs/development/#develop-with-inertia), Laravel answers visits directly. The static client activates only on exported pages.
