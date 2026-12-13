# The release log

Run `APP_URL=http://127.0.0.1:8080 cargo run --locked -- russet:build` in this directory. Serve the result with `python3 -m http.server 8080 -d _site`.

Compare the two most recent stories in Atom with the complete RSS feed. The author key in each story resolves through `data/authors.toml`. The launch bundle includes the Russet website cover. Its template requests a WebP copy that the next build can reuse. Browse `/tags/publishing/` for the paginated topic archive.
