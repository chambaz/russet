# Static Inertia for Laravel Rust

Use this package with Russet `0.3.0` and Inertia `3.8`. Install it with
`npm install --save-exact russet-inertia@0.3.0`. Use Node 24 for builds.

With the Russet 0.3.0 CLI, run `russet new reader --inertia`. In `reader/`,
run `cargo generate-lockfile`, `npm install` and `npm run export`. To add a
Markdown draft, run `cargo run --locked -- russet:make posts "Second light"`.
See the starter README for draft previews and the
[migration notes](https://github.com/chambaz/russet/blob/v0.3.0/CHANGELOG.md#030)
for existing sites.

Follow [Build your first Inertia site](https://www.russet.site/docs/inertia/)
for a complete Laravel app, Vite configuration, npm scripts and React layout.

The [portfolio](https://github.com/chambaz/russet/tree/main/examples/personal-site) runs with Laravel Rust 0.3,
Inertia 3.8 and React 19. Its Cargo-only edition uses MiniJinja. The `inertia`
feature selects React for the public pages and keeps the same route list.

## Server

Enable the `inertia` feature on Russet and Laravel Rust. Register the provider
and call `.inertia(true)` on `RussetConfig`. Select public GET routes with
`.route()` or `.routes_from()`. Use `routing.web()` for Inertia routes.
Append the Inertia middleware once to the web group.

In the middleware, return `russet::inertia::configure(config)` from `configure`.
Call `russet::inertia::capture(page)?` before rendering the root view.
Use `russet::inertia::vite` for the asset tags as in
[the example middleware](https://github.com/chambaz/russet/blob/v0.3.0/examples/personal-site/src/lib.rs).
Keep `{{ inertia_head }}` and `{{ inertia }}` in the root template.
Laravel owns page titles with `serverHead: true`.

For Markdown, use `.inertia("Post")`, `.index_inertia("/blog/", "Blog")`
and `.taxonomy(Taxonomy::new("tags").inertia_views("Tags", "Tag"))`.
The entry receives `page` and rendered `content`. A bundle image in Markdown
uses its relative filename. The publisher resolves it before SSR.
Use `.inertia_fields(["photo", "minutes"])` to expose selected fields from
typed or untyped front matter under `page.data` and each listing summary's `data`.
Use `.template("record").inertia_template("Plate")` to opt in only entries
with `template: Plate`. Omit `template` or set `template: record` for the
MiniJinja view. The two methods work in either order and require distinct names.
For a fixed renderer, the last call to `.template()` or `.inertia()` wins.
Feeds and dedicated bundle routes skip web middleware. A `{path}` wildcard
serves entries and downloads through the same middleware.
The field selection includes all nested
values of each selected field. Keep raw Markdown HTML disabled for untrusted input.

**Every prop is public**, including shared props. Project only the fields
readers need. Do not share sessions, CSRF tokens, secrets or private records.
Use eager or resolved lazy values. Optional props omitted on the first request
are unavailable. Use ordinary links to live routes and a separate client for APIs.

## Hybrid static/live Inertia navigation (experimental)

For applications that serve static exports alongside live Laravel Inertia routes on
one origin, opt in to a single hybrid transport on **both** kinds of page:

```tsx
import { hybridOptions } from 'russet-inertia'

createInertiaApp({
  serverHead: true,
  ...hybridOptions({ base: '/', livePaths: ['/account', '/dashboard'] }),
  resolve: (name) => pages[name],
})
```

The exported part of the application still uses Russet's pre-rendered HTML and
credential-free JSON files. Live route prefixes delegate to the original Inertia
HTTP client, preserving session credentials, partial reloads, redirects, version
checks and form writes. Unknown paths remain static and use a full document visit
when no export exists. For a mounted site, pass `base: '/demo/'`; `livePaths`
remain Laravel application paths without the mount.

Use this adapter only when the **same component resolver and asset build** work
on both kinds of page. Set it up before Inertia installs the HTTP client. Static
navigation validates the asset version against the initial page; if the live and
static deployments have different asset versions, it falls back to a document
navigation. Live routes must provide full Inertia documents for direct visits.
Ensure the routing proxy sends those paths to Laravel before the static fallback.
Use plain, unencoded prefixes below `/`. `/account` includes `/account/edit`
but excludes `/accounting`. Only send writes and partial reloads to live paths.
Use ordinary links for external sites. Live redirects should end on live routes.
On a mounted site, return mounted URLs in live responses and redirects, and
serve the same Vite build at `/build/` for Laravel's live asset tags.

This is an opt-in feature, not a fallback to an arbitrary live route: listing a
live prefix grants it ordinary authenticated Inertia requests. Keep the list
small, do not include static routes under a live prefix, and never include a
private route in Russet's exported targets.
Use `Cache-Control: private, no-store` for personalized responses. History
and prefetch can retain page props in the browser. Use Inertia's history
controls on logout and avoid prefetching private pages. If the first visit
is static, load a live page to establish the session before a protected POST.

See `examples/personal-site/examples/hybrid.rs` for a session-backed reader
profile. `python3 hybrid.py` in the example builds a mounted site and checks
the round trip in Chromium with a real Laravel server.

## Browser and deployment

Use `...staticOptions()` in `createInertiaApp` instead of `http: staticClient()`.
This sets both `page` and `http` so direct visits and refreshes keep the query
string. If you use a custom root ID, pass it to `staticOptions(id)`.
The client activates only
in exported documents. For development run Vite and the Laravel application
with its `inertia` feature. The normal HTTP client handles live requests.
Build links with `published(props.russet?.base ?? '/', '/blog/')`.
Always supply an application path, even when its first segment matches the mount.
Use `Link` only for full GET visits between exported Inertia pages.
HTTP and HTTPS visits outside the mount open as full documents, without a JSON request.
Queries change the visible URL, not the selected snapshot.

Define `build:ssr` as `vite build && vite build --ssr` in your npm scripts.
Set `APP_URL` before running `node node_modules/russet-inertia/export.mjs --release`.
The exporter replaces `ASSET_URL` with the path from `APP_URL` so Vite chunks
and server-rendered tags use the same base. For `https://example.org/demo/`,
that path is `/demo`. The exporter does not support a separate CDN origin.
Pass `--features inertia` if your app gates the integration behind that feature. A missing
renderer, a client-only response or a changed bootstrap stops publication.
If the build reports a link outside the mount, check the Vite asset base and
the React URL helper. Use `ignore_link` only for intentional live destinations.

Deploy HTML and `_russet/inertia/` together with the public assets. Exclude
the private `.russet-manifest.json`. Serve JSON as `application/json`.
Revalidate HTML and JSON on each deployment. Cache fingerprinted assets
immutably and keep old chunks during rollout. A missing or stale page file
causes a document visit. The host needs no Laravel or Node process.
