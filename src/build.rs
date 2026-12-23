//! The build service: plan, render, write and publish.
use crate::{
    BuildError, ContentRepository, ExportSource, ExportTarget, Result, RussetConfig,
    export::{self, Rendered},
    feed,
    links::{self, Linker},
    plan::{OutputPaths, Plan},
    publish::{self, GENERATOR, MANIFEST, SCHEMA_VERSION},
    revalidation::{self, Generation, RevalidationPlan},
    site::SiteUrl,
};
use laravel::Application;
use serde::Serialize;
use std::{
    collections::{HashSet, VecDeque},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
mod audit;
mod validation;
use validation::SiteLinks;

tokio::task_local! {
    // Handlers that render Markdown before SSR must resolve files against the
    // same output plan as the HTML rewriter, including extensionless files.
    static PLANNED_FILES: HashSet<PathBuf>;
}

pub(crate) fn planned_file(path: &str) -> Option<bool> {
    PLANNED_FILES
        .try_with(|files| files.contains(Path::new(&path.to_ascii_lowercase())))
        .ok()
}

fn planned_linker(site: &SiteUrl) -> Linker<'_> {
    Linker::new(site, &|path| {
        planned_file(path).expect("rendering requires a plan")
    })
}

/// Options for one build.
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct BuildOptions {
    /// Includes drafts and future-dated entries, and writes to the drafts output directory.
    pub drafts: bool,
    /// Check final, indexable HTML for missing or duplicate metadata.
    pub audit_seo: bool,
}

impl BuildOptions {
    /// Includes drafts and future-dated entries, and writes to the drafts output directory.
    pub fn with_drafts(mut self, drafts: bool) -> Self {
        self.drafts = drafts;
        self
    }

    /// Include advisory SEO diagnostics in the report.
    pub fn with_seo_audit(mut self, enabled: bool) -> Self {
        self.audit_seo = enabled;
        self
    }
}

/// Wall-clock time spent in the stages of a single check or build.
/// Staging setup is included only in the overall elapsed time.
#[derive(Debug, Clone, Default, Serialize)]
#[non_exhaustive]
pub struct BuildTimings {
    /// Content loading and indexing, excluding Markdown rendering.
    pub discovery: Duration,
    /// Markdown conversion.
    pub markdown: Duration,
    /// Application boot, route providers and output planning.
    pub planning: Duration,
    /// Router requests, link rewriting and crawl discovery.
    pub rendering: Duration,
    /// Time waiting on writes, copying assets, generating metadata and replacing output.
    /// Background writes that overlap rendering are counted only under rendering.
    pub writing: Duration,
    /// The broken link check.
    pub validation: Duration,
    /// Time in application build tasks, including their service scopes.
    pub tasks: Duration,
}

/// Why page writes ran on the build task instead of background threads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum InlineReason {
    /// Rendering uses a single worker.
    Serial,
    /// Starting threads would cost more than it saves for small plans.
    SmallPlan,
    /// A custom task can observe or change staging.
    CustomTasks,
    /// Crawling can extend the plan.
    Crawl,
    /// Inertia also publishes navigation documents.
    Inertia,
    /// Output paths may have case or Unicode aliases.
    IncompatiblePath,
    /// The operating system did not start any background writers.
    WorkerStartFailed,
    /// A response buffer exceeded the queue's capacity limit.
    LargeBuffer,
}

/// How the build wrote pages to staging.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum PageWriterMode {
    /// The build task wrote each page itself.
    Inline,
    /// Background workers handled page writes.
    Parallel,
    /// The build task took over after draining background writes.
    ParallelThenInline,
}

/// Actual page writing strategy, independent of render concurrency.
#[derive(Debug, Clone, Copy, Serialize)]
#[non_exhaustive]
pub struct PageWriterReport {
    /// Strategy used during this run.
    pub mode: PageWriterMode,
    /// Background threads successfully started, before any fallback.
    pub workers: usize,
    /// Initial reason or the reason the writer switched to inline writes.
    pub reason: Option<InlineReason>,
}

impl PageWriterReport {
    fn new(reason: Option<InlineReason>, workers: usize, remaining: usize) -> Self {
        let (mode, reason) = if workers == 0 {
            (
                PageWriterMode::Inline,
                reason.or(Some(InlineReason::WorkerStartFailed)),
            )
        } else if remaining == 0 {
            (
                PageWriterMode::ParallelThenInline,
                Some(InlineReason::LargeBuffer),
            )
        } else {
            (PageWriterMode::Parallel, None)
        };
        Self {
            mode,
            workers,
            reason,
        }
    }
}

/// The result of a successful build or check.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct BuildReport {
    /// Directory kept for inspection if a refresh could not verify the old output after publication.
    pub retained_output: Option<PathBuf>,
    /// Configured limit on concurrent handler requests.
    pub render_concurrency: usize,
    /// Page writer selected for this run.
    pub page_writer: PageWriterReport,
    /// Every exported page and file, sorted by URL path.
    pub targets: Vec<ExportTarget>,
    /// The number of copied asset files.
    pub assets: usize,
    /// Number of static Inertia navigation files.
    #[cfg(feature = "inertia")]
    pub inertia_pages: usize,
    /// Total size of static Inertia navigation files.
    #[cfg(feature = "inertia")]
    pub inertia_bytes: usize,
    /// The number of configured collections.
    pub collections: usize,
    /// Links in exported pages to site paths that the output does not have.
    pub broken_links: Vec<BrokenLink>,
    /// Advisory metadata diagnostics, empty unless the SEO audit was requested.
    pub seo_warnings: Vec<String>,
    /// The time of the whole build, with build tasks and the replacement of the output.
    pub elapsed: Duration,
    /// The time of each stage.
    pub timings: BuildTimings,
    /// The absolute output directory.
    pub output: PathBuf,
}

/// A link to a path of the site that is not in the output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct BrokenLink {
    /// A close, unambiguous application URL, if one was found.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    /// The URL path that the link points to, without the deployment prefix.
    pub path: String,
    /// The URL path of the first page that has the link.
    pub linked_from: String,
}

/// The point in a build at which a [`BuildTask`] runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildStage {
    /// Before the first page is rendered. The staging directory is empty.
    BeforeRender,
    /// After all pages, redirect pages and feeds are written, before the assets and the sitemap.
    AfterRender,
    /// After all generated files are written, before the manifest.
    BeforePublish,
}

/// A custom step of the build, registered with `RussetConfig::build_task`.
#[async_trait::async_trait]
pub trait BuildTask: Send + Sync {
    /// The name of the task, for the error of a failed build.
    fn name(&self) -> &str;
    /// The point in the build at which the task runs.
    fn stage(&self) -> BuildStage;
    /// Return false only if this task never adds, edits, renames or deletes HTML.
    /// Russet can then reuse the links and metadata collected during rendering.
    fn modifies_html(&self) -> bool {
        true
    }
    /// Run in a Laravel scope with the build's snapshot. Use `laravel::resolve` for services.
    /// An error fails the build, and the output does not change.
    async fn run(&self, context: &BuildContext<'_>) -> Result<()>;
}

/// The state of the build that a [`BuildTask`] can read.
#[non_exhaustive]
pub struct BuildContext<'a> {
    /// The configuration of the site.
    pub config: &'a RussetConfig,
    /// The content snapshot of the build.
    pub content: &'a ContentRepository,
    /// The export targets. Before the render stage, pages that a crawl finds are not included.
    pub plan: &'a [ExportTarget],
    /// The directory that becomes the output. A task writes its files here.
    pub staging: &'a Path,
    /// The base directory of the application. Resolve the paths of a task from here, not from
    /// the working directory.
    pub base: &'a Path,
    /// True for `russet:build`, false for `russet:check` and `russet:list`, which discard the output.
    pub publishing: bool,
}

impl BuildContext<'_> {
    async fn run(&self, stage: BuildStage) -> Result<()> {
        for task in self.config.tasks.iter().filter(|t| t.stage() == stage) {
            task.run(self).await.map_err(|error| BuildError::Task {
                name: task.name().to_owned(),
                error: Box::new(error),
            })?;
        }
        Ok(())
    }
}

/// Builds the static site. Resolve it from the container or use it directly.
#[derive(Debug, Clone, Copy, Default)]
pub struct BuildService;

impl BuildService {
    /// Runs a full build in a temporary directory and discards the result.
    ///
    /// Every page is rendered and every build task runs, so the report is the same as the report
    /// of a build. The output directory is not changed.
    pub async fn check(&self, app: &Application, options: &BuildOptions) -> Result<BuildReport> {
        run(app, options, Mode::Check).await
    }

    /// Builds the site and replaces the output directory.
    ///
    /// If the build fails, the previous output is not changed.
    pub async fn build(&self, app: &Application, options: &BuildOptions) -> Result<BuildReport> {
        run(app, options, Mode::Build).await
    }

    /// List affected paths without rendering or publishing. The next refresh
    /// computes its own plan under the publication lock.
    pub async fn impact(&self, app: &Application, path: &str) -> Result<RevalidationPlan> {
        let plan = Plan::create(app, &BuildOptions::default(), false).await?;
        let (previous, _) = Generation::load(&plan, app.config().section::<RussetConfig>(), path)?;
        Ok(previous.impact(&plan.targets, path))
    }

    /// Refresh one independent public route and all potential dependents.
    /// Requires a previous build with [`RussetConfig::revalidation`] and a
    /// Linux filesystem that supports atomic directory exchange.
    pub async fn revalidate(&self, app: &Application, path: &str) -> Result<BuildReport> {
        run(app, &BuildOptions::default(), Mode::Refresh(path)).await
    }
}

enum Mode<'a> {
    Check,
    Build,
    Refresh(&'a str),
}

async fn run(app: &Application, options: &BuildOptions, mode: Mode<'_>) -> Result<BuildReport> {
    let started = Instant::now();
    let config = app.config().section::<RussetConfig>();
    let base = app.config().app.base_path.as_path();
    let publish = !matches!(mode, Mode::Check);
    let plan = Plan::create(app, options, publish).await?;
    let refresh = match mode {
        Mode::Refresh(path) => {
            let (previous, destination) = Generation::load(&plan, config, path)?;
            Some((previous, destination, path))
        }
        _ => None,
    };
    let Plan {
        lock: _lock,
        targets,
        content,
        assets,
        site,
        output,
        mut outputs,
        discovery,
    } = plan;
    let mut timings = BuildTimings {
        planning: started.elapsed().saturating_sub(discovery),
        discovery: discovery.saturating_sub(content.markdown_time()),
        markdown: content.markdown_time(),
        ..Default::default()
    };
    let stage = if publish {
        publish::ensure_managed(&output)?;
        publish::stage(&output)?
    } else {
        publish::scratch()?
    };
    let staging = stage.path();
    let run_tasks = async |stage, targets: &[ExportTarget]| {
        if !config.tasks.iter().any(|task| task.stage() == stage) {
            return Ok(Duration::ZERO);
        }
        let start = Instant::now();
        let context = BuildContext {
            config,
            content: &content,
            plan: targets,
            staging,
            base,
            publishing: publish,
        };
        app.scope(async || {
            crate::provider::with_snapshot(content.clone(), context.run(stage)).await
        })
        .await?;
        Ok::<_, BuildError>(start.elapsed())
    };

    timings.tasks += run_tasks(BuildStage::BeforeRender, &targets).await?;
    // Collection handlers and injected repositories read this snapshot during the requests.
    let start = Instant::now();
    #[cfg(feature = "inertia")]
    let mut pages = crate::inertia::Pages::default();
    let (targets, reused) = if let Some((previous, _, selected)) = &refresh {
        let (reuse, render): (Vec<_>, Vec<_>) = targets
            .into_iter()
            .partition(|t| previous.reuse(&t.canonical_path, selected));
        for target in &reuse {
            previous.copy(
                &output,
                staging,
                target,
                #[cfg(feature = "images")]
                &content,
                #[cfg(feature = "inertia")]
                &mut pages,
            )?;
        }
        (render, reuse)
    } else {
        (targets, Vec::new())
    };
    timings.writing += start.elapsed();
    let start = Instant::now();
    // A static plan no longer needs collision bookkeeping during rendering.
    let files = if config.crawl {
        outputs.files()
    } else {
        std::mem::take(&mut outputs).into_files()
    };
    let reason = inline_reason(config, &targets);
    let mut writer = publish::PageWriter::new(staging, reason.is_none());
    let workers = writer.worker_count();
    let rendering = render_pages(
        app,
        config,
        &site,
        &content,
        targets,
        outputs,
        &mut writer,
        #[cfg(feature = "inertia")]
        &mut pages,
    );
    let rendered =
        crate::provider::with_snapshot(content.clone(), PLANNED_FILES.scope(files, rendering))
            .await;
    let drain = Instant::now();
    // Only the large-buffer fallback drains workers before normal shutdown.
    let page_writer = PageWriterReport::new(reason, workers, writer.worker_count());
    writer.finish()?;
    let (mut targets, mut links, writing) = rendered?;
    let writing = writing + drain.elapsed();
    timings.rendering = start.elapsed().saturating_sub(writing);
    timings.writing += writing;
    let has_reuse = !reused.is_empty();
    if has_reuse {
        targets.extend(reused);
        targets.sort_by(|a, b| a.canonical_path.cmp(&b.canonical_path));
    }

    timings.tasks += run_tasks(BuildStage::AfterRender, &targets).await?;

    let start = Instant::now();
    #[cfg(feature = "images")]
    for (name, file) in content.images().iter() {
        publish::copy_new(staging, &Path::new("_russet/images").join(name), file)?;
    }
    for asset in &assets {
        publish::copy_new(staging, &asset.output_path, &asset.source)?;
    }
    timings.writing += start.elapsed();
    let start = Instant::now();
    // Copied HTML is already in published form. Inspect it just like task output.
    let copied_html = assets.iter().any(|a| crate::paths::is_page(&a.output_path))
        || targets.iter().any(|t| {
            matches!(t.source, ExportSource::BundleFile { .. })
                && crate::paths::is_page(&t.output_path)
        });
    let before_sitemap = config
        .tasks
        .iter()
        .filter(|t| t.stage() != BuildStage::BeforePublish);
    if has_reuse || copied_html || before_sitemap.clone().any(|t| t.modifies_html()) {
        links = SiteLinks::from_staging(staging, &site, &mut targets, false)?;
    } else if before_sitemap.count() != 0 {
        validation::check_outputs(staging, &targets)?;
    }
    timings.validation = start.elapsed();
    let start = Instant::now();
    if config.sitemap {
        for (name, xml) in feed::sitemaps(&site, &targets, &content)? {
            publish::write_new(staging, Path::new(&name), xml.as_bytes())?;
        }
    }
    timings.writing += start.elapsed();
    timings.tasks += run_tasks(BuildStage::BeforePublish, &targets).await?;

    let start = Instant::now();
    let final_tasks = config
        .tasks
        .iter()
        .filter(|t| t.stage() == BuildStage::BeforePublish);
    if final_tasks.clone().any(|t| t.modifies_html()) {
        links = SiteLinks::from_staging(staging, &site, &mut targets, config.sitemap)?;
    } else if final_tasks.count() != 0 {
        validation::check_outputs(staging, &targets)?;
    }
    #[cfg(feature = "inertia")]
    if config.inertia && !config.tasks.is_empty() {
        pages.verify(staging)?;
    }
    let broken_links = links.validate(staging, config, &site, &targets)?;
    let seo_warnings = if options.audit_seo {
        audit::inspect(staging, &site, &targets, &content)?
    } else {
        Vec::new()
    };
    timings.validation += start.elapsed();
    if publish && config.fail_on_broken_links && !broken_links.is_empty() {
        return Err(BuildError::BrokenLinks(broken_links));
    }
    let start = Instant::now();
    let generation = if let Some(policy) = &config.revalidation {
        let next = Generation::capture(
            policy,
            staging,
            &targets,
            &assets,
            #[cfg(feature = "images")]
            &content,
            #[cfg(feature = "inertia")]
            &pages,
        )?;
        if let Some((previous, _, selected)) = &refresh {
            previous.verify(&next, selected)?;
        }
        Some(next)
    } else {
        None
    };
    write_manifest(staging, &site, &targets, generation)?;
    let retained_output = if let Some((_, destination, _)) = refresh {
        revalidation::exchange(stage, &output, destination)?
    } else {
        if publish {
            publish::publish(stage, &output)?;
        }
        None
    };

    timings.writing += start.elapsed();
    #[cfg(feature = "images")]
    let generated_assets = content.images().len();
    #[cfg(not(feature = "images"))]
    let generated_assets = 0;
    Ok(BuildReport {
        retained_output,
        render_concurrency: config.concurrency,
        page_writer,
        timings,
        targets,
        assets: assets.len() + generated_assets,
        #[cfg(feature = "inertia")]
        inertia_pages: pages.count(),
        #[cfg(feature = "inertia")]
        inertia_bytes: pages.bytes,
        collections: config.collections.len(),
        broken_links,
        seo_warnings,
        elapsed: started.elapsed(),
        output,
    })
}

fn write_manifest(
    staging: &Path,
    site: &SiteUrl,
    targets: &[ExportTarget],
    revalidation: Option<Generation>,
) -> Result<()> {
    // Borrow targets while serializing. Avoid constructing a second tree of JSON values.
    #[derive(Serialize)]
    struct Manifest<'a> {
        generator: &'a str,
        pages: &'a [ExportTarget],
        schema_version: u64,
        site_url: &'a str,
        version: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        revalidation: Option<Generation>,
    }
    let manifest = Manifest {
        generator: GENERATOR,
        pages: targets,
        schema_version: SCHEMA_VERSION,
        site_url: site.as_str(),
        version: env!("CARGO_PKG_VERSION"),
        revalidation,
    };
    let bytes =
        serde_json::to_vec_pretty(&manifest).map_err(|e| BuildError::Publish(e.to_string()))?;
    publish::write_new(staging, Path::new(MANIFEST), &bytes)
}

fn inline_reason(config: &RussetConfig, targets: &[ExportTarget]) -> Option<InlineReason> {
    if config.concurrency <= 1 {
        return Some(InlineReason::Serial);
    }
    if targets.len() < 64 {
        return Some(InlineReason::SmallPlan);
    }
    // Overlap writes only in a fixed plan with private staging.
    if !config.tasks.is_empty() {
        return Some(InlineReason::CustomTasks);
    }
    if config.crawl {
        return Some(InlineReason::Crawl);
    }
    #[cfg(feature = "inertia")]
    if config.inertia {
        return Some(InlineReason::Inertia);
    }
    // Case or Unicode aliases could otherwise race to choose directory spelling.
    targets
        .iter()
        .any(|target| {
            target
                .output_path
                .as_os_str()
                .as_encoded_bytes()
                .iter()
                .any(|b| !b.is_ascii() || b.is_ascii_uppercase())
        })
        .then_some(InlineReason::IncompatiblePath)
}

/// Renders every target of the plan, and every page that a crawl finds, into `staging`.
///
/// Returns the rendered targets, sorted by URL path, and the site links of all pages.
#[cfg_attr(feature = "inertia", allow(clippy::too_many_arguments))]
async fn render_pages(
    app: &Application,
    config: &RussetConfig,
    site: &SiteUrl,
    content: &ContentRepository,
    planned: Vec<ExportTarget>,
    mut outputs: OutputPaths,
    writer: &mut publish::PageWriter<'_>,
    #[cfg(feature = "inertia")] pages: &mut crate::inertia::Pages,
) -> Result<(Vec<ExportTarget>, SiteLinks, Duration)> {
    let staging = writer.root;
    let mut writing = Duration::ZERO;
    let linker = planned_linker(site);
    let mut targets = Vec::with_capacity(planned.len());
    let mut queue: VecDeque<_> = planned.into_iter().map(|t| (t, 0usize)).collect();
    let mut discovered = 0;
    let mut site_links = SiteLinks::default();
    let keep_links = !config.tasks.iter().any(|task| task.modifies_html());
    // Poll on the build task to retain the snapshot. Commit results in BFS order,
    // including link discovery, even when later handlers finish first.
    use futures_util::{StreamExt, stream::FuturesOrdered};
    enum Work<'a> {
        Copy(&'a Path),
        Response(Rendered),
    }
    let mut pending = FuturesOrdered::new();
    loop {
        while pending.len() < config.concurrency {
            let Some((target, depth)) = queue.pop_front() else {
                break;
            };
            pending.push_back(async move {
                let result = if let ExportSource::BundleFile { .. } = &target.source {
                    content
                        .bundle(&links::decode(
                            target.canonical_path.trim_start_matches('/'),
                        ))
                        .map(|(_, file)| Work::Copy(file))
                        .ok_or_else(|| BuildError::MissingOutput(target.canonical_path.clone()))?
                } else if let ExportSource::CollectionAlias { permalink, .. } = &target.source {
                    Work::Response(Rendered::Redirect(permalink.clone()))
                } else {
                    Work::Response(
                        export::render(app, site, &target, config, content)
                            .await
                            .map_err(|reason| BuildError::Render {
                                path: target.request_path.clone(),
                                linked_from: match &target.source {
                                    ExportSource::Crawled { from } => Some(from.clone()),
                                    _ => None,
                                },
                                reason,
                            })?,
                    )
                };
                Ok::<_, BuildError>((target, depth, result))
            });
        }
        let Some(next) = pending.next().await else {
            break;
        };
        let (mut target, depth, result) = next?;
        let rendered = match result {
            Work::Response(rendered) => rendered,
            Work::Copy(file) => {
                let start = Instant::now();
                publish::copy_new(staging, &target.output_path, file)?;
                writing += start.elapsed();
                targets.push(target);
                continue;
            }
        };
        let (bytes, links) = match rendered {
            #[cfg(feature = "inertia")]
            Rendered::Inertia {
                html,
                json,
                version,
            } => {
                let links = linker.inspect(&target.canonical_path, &html)?;
                if let Some(path) = links
                    .outside_mount
                    .iter()
                    .find(|path| !config.ignores(path))
                {
                    return Err(BuildError::content(
                        &target.output_path,
                        format!(
                            "Inertia link {path} is outside {}. Use the published base or an ordinary <a> with ignore_link for a live route",
                            site.prefix()
                        ),
                    ));
                }
                target.noindex = links.noindex;
                let start = Instant::now();
                pages.write(staging, &target, &html, &json, version)?;
                writing += start.elapsed();
                (html.into_bytes(), links)
            }
            Rendered::File(bytes) => (bytes, links::PageLinks::default()),
            Rendered::Page(html) => {
                let (html, links) = linker.rewrite(&target.canonical_path, &html)?;
                target.noindex = links.noindex;
                (html.into_bytes(), links)
            }
            Rendered::Redirect(location) => {
                // A relative location resolves from the URL that was requested.
                let link = linker.resolve(&target.request_path, &location);
                let mut links = links::PageLinks::default();
                let published = match link {
                    Some(link) => {
                        if let Some(fragment) = link.fragment {
                            links.fragments.push((link.path.clone(), fragment));
                        }
                        links.anchors.push(link.path);
                        link.published
                    }
                    None => location,
                };
                let page = links::redirect_page(&published);
                target.redirect = Some(published);
                target.noindex = true;
                (page.into_bytes(), links)
            }
        };
        let start = Instant::now();
        writer.write(&target.output_path, bytes)?;
        writing += start.elapsed();
        if config.crawl {
            for path in &links.anchors {
                #[cfg(feature = "images")]
                if path.starts_with("/_russet/images/") {
                    // Variants may be requested by a later page. Validate after copying.
                    continue;
                }
                if config.ignores(path) {
                    continue;
                }
                let source = ExportSource::Crawled {
                    from: target.canonical_path.clone(),
                };
                // A link with a path that cannot be exported is left to the broken link report.
                if !linker.is_file(path)
                    && let Ok(found) = ExportTarget::new(path, source)
                    && !outputs.contains(&found.output_path)
                {
                    if depth >= config.max_crawl_depth || discovered >= config.max_crawl_pages {
                        let limit = if depth >= config.max_crawl_depth {
                            format!("max_crawl_depth={}", config.max_crawl_depth)
                        } else {
                            format!("max_crawl_pages={}", config.max_crawl_pages)
                        };
                        return Err(BuildError::CrawlLimit {
                            limit,
                            path: path.clone(),
                            from: target.canonical_path.clone(),
                        });
                    }
                    discovered += 1;
                    outputs.insert_target(&found)?;
                    queue.push_back((found, depth + 1));
                }
            }
        }
        if keep_links {
            site_links.record(&target.canonical_path, links);
        }
        targets.push(target);
    }
    // FuturesOrdered preserves the plan's sort order until the crawl adds new targets.
    if discovered != 0 {
        targets.sort_by(|a, b| a.canonical_path.cmp(&b.canonical_path));
    }
    Ok((targets, site_links, writing))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parallel_writes_require_a_large_fixed_plan_and_private_staging() {
        let mut targets: Vec<_> = (0..65)
            .map(|i| ExportTarget::new(&format!("/blog/post-{i}"), ExportSource::Route).unwrap())
            .collect();
        let mut config = RussetConfig::default();
        config.render_concurrency(1);
        assert_eq!(inline_reason(&config, &targets), Some(InlineReason::Serial));
        config.render_concurrency(4);
        assert_eq!(
            inline_reason(&config, &targets[..63]),
            Some(InlineReason::SmallPlan)
        );
        assert_eq!(inline_reason(&config, &targets[..64]), None);
        assert_eq!(inline_reason(&config, &targets), None);

        for path in ["Blog/post/index.html", "blog/café/index.html"] {
            targets[64].output_path = path.into();
            assert_eq!(
                inline_reason(&config, &targets),
                Some(InlineReason::IncompatiblePath),
                "{path}"
            );
        }
        let valid = &targets[..64];
        assert_eq!(
            inline_reason(config.crawl(true), valid),
            Some(InlineReason::Crawl)
        );
        config.crawl(false);
        #[cfg(feature = "inertia")]
        {
            assert_eq!(
                inline_reason(config.inertia(true), valid),
                Some(InlineReason::Inertia)
            );
            config.inertia(false);
        }
        assert_eq!(inline_reason(&config, valid), None);
        assert_eq!(
            inline_reason(config.build_task(CustomTask), valid),
            Some(InlineReason::CustomTasks)
        );
    }

    #[test]
    fn writer_report_uses_actual_startup_and_fallback() {
        assert_eq!(
            PageWriterReport::new(None, 0, 0).reason,
            Some(InlineReason::WorkerStartFailed)
        );
        let single = PageWriterReport::new(None, 1, 1);
        assert_eq!(
            (single.mode, single.workers, single.reason),
            (PageWriterMode::Parallel, 1, None)
        );
        let fallback = PageWriterReport::new(None, 2, 0);
        assert_eq!(
            (fallback.mode, fallback.workers, fallback.reason),
            (
                PageWriterMode::ParallelThenInline,
                2,
                Some(InlineReason::LargeBuffer)
            )
        );
        assert_eq!(serde_json::json!(fallback)["mode"], "parallel_then_inline");
    }

    struct CustomTask;

    #[async_trait::async_trait]
    impl BuildTask for CustomTask {
        fn name(&self) -> &str {
            "custom"
        }
        fn stage(&self) -> BuildStage {
            BuildStage::BeforePublish
        }
        async fn run(&self, _: &BuildContext<'_>) -> Result<()> {
            Ok(())
        }
    }
}
