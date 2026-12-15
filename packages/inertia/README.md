# Static Inertia for Laravel Rust

This release candidate targets Russet `0.1.0-rc.6`. Install it with
`npm install --save-exact russet-inertia@0.1.0-rc.2`. Use Node 24 for builds.

The [portfolio](https://github.com/chambaz/russet/tree/v0.1.0-rc.6/examples/personal-site) runs with Laravel Rust 0.3,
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
[the example middleware](https://github.com/chambaz/russet/blob/v0.1.0-rc.6/examples/personal-site/src/lib.rs).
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
MiniJinja view. Other names fail the build.
The field selection includes all nested
values of each selected field. Keep raw Markdown HTML disabled for untrusted input.

**Every prop is public**, including shared props. Project only the fields
readers need. Do not share sessions, CSRF tokens, secrets or private records.
Use eager or resolved lazy values. Optional props omitted on the first request
are unavailable. Use ordinary links to live routes and a separate client for APIs.

## Browser and deployment

Use `http: staticClient()` in `createInertiaApp`. The client activates only
in exported documents. For development run Vite and the Laravel application
with its `inertia` feature. The normal HTTP client handles live requests.
Build links with `published(props.russet?.base ?? '/', '/blog/')`.
Always supply an application path, even when its first segment matches the mount.
Use `Link` only for full GET visits between exported Inertia pages.
Queries change the visible URL, not the selected snapshot.

Define `build:ssr` as `vite build && vite build --ssr` in your npm scripts.
Set `APP_URL` before running `node node_modules/russet-inertia/export.mjs --release`.
Pass `--features inertia` if your app gates the integration behind that feature. A missing
renderer, a client-only response or a changed bootstrap stops publication.
If the build reports a link outside the mount, check the Vite asset base and
the React URL helper. Use `ignore_link` only for intentional live destinations.

Deploy HTML and `_russet/inertia/` together with the public assets. Exclude
the private `.russet-manifest.json`. Serve JSON as `application/json`.
Revalidate HTML and JSON on each deployment. Cache fingerprinted assets
immutably and keep old chunks during rollout. A missing or stale page file
causes a document visit. The host needs no Laravel or Node process.
