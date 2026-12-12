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

- `src/main.rs` exports ordinary routes and three project slugs.
- `resources/views/` contains the shared layout, listing and article views.
- `content/blog/field-notes/` is a page bundle.
- `content/blog/upcoming.md` appears only in draft previews. Build and serve
  with `--drafts` on both commands to preview it in `_site-drafts/`.

Set `APP_URL` to your public address before building for deployment.
Upload the contents of `_site/` and hide the manifest as described in the
[deployment guide](https://russet.up.railway.app/docs/deployment/).
