# Field notes

Run `cargo run -- russet:build` with Rust 1.99 or newer and Git. Commit the generated Cargo.lock. Preview with `cargo run --locked -- russet:serve --port 4400` and visit http://127.0.0.1:4400.

Edit data/site.toml and add posts under content/posts. Set APP_NAME and APP_URL in the environment before publishing. Run `cargo run --locked -- russet:check`, build again and deploy _site/ without its internal .russet-manifest.json.

For Docker, run `docker build --build-arg APP_URL=https://example.org -t notes .` and `docker run --rm -p 8080:8080 notes`. Use Dockerfile.node if you add package.json, package-lock.json and an assets script writing into public/.
