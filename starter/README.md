# Field notes

Run `cargo run -- russet:build` with Rust 1.99 or newer and Git. Commit the generated Cargo.lock. Preview with `cargo run --locked -- russet:serve --port 4400` and visit http://127.0.0.1:4400.

Edit `data/site.toml`, set the Atom title and author in `src/lib.rs`, and add posts under `content/posts`. Set `APP_URL` to your public URL. Run `cargo run --locked -- russet:check`, then `cargo run --locked -- russet:build`. Deploy `_site/` without its internal `.russet-manifest.json`.

## Write a post

```sh
cargo run --locked -- russet:make posts "Second light"
cargo run --locked -- russet:build --drafts
cargo run --locked -- russet:serve --drafts --port 4400
```

Open `/posts/second-light/`. Edit `content/posts/second-light.md` and
set `draft: false` when ready. Build again without `--drafts` to publish it.
To customize new posts, put a Markdown stub in `resources/stubs/russet/posts.md`.
Use `title: {{ title }}`, `date: {{ date }}` and `draft: {{ draft }}` on
separate lines between `---` fences. Add your Markdown below the closing fence.

## Docker

Run `docker build --build-arg APP_URL=https://example.org -t notes .` and `docker run --rm -p 8080:8080 notes`. Use Dockerfile.node if you add package.json, package-lock.json and an assets script writing into public/.
