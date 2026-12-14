---
title: Extending
description: Route providers, build tasks and builds from code.
---

## Route providers

A route provider returns the paths of pages that are known only at build time, such as one page for each row of a table. See [Export routes](/docs/routes/#routes-with-parameters).

```rust
#[async_trait::async_trait]
pub trait RouteProvider: Send + Sync {
    async fn paths(&self, app: &Application) -> Result<Vec<String>>;
}
```

Route providers, search providers and build tasks all run in a Laravel scope. Use `let network = laravel::resolve::<Network>().await?;` to get an application service. During export, each sees the same content snapshot, including the draft setting.

## Build tasks

A build task adds a step to the build, such as a search index or redirect rules for a host.

Run `cargo add async-trait` if the application does not already depend on it. To migrate a task from RC2, add `#[async_trait::async_trait]` to the implementation and change `fn run` to `async fn run`. Existing checks and file writes can stay synchronous.

```rust
use russet::{BuildContext, BuildStage, BuildTask, Result};

pub struct Robots;

#[async_trait::async_trait]
impl BuildTask for Robots {
    fn name(&self) -> &str {
        "robots"
    }

    fn stage(&self) -> BuildStage {
        BuildStage::BeforePublish
    }

    fn modifies_html(&self) -> bool {
        false
    }

    async fn run(&self, context: &BuildContext<'_>) -> Result<()> {
        std::fs::write(context.staging.join("robots.txt"), "User-agent: *\n")?;
        Ok(())
    }
}

config.section_mut::<RussetConfig>().build_task(Robots);
```

| Stage | When it runs |
|---|---|
| `BeforeRender` | Before the first page. The staging folder is empty. |
| `AfterRender` | After all pages and feeds, before the files of `public/` and the sitemap. |
| `BeforePublish` | After all files, before the output is replaced. |

`BuildContext` has:

| Field | Value |
|---|---|
| `config` | The `RussetConfig`. |
| `content` | The content repository of the build. |
| `plan` | The export targets. |
| `staging` | The folder that becomes the output. Write files here. |
| `base` | The base folder of the application. Resolve your paths from it. |
| `publishing` | `true` for `russet:build`, `false` for `russet:check` and `russet:list`. |

A task that returns an error fails the build, and the output does not change. Use `publishing` to skip slow work, such as a search index, in a check.

By default Russet reads staged HTML again after tasks run, before it generates the sitemap and after `BeforePublish` tasks. This includes new HTML files. Tasks must write published URLs with the deployment prefix. The final check does not rewrite files or run another crawl.

Return `false` from `modifies_html` only for tasks that never add, edit, rename or delete HTML. Examples include checks and JSON exports. If all tasks in a phase make this guarantee, Russet can reuse links and IDs from rendering. It still checks for missing outputs and symlinks. Copied HTML still requires inspection.

Russet also checks HTML copied from asset folders and page bundles. Use published URLs in these files. Change `noindex` in `AfterRender` so the sitemap and manifest agree. With sitemap generation enabled, a change to `noindex` in `BeforePublish` fails the build.

## Builds from code

`BuildService` runs a build or a check from Rust, for example in a test:

```rust
use russet::{BuildOptions, BuildService};

let report = BuildService.check(&app, &BuildOptions::default()).await?;
assert!(report.broken_links.is_empty());
```

`build` publishes and `check` does not. Both return a `BuildReport` with the pages, the number of assets, the broken links and the time. The Rust `check` method returns broken links in the report so callers can inspect all failures. The CLI exits unsuccessfully when that list is nonempty.

Use `report.elapsed` for the full duration. The fields of `report.timings`
measure discovery, Markdown, planning, rendering, writing, validation and tasks.
Setup contributes to elapsed time separately.

Each request in a build receives the same content snapshot. Pass a clone of
the repository to any independent Tokio task that needs it, since task-local
state belongs to the current task.
