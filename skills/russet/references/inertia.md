# Inertia

For a new React site, use `russet new reader --inertia`. In `reader/`, run `cargo generate-lockfile`, `npm install` and `npm run export`. For an existing site, inspect `package.json`, the Vite entries and the renderer script. Match `russet-inertia` to the `russet` crate version and enable the crate's `inertia` feature.

## Check the generated starter

Set the final `APP_URL` before building the browser bundle and exporting. In a clean checkout with lockfiles:

```sh
npm ci
npm run render -- cargo run --release --locked -- russet:check --seo
npm run export
```

The wrapper runs the renderer while Laravel requests the pages. Its logs can mix with command output. Keep private data out of page props: the export publishes them.

## Hybrid visits

When the installed adapter exports `hybridOptions`, use it on both static and live pages with the same asset build. Pass the mounted base and unprefixed live paths. Keep private routes out of the export. Use `inertia::location` to redirect a live request to static HTML.

## Direct visit works but navigation fails

1. For `/moon/`, inspect both `_site/moon/index.html` and `_site/_russet/inertia/moon/index.json`. Serve both under the same mount. Verify the JSON request returns JSON, not a fallback HTML document.
2. Check that the browser entry uses `staticOptions()` from `russet-inertia`. For a custom root ID, use the same ID in `staticOptions(id)` and `createInertiaApp`.
3. Use Inertia `Link` for exported Inertia destinations. Pass the base from `usePage().props.russet?.base ?? '/'` and an application path to `published(base, '/moon/')`. Use a normal anchor for MiniJinja pages, downloads and live routes.
4. Follow a link, go back, refresh a deep URL with a query and fragment, then disable JavaScript and verify the initial HTML. A direct visit tests the HTML; an Inertia visit tests the JSON and layout state.

[React starter](https://www.russet.site/docs/inertia/) · [Static navigation](https://www.russet.site/docs/inertia-navigation/)
