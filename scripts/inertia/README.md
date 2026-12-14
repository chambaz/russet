# Inertia compatibility probe

Run `bash scripts/inertia/run.sh` on Linux with Rust, Node 24+, Python 3.11+, Git, curl and Chromium. Set `CHROMIUM_PATH` if the binary is not `chromium`. The renderer needs port 13714. The script downloads the pinned inputs, builds in a temporary directory and removes it on exit.

This experiment applies `russet.patch` to the published RC4 archive and `skeleton.patch` to [Laravel's application skeleton](https://github.com/laravel/rust/tree/dba6abd42c380021c57457c77e37c9b1178c62de). The patches are test fixtures. They do not change the installed package or add a public API.

## Findings

- Laravel Rust 0.3.0, Inertia 3.8.0 and React 19.3.0 work together on a plain static host. Keep the skeleton's Vite plugin, `serverHead` and web middleware. Use an application key and memory sessions and cache for public builds.
- `configure` can set the page URL before SSR. In `root_view`, `RootPage::page()` matches the serialized bootstrap data. Check `RootPage::ssr()` on every render: a stopped renderer otherwise returns client-only HTML. One task-local slot per request keeps concurrent pages separate.
- Provider routes registered with `routes()` skip the skeleton's `web` middleware. Register the Inertia collection through `web()` instead. Laravel preserves `ExportSource` on the final response. No second route request or change to source checks is necessary.
- `APP_URL` alone does not mount assets. `ASSET_URL=/demo` handles the dynamic Vite chunks. The Rust helper still generates `/build/` links. Adapt only its generated tags in the root view. Inspect the final SSR document without rewriting React links again. Use Laravel `head::merge` for both the initial and subsequent titles.
- `createInertiaApp` accepts the public `http` option. An ordinary GET for static page JSON with a synthetic `x-inertia` response header is enough for the tested visits. The web server needs no header rules.

The probe fixes the mount at `/demo/`, uses one article component and supports only successful full-page GET visits. It does not provide a reusable client, general URL mapping, live development support or a public prop policy. Replace the two patches with the real integration and its consumer fixture when those APIs exist.
