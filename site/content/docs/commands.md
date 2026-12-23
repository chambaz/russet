---
title: Commands
description: The site commands and their options.
---

Run Russet commands with the [Laravel CLI](https://laravel.com/rust/docs/installation#installing-the-laravel-cli), such as `laravel russet:build`. Without the CLI, run them with Cargo from the application root, such as `cargo run -- russet:build`. In a workspace, change into the application directory first so relative paths resolve there.

## Choose the command

| Task | From the project root |
|---|---|
| Create a project (from its parent directory) | `russet new notes` after [installing the CLI](/docs/installation/) |
| [Create a Markdown draft](/docs/creating-content/) | `cargo run -- russet:make posts "Hello World"` |
| Develop against Laravel | `cargo run -- serve --port 8000` |
| Inspect routes and crawl results | `cargo run -- russet:list` |
| Check links and metadata | `cargo run -- russet:check --seo` |
| Build with timings | `cargo run --release --locked -- russet:build --timings` |
| Inspect a refresh | `cargo run -- russet:revalidate /products/red/ --dry-run` |
| Preview the files | `cargo run -- russet:serve --port 4400` |

The table assumes a template site with a lockfile. For an Inertia site, `list`, `check` and `build` need the renderer. `serve` only reads files.

## russet:build

Builds the site and replaces the output folder.

```shell
laravel russet:build [--drafts] [--timings] [--json]
```

- `--drafts` includes drafts and future-dated entries, and writes to `_site-drafts/`.
- `--timings` shows each phase and the total in milliseconds. Validation includes any HTML scans after tasks.
- `--json` writes a single report to stdout instead of the timing table. It includes `targets`, `assets`, `collections`, `timings_ms`, `broken_links` and `seo_warnings`. `seo_warnings` is empty for a build, because only `russet:check --seo` runs the audit. Status messages go to stderr. Check the exit code: a failed build may have no report.

A failed render or broken internal link leaves the previous output in place. Use `fail_on_broken_links(false)` to publish with warnings. This setting only affects broken links.

The build and check summaries count each export target once. HTML pages include the custom `404.html`. Redirects have a separate count even though they use HTML files. Feeds are the configured collection feeds. Other files include JSON, CSV and non-HTML bundle files. Assets are counted separately. The target count excludes the sitemap, manifest and extra files written by build tasks.

## russet:revalidate

```shell
laravel russet:revalidate <path> [--dry-run]
```

On Linux, [configure independent pages](/docs/routes/#refresh-an-independent-page)
and run a full build first. Supply one canonical path without the deployment
prefix. `--dry-run` prints JSON with `rebuild` and `reuse` lists. Omit it to
publish. For Inertia, run the refresh with the renderer and the same asset build.
Both full builds and refreshes lock the output before content discovery.

## russet:check

Renders every page in a temporary folder, and changes nothing.

```shell
laravel russet:check [--drafts] [--timings] [--json] [--seo]
```

It fails if a page fails to render, or if a page has a broken link. Run it in CI.

`--timings` and `--json` work as for builds. `--seo` reads the final HTML of pages eligible for the sitemap. It warns about missing titles, descriptions and canonical URLs, and repeated titles or canonical URLs. Warnings identify the affected pages and do not change the exit code. For example, `laravel russet:check --seo --json > report.json` saves the warnings and timings.

## Check an Inertia export

With the [reader scripts](/docs/inertia/#what-the-scripts-run), run `npm run export` to build. To inspect pages, run `npm run render -- cargo run --release --locked -- russet:list`. Substitute `russet:check --seo` to audit the output.

In the repository's React portfolio,
use `npm run export` for a build. For a check, run this from `examples/personal-site/`:

```shell
node node_modules/russet-inertia/export.mjs cargo run --locked --features inertia -- russet:check --timings
```

The script builds the assets, starts the renderer and stops it after the
command. The JSON report counts navigation files in `inertia_pages` and
their total size in `inertia_bytes`. They do not increase `targets`.

## russet:list

Lists the pages that a build publishes, with their source and their output file.

```shell
laravel russet:list [--drafts] [--json]
```

```text
/            registered      index.html
/blog/       collection:blog blog/index.html
/blog/hello/ markdown:blog   blog/hello/index.html
/old/        registered      old/index.html  -> /new/
```

It warns about broken links and renders every page, so it also shows redirects and pages that a crawl finds.

## JSON output

`--json` writes one result to stdout. Human diagnostics go to stderr. `--timings` does not add a second result. Keep application logging off stdout. npm, Vite and SSR wrappers can print their own output, so capture the inner command's stdout separately.

| Command | Result and exit status |
| --- | --- |
| `russet:build` | A report and status 0 after publication, including when broken links are warnings. Strict rejection returns a nonzero status and an error object. |
| `russet:check` | A completed report even if links are broken. Broken links give a nonzero status. SEO warnings alone give status 0. |
| `russet:list` | An array in canonical path order, or `[]`. A completed listing returns 0 even with broken links. |

Build and check return counts in `targets`, `assets` and `collections`, arrays in `broken_links` and `seo_warnings`, and milliseconds in `timings_ms` for `discovery`, `markdown`, `planning`, `rendering`, `writing`, `validation`, `tasks` and `total`. Inertia builds also report `inertia_pages` and `inertia_bytes`. The [writer fields](/docs/configuration/#background-writes) look like this:

```json
{
  "render_concurrency": 4,
  "page_writer": {"mode": "parallel", "workers": 2, "reason": null}
}
```

`russet:list --json` lists individual targets. Paths are relative to the application or output directory. Use `--drafts` to include unpublished entries. The redirect destination is a string or `null`.

```json
[
  {"request_path":"/about","canonical_path":"/about/","output_path":"about/index.html","source":"route","redirect":null,"noindex":false}
]
```

## russet:serve

Serves the output folder, to preview a build.

```shell
laravel russet:serve [--port 8080] [--host 127.0.0.1] [--drafts]
```

It serves `404.html` for a missing page. It listens on `127.0.0.1` by default; use `--host 0.0.0.0` only to preview from another device. To work on the site, run the application server instead. See [Development](/docs/development/).
