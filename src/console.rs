//! The `russet:*` console commands.
use crate::{
    BrokenLink, BuildError, BuildOptions, BuildService, ExportSource, ExportTarget, RussetConfig,
    paths::is_page, publish::MANIFEST, site::SiteUrl,
};
use laravel::{
    Application,
    console::{Console, command},
};
use std::net::{IpAddr, SocketAddr};
use tower_http::services::{ServeDir, ServeFile};

/// Shows the paths that the configuration exempts from crawling and link validation.
fn report_exemptions(app: &Application, console: &mut Console) {
    let (exact, prefixes) = app.config().section::<RussetConfig>().link_exemptions();
    if !exact.is_empty() || !prefixes.is_empty() {
        console.info(format!("Link exemptions {exact:?}, subtrees {prefixes:?}"));
    }
}

fn report_error(console: &mut Console, error: BuildError, json: bool) -> laravel::Error {
    if json {
        let mut result =
            serde_json::json!({"error": {"code": "build_failed", "message": error.to_string()}});
        if let BuildError::BrokenLinks(links) = &error {
            result["error"]["code"] = "broken_links".into();
            result["broken_links"] = serde_json::json!(links);
        }
        console.line(result.to_string());
    }
    if let BuildError::BrokenLinks(links) = &error {
        report_broken_links(console, links);
        return laravel::Error::msg(format!(
            "{}. The previous output has not been changed",
            count(links.len(), "broken link")
        ));
    }
    error.into()
}

fn writer_summary(writer: crate::PageWriterReport) -> String {
    use crate::InlineReason::*;
    let reason = match writer.reason {
        Some(Serial) => "serial rendering",
        Some(SmallPlan) => "fewer than 64 targets",
        Some(CustomTasks) => "custom tasks",
        Some(Crawl) => "crawling enabled",
        Some(Inertia) => "Inertia enabled",
        Some(IncompatiblePath) => "incompatible output path",
        Some(WorkerStartFailed) => "could not start workers",
        Some(LargeBuffer) => "large buffer",
        None => return format!("Parallel ({})", count(writer.workers, "worker")),
    };
    if writer.workers > 0 {
        format!(
            "Parallel ({}), then inline ({reason})",
            count(writer.workers, "worker")
        )
    } else {
        format!("Inline ({reason})")
    }
}

fn diagnostics(console: &mut Console, report: &crate::BuildReport, timings: bool, json: bool) {
    for warning in &report.seo_warnings {
        console.warn(warning);
    }
    if !timings && !json {
        return;
    }
    let t = &report.timings;
    let phases = [
        ("discovery", t.discovery),
        ("markdown", t.markdown),
        ("planning", t.planning),
        ("rendering", t.rendering),
        ("writing", t.writing),
        ("validation", t.validation),
        ("tasks", t.tasks),
        ("total", report.elapsed),
    ];
    if json {
        let ms: std::collections::BTreeMap<_, _> = phases
            .into_iter()
            .map(|(name, time)| (name, time.as_secs_f64() * 1000.0))
            .collect();
        let report_json = serde_json::json!({
            "targets": report.targets.len(),
            "assets": report.assets,
            "collections": report.collections,
            "timings_ms": ms,
            "render_concurrency": report.render_concurrency,
            "page_writer": report.page_writer,
            "broken_links": report.broken_links,
            "seo_warnings": report.seo_warnings,
        });
        #[cfg(feature = "inertia")]
        let report_json = {
            let mut value = report_json;
            value["inertia_pages"] = report.inertia_pages.into();
            value["inertia_bytes"] = report.inertia_bytes.into();
            value
        };
        console.line(report_json.to_string());
    } else {
        console.line(format!(
            "Render concurrency   {}",
            report.render_concurrency
        ));
        console.line(format!(
            "Page writer          {}",
            writer_summary(report.page_writer)
        ));
        #[cfg(feature = "inertia")]
        if report.inertia_pages > 0 {
            console.line(format!(
                "Inertia: {} pages, {} bytes of JSON",
                report.inertia_pages, report.inertia_bytes
            ));
        }
        for (name, time) in phases {
            console.line(format!(
                "{name:<12} {:>9.2} ms",
                time.as_secs_f64() * 1000.0
            ));
        }
    }
}

fn report_broken_links(console: &mut Console, links: &[BrokenLink]) {
    for link in links {
        let missing = if link.path.contains('#') {
            "heading"
        } else {
            "page or file"
        };
        console.warn(format!(
            "Broken link: {} links to missing {missing} {}",
            link.linked_from, link.path
        ));
        if let Some(suggestion) = &link.suggestion {
            console.warn(format!("  Did you mean {suggestion}?"));
        }
    }
}

/// Refresh one opted-in public page, or list affected paths with --dry-run.
#[command("russet:revalidate")]
pub async fn revalidate(
    app: &Application,
    console: &mut Console,
    path: String,
    #[arg(long)] dry_run: bool,
) -> laravel::Result<()> {
    if dry_run {
        let plan = BuildService.impact(app, &path).await?;
        console.line(serde_json::to_string_pretty(&plan)?);
    } else {
        let report = BuildService
            .revalidate(app, &path)
            .await
            .map_err(|e| report_error(console, e, false))?;
        console.success(format!("Refreshed {path} and dependent outputs"));
        if let Some(dir) = report.retained_output {
            console.warn(format!(
                "Could not verify the previous output. Inspect {}.",
                dir.display()
            ));
        }
    }
    Ok(())
}

/// Build the static site.
#[command("russet:build")]
pub async fn build(
    app: &Application,
    console: &mut Console,
    #[arg(long)] drafts: bool,
    #[arg(long)] timings: bool,
    #[arg(long)] json: bool,
) -> laravel::Result<()> {
    report_exemptions(app, console);
    let options = BuildOptions::default().with_drafts(drafts);
    let report = BuildService
        .build(app, &options)
        .await
        .map_err(|e| report_error(console, e, json))?;
    report_broken_links(console, &report.broken_links);
    diagnostics(console, &report, timings, json);
    let site = SiteUrl::parse(&app.config().app.url)?;
    if site.is_local() {
        console.warn(format!(
            "APP_URL is {}. The sitemap, feeds and absolute links use this URL. Set APP_URL to the public URL of the site before you deploy",
            site.as_str()
        ));
    }
    if !json {
        console.success(format!("Published {}", target_summary(&report.targets)));
        console.info(format!(
            "{}, {} → {} in {} ms",
            count(report.collections, "collection"),
            count(report.assets, "asset"),
            report.output.display(),
            report.elapsed.as_millis()
        ));
    }
    Ok(())
}

fn target_summary(targets: &[ExportTarget]) -> String {
    let (mut pages, mut redirects, mut feeds, mut other) = (0, 0, 0, 0);
    for target in targets {
        if target.redirect.is_some() {
            redirects += 1;
        } else if matches!(target.source, ExportSource::Feed { .. }) {
            feeds += 1;
        } else if is_page(&target.output_path) {
            pages += 1;
        } else {
            other += 1;
        }
    }
    format!(
        "{} ({}, {}, {}, {})",
        count(targets.len(), "target"),
        count(pages, "HTML page"),
        count(redirects, "redirect"),
        count(feeds, "feed"),
        count(other, "other file"),
    )
}

/// `count` and `noun`, with the plural form of `noun` if `count` is not 1.
fn count(count: usize, noun: &str) -> String {
    match count {
        1 => format!("1 {noun}"),
        count => format!("{count} {noun}s"),
    }
}

/// List the pages that a build exports.
#[command("russet:list")]
pub async fn list(
    app: &Application,
    console: &mut Console,
    #[arg(long)] drafts: bool,
    #[arg(long)] json: bool,
) -> laravel::Result<()> {
    report_exemptions(app, console);
    let options = BuildOptions::default().with_drafts(drafts);
    let report = BuildService
        .check(app, &options)
        .await
        .map_err(|e| report_error(console, e, json))?;
    report_broken_links(console, &report.broken_links);
    if json {
        let rows: Vec<_> = report
            .targets
            .iter()
            .map(|t| {
                serde_json::json!({
                    "request_path": t.request_path,
                    "canonical_path": t.canonical_path,
                    "output_path": t.output_path.to_string_lossy().replace('\\', "/"),
                    "source": t.source.to_string(),
                    "redirect": t.redirect,
                    "noindex": t.noindex,
                })
            })
            .collect();
        console.line(serde_json::Value::Array(rows).to_string());
        return Ok(());
    }
    for target in &report.targets {
        let redirect = target
            .redirect
            .as_ref()
            .map(|location| format!("  -> {location}"))
            .unwrap_or_default();
        console.line(format!(
            "{}  {}  {}{redirect}",
            target.canonical_path,
            target.source,
            target.output_path.display(),
        ));
    }
    Ok(())
}

/// Render every page and check every link, without a change to the output.
///
/// Fails on broken links.
#[command("russet:check")]
pub async fn check(
    app: &Application,
    console: &mut Console,
    #[arg(long)] drafts: bool,
    #[arg(long)] seo: bool,
    #[arg(long)] timings: bool,
    #[arg(long)] json: bool,
) -> laravel::Result<()> {
    report_exemptions(app, console);
    let options = BuildOptions::default()
        .with_drafts(drafts)
        .with_seo_audit(seo);
    let report = BuildService
        .check(app, &options)
        .await
        .map_err(|e| report_error(console, e, json))?;
    report_broken_links(console, &report.broken_links);
    diagnostics(console, &report, timings, json);
    if !report.broken_links.is_empty() {
        return Err(laravel::Error::msg(count(
            report.broken_links.len(),
            "broken link",
        )));
    }
    if !json {
        console.success(format!(
            "Validated {} and {} in {} ms",
            target_summary(&report.targets),
            count(report.assets, "asset"),
            report.elapsed.as_millis()
        ));
    }
    Ok(())
}

/// Serve the built site for a local preview.
#[command("russet:serve", long_running)]
pub async fn serve(
    app: &Application,
    console: &mut Console,
    #[arg(long, default_value_t = 8080)] port: u16,
    #[arg(long, default_value = "127.0.0.1")] host: IpAddr,
    #[arg(long)] drafts: bool,
) -> laravel::Result<()> {
    let config = app.config().section::<RussetConfig>();
    config.validate()?;
    let root = app.config().app.base_path.join(config.output_for(drafts));
    if !root.join(MANIFEST).is_file() {
        return Err(laravel::Error::msg(no_build(&root, drafts)));
    }
    let site = SiteUrl::parse(&app.config().app.url)?;
    let router = preview(&root, site.prefix());
    let address = SocketAddr::new(host, port);
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .map_err(|e| laravel::Error::msg(format!("{address}: {e}")))?;
    console.info(format!(
        "Preview: http://{}{}/",
        listener.local_addr()?,
        site.prefix()
    ));
    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

/// Names the build command that writes the missing output directory.
fn no_build(root: &std::path::Path, drafts: bool) -> String {
    let flag = if drafts { " --drafts" } else { "" };
    format!(
        "{} has no build. Run russet:build{flag} first",
        root.display()
    )
}

fn preview(root: &std::path::Path, prefix: &str) -> axum::Router {
    let files = ServeDir::new(root)
        .redirect_path_prefix(prefix)
        .not_found_service(ServeFile::new(root.join("404.html")));
    match prefix {
        "" => axum::Router::new().fallback_service(files),
        _ => axum::Router::new().nest_service(prefix, files),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn directory_redirect_keeps_the_mount_and_query() {
        use axum::{body::Body, http::Request};
        use tower::ServiceExt;

        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("posts")).unwrap();
        std::fs::write(root.path().join("posts/index.html"), "Posts").unwrap();
        std::fs::write(root.path().join("404.html"), "Missing").unwrap();
        let get = |uri: &str| Request::get(uri).body(Body::empty()).unwrap();
        for prefix in ["", "/demo", "/demo/posts"] {
            let app = preview(root.path(), prefix);
            for query in ["", "?q=1", "?q=%23&q=a+b", "?next=/posts/"] {
                let url = format!("{prefix}/posts{query}");
                let response = app.clone().oneshot(get(&url)).await.unwrap();
                assert_eq!(response.status(), 307);
                let location = response.headers()["location"].to_str().unwrap();
                assert_eq!(location, format!("{prefix}/posts/{query}"));
                assert_eq!(
                    app.clone().oneshot(get(location)).await.unwrap().status(),
                    200
                );
            }
            let missing = app
                .oneshot(get(&format!("{prefix}/missing")))
                .await
                .unwrap();
            assert_eq!(missing.status(), 404);
            assert_eq!(
                axum::body::to_bytes(missing.into_body(), 100)
                    .await
                    .unwrap(),
                "Missing"
            );
        }
    }

    #[test]
    fn missing_build_names_the_build_command() {
        use std::path::Path;

        assert_eq!(
            no_build(Path::new("_site"), false),
            "_site has no build. Run russet:build first"
        );
        assert_eq!(
            no_build(Path::new("_site-drafts"), true),
            "_site-drafts has no build. Run russet:build --drafts first"
        );
    }

    #[test]
    fn summary_counts_each_target_once() {
        let route = |path| ExportTarget::new(path, ExportSource::Registered).unwrap();
        let mut old = route("/old");
        old.redirect = Some("/".into());
        let feed = ExportTarget::new(
            "/rss.xml",
            ExportSource::Feed {
                collection: "blog".into(),
            },
        )
        .unwrap();
        assert_eq!(
            target_summary(&[
                route("/"),
                route("/404.html"),
                old,
                feed,
                route("/data.json")
            ]),
            "5 targets (2 HTML pages, 1 redirect, 1 feed, 1 other file)"
        );
    }
}
