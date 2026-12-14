# Personal site

Run these commands in this folder with Rust 1.99 or newer.

```sh
cp .env.example .env
cargo run --locked -- russet:check
cargo run --locked -- russet:build
cargo run --locked -- russet:serve --port 4400
```

Open <http://127.0.0.1:4400/>. Follow Blog to the second page, open the
checklist in Field notes, or browse the tag archive. Try a missing page
to see the custom 404. Stop the preview with Ctrl+C.

- `src/lib.rs` exports ordinary routes and three project slugs.
- `resources/views/` contains the shared layout, listing and article views.
- `content/blog/field-notes/` is a page bundle.
- `content/blog/upcoming.md` appears only in draft previews. Build and serve
  with `--drafts` on both commands to preview it in `_site-drafts/`.

Set `APP_URL` to your public address before building for deployment.
Upload the contents of `_site/` and hide the manifest as described in the
[deployment guide](https://russet.up.railway.app/docs/deployment/).

## React edition

Use the same checkout, content and `.env`. Install Node 24 and run:

```sh
npm ci
export APP_URL=http://127.0.0.1:4400/portfolio
npm run export
cargo run --locked -- russet:serve --port 4400
```

Open `/portfolio/projects/rust/`. Turn on **Large text**, then follow Blog
and Field notes. The button keeps its state across visits. Reload the article
with JavaScript disabled to read the same Markdown. The 404, downloads,
redirects and feeds use ordinary HTTP requests.

`npm run export` builds Vite assets and starts one local Inertia renderer
on port 13714. It stops the renderer after Cargo exits. Stop Vite first.
To test both editions, run `npx playwright install chromium` and `npm test`.
The tests replace `_site/` with test builds. Rebuild before deployment.

The browser dependency comes from `../../packages/inertia` in this checkout.
Only the React edition needs it. See [the integration guide](../../packages/inertia/README.md).
