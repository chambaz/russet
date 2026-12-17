# Validation and deployment

Use the actual public URL, including its mount. For example, for a template site at `https://example.org/notes`:

```sh
export APP_URL=https://example.org/notes
cargo run --locked -- russet:list
cargo run --locked -- russet:check --seo --json
cargo run --locked -- russet:build --timings
cargo run --locked -- russet:serve --port 4400
```

Run the project's asset build first. For Inertia use the renderer wrapper. Stop on a failed check and inspect the error before building.

## Read the results

- `list` identifies targets. A successful listing does not prove links work.
- `check` renders to temporary storage. Read the exit code and stdout together. For `broken_links`, start at `linked_from`, inspect `path` and verify any `suggestion` against the intended destination. SEO warnings alone do not fail the check.
- For a failure before rendering completes, look for `error.message`. If stdout is empty, inspect stderr for startup or argument errors.
- `build` replaces the output on success. After a failed build, the preview may still show the previous site. Fix the source rather than disabling strict link checks.

## Trace a mounted URL

For `/posts/hello/`, expect `_site/posts/hello/index.html` and a browser URL of `/notes/posts/hello/`. Use application paths in templates. Russet handles the prefix in exported HTML. Inspect URLs generated in browser scripts separately.

Open `http://127.0.0.1:4400/notes/posts/hello/`, refresh and follow a link home. Check canonical and feed URLs against the public origin. Test a missing URL for a real 404 response. For redirects, verify the destination including any query and fragment.

Publish the contents of the configured output directory at the mount. Exclude `.russet-manifest.json`. A static redirect page cannot set an HTTP status code. Configure host redirects when a 301 or 308 is required.

[Commands](https://www.russet.site/docs/commands/) · [Validation](https://www.russet.site/docs/validation/) · [Hosting](https://www.russet.site/docs/hosting/)
