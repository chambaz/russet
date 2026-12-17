---
title: Troubleshooting
description: Find the source of a failed build or a missing page.
---

## A page is missing

Run `cargo run -- russet:list` and check the source and output path. Supply
concrete values for parameterised routes. For a missing article, check
`draft`, the publication date and the file extension. Compare with
`russet:list --drafts`. Restart the development server after adding a root
`index.md` to a path collection.

## A route reports the wrong source

Look for a registered application route with the same URL as the entry.
Move that route or change the collection permalink. If middleware rebuilds a
response, preserve its extensions. An ordinary page must return HTML with
status 200. The exported `/404.html` route may also return 404.

## A heading or image is missing

Run `russet:check`. Follow the referring page in the report. Check the
generated heading ID, including any numeric suffix. Relative links resolve
from the published page URL. Build CSS before publishing and keep generated
assets in a configured asset directory. For a prefix deployment, include the
prefix in `APP_URL` once and write application links without it.

## A file fails validation

Read the reported source filename. Check the YAML or TOML delimiters and
required fields, including those of any custom type. Drafts are parsed too.
If a link points to a draft, remove the link or publish the draft first.

## An Inertia page fails to render

For `SSR unavailable`, stop Vite and use the application's export script
instead of running Cargo alone. Check that port 13714 is free and the
component name matches the browser and server builds.

If each link reloads the document, inspect the request under
`_russet/inertia/`. Check the mount in `APP_URL`, the response type
(`application/json`) and the asset version. Some hosts return the home
page for a missing file. Disable that rewrite for navigation files.

| Symptom | What to check |
|---|---|
| `Missing script: "export"` or `build:ssr` | Copy both [npm scripts](/docs/inertia/#install-the-browser-and-build-tools) and run `npm install` in the directory containing `package.json`. |
| Cargo refuses `--locked` | Run `cargo generate-lockfile` for a new project. After an intentional dependency change, run `cargo check` and commit the updated lockfile. |
| `public/hot` blocks the build | Stop Vite. Remove the stale `public/hot` file only after the server stops. |
| `EADDRINUSE` on 13714 | Finish the other export first. The local renderer uses this port. |
| Assets return 404 under a prefix | Set `APP_URL` before building both bundles. Mount the output once and use `published` in React. |
| React reports a hydration mismatch | Compare the HTML with the first React render. Move reads of `window`, local storage and the current time out of the initial render. |
| A refresh drops the query | Use `russet-inertia` `0.3.0` and `...staticOptions()` in `createInertiaApp`. Rebuild and deploy the browser assets with the HTML. |
| A Docker build cannot find dependencies | Check the Docker context, lockfiles and `.dockerignore`. A dependency such as `file:../../packages/inertia` needs the repository; standalone apps should install the [published package](/docs/inertia/). |

## The output cannot be replaced

Check that another build is not using the same directory. Russet will not
replace a nonempty directory without a recognised manifest. Choose an empty
output location and inspect existing files before moving anything.

If a process was interrupted between renames, look next to the output for a
`.russet-backup-*` directory containing `previous/`. Stop other builds, keep
a copy, verify its manifest and pages, and restore that directory to the
missing output path. If an output already exists, inspect both copies first.
A normal rendering or validation failure needs no recovery.
