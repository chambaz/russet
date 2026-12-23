# Validation and deployment

Build the project's assets first. For Inertia, run `russet:list`, `russet:check` and `russet:build` through the renderer wrapper. For MiniJinja, use the following commands with the actual public URL, including its mount:

```sh
export APP_URL=https://example.org/notes &&
cargo run --locked -- russet:list &&
cargo run --locked -- russet:check --seo --json &&
cargo run --locked -- russet:build --timings &&
cargo run --locked -- russet:serve --port 4400
```

## Read the results

For a checkout with `RussetConfig::revalidation`, inspect `russet:revalidate /path/ --dry-run` before a single-host Linux refresh. List only independent public routes. Use a full build and a new release ID for shared changes. Keep the build and refresh in the same lock directory.

- `list` identifies targets. A successful listing does not prove links work.
- `check` renders to temporary storage. Read the exit code and stdout together. For `broken_links`, start at `linked_from`, inspect `path` and verify any `suggestion` against the intended destination. SEO warnings alone do not fail the check.
- For a failure before rendering completes, look for `error.message`. If stdout is empty, inspect stderr for startup or argument errors.
- `build` replaces the output on success. After a failed build, the preview may still show the previous site. Fix the source rather than disabling strict link checks.

## Trace a mounted URL

For `/posts/hello/`, expect `_site/posts/hello/index.html` and a browser URL of `/notes/posts/hello/`. Use application paths in templates. Russet handles the prefix in exported HTML. Inspect URLs generated in browser scripts separately.

Open `http://127.0.0.1:4400/notes/posts/hello/`, refresh and follow a link home. Check canonical and feed URLs against the public origin. Test a missing URL for a real 404 response. For redirects, verify the destination including any query and fragment.

Publish the contents of the configured output directory at the mount. Exclude `.russet-manifest.json`. A static redirect page cannot set an HTTP status code. Configure host redirects when a 301 or 308 is required.

[Commands](https://www.russet.site/docs/commands/) · [Validation](https://www.russet.site/docs/validation/) · [Hosting](https://www.russet.site/docs/hosting/)
