# Night sky

This Laravel Rust site uses React and Inertia for two pages and MiniJinja
for Markdown posts. Use Rust 1.99 or later, Node 24 and npm 11.10 or later.

## Build and preview

```sh
cargo generate-lockfile
npm install
export APP_URL=http://127.0.0.1:4400
npm run export
cargo run --release --locked -- russet:serve --port 4400
```

Open http://127.0.0.1:4400/. Select **Large text**, then **Moon**. The layout
keeps your setting. **First light** opens a separate HTML document. Edit
`content/posts/hello.md` to change it. The React pages live in `src/lib.rs`
and `resources/js/app.tsx`.

Commit `Cargo.lock` and `package-lock.json`. On a fresh checkout, use `npm ci`
instead of the first two commands.

## Write a Markdown post

```sh
cargo run --locked -- russet:make posts "Second light"
npm run render -- cargo run --release --locked -- russet:build --drafts
cargo run --release --locked -- russet:serve --drafts --port 4400
```

Open `/posts/second-light/` directly. The React navigation links are
hand-written. Edit `content/posts/second-light.md` and set `draft: false`
before the next `npm run export`. To customize new entries, add
`resources/stubs/russet/posts.md` with `title: {{ title }}`, `date: {{ date }}`
and `draft: {{ draft }}` on separate lines between `---` fences.

## Develop

Run `npm run dev` in one terminal. In another, run:

```sh
APP_ENV=local APP_DEBUG=true APP_URL=http://127.0.0.1:8000 \
  APP_KEY="base64:$(openssl rand -base64 32)" cargo run -- serve --port 8000
```

Open http://127.0.0.1:8000/. Stop Vite before exporting again.

## Publish

Set `APP_URL` to your public URL, including any path prefix. Run
`npm run render -- cargo run --release --locked -- russet:check --seo`,
then `npm run export`. Upload the contents of `_site/` except
`.russet-manifest.json`. Keep `build/` and `_russet/` with the HTML.

For a site at the domain root, you can instead run
`docker build --build-arg APP_URL=https://example.org -t reader .` and
`docker run --rm -p 8080:8080 reader`. Only Caddy and the static files ship.
