//! Typed configuration for the static site.
use crate::{
    BuildError, BuildTask, Feed, Metadata, Result, RouteProvider, Taxonomy,
    content::DataType,
    paths::{SLUG_HINT, ensure_relative, valid_slug, validate_url_path},
};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

/// Top-level directories that an output directory must not replace.
const RESERVED_OUTPUT: [&str; 10] = [
    "src",
    "resources",
    "target",
    ".git",
    ".env",
    "storage",
    "config",
    "content",
    "data",
    "public",
];
/// Directories that must not be published as assets.
const PRIVATE_ASSETS: [&str; 5] = ["src", "storage", ".git", ".env", "target"];

/// The static site configuration section.
///
/// The service provider registers the defaults. Change them in `with_config`:
///
/// ```
/// use russet::RussetConfig;
/// let mut config = RussetConfig::default();
/// config.route("/").route("/about");
/// ```
///
/// All paths are relative to the base directory of the application.
#[derive(Clone)]
#[non_exhaustive]
pub struct RussetConfig {
    /// The output directory. The default is `_site`.
    pub(crate) output: PathBuf,
    /// Directories whose files are copied to the output root. The default is `public`.
    pub(crate) assets: Vec<PathBuf>,
    /// The URL paths to export.
    pub(crate) routes: Vec<String>,
    pub(crate) revalidation: Option<crate::revalidation::Policy>,
    /// The Markdown collections.
    pub(crate) collections: Vec<MarkdownCollection>,
    /// Whether to write `sitemap.xml`. The default is true.
    pub(crate) sitemap: bool,
    /// Whether to export the pages that exported pages link to. The default is false.
    pub(crate) crawl: bool,
    pub(crate) max_crawl_pages: usize,
    pub(crate) max_crawl_depth: usize,
    /// Whether to export every `GET` route and redirect route of the application that has no
    /// parameters. The default is false.
    pub(crate) export_routes: bool,
    /// Whether Markdown writes typographic quotes, dashes and ellipses. The default is false.
    pub(crate) smart_punctuation: bool,
    /// Whether `russet:build` fails if a page links to a path that is not in the output. The
    /// default is true. Set to false to publish with warnings. `russet:check` always fails on them.
    pub(crate) fail_on_broken_links: bool,
    /// Whether the server shows drafts and future-dated entries. The default is the value of
    /// `RUSSET_DRAFTS`, or false. A build includes drafts only with `--drafts`.
    pub(crate) serve_drafts: bool,
    /// The time limit for one route. The default is 30 seconds.
    pub(crate) timeout: Duration,
    /// The maximum size of one response body in bytes. The default is 16 MiB.
    pub(crate) max_body: usize,
    /// The providers of URL paths that are known only at build time.
    pub(crate) providers: Vec<Arc<dyn RouteProvider>>,
    /// The custom steps of the build.
    pub(crate) tasks: Vec<Arc<dyn BuildTask>>,
    pub(crate) concurrency: usize,
    #[cfg(feature = "inertia")]
    pub(crate) inertia: bool,
    pub(crate) search: Option<crate::Search>,
    pub(crate) seo: crate::Seo,
    /// Errors from builder calls, reported by `validate`.
    invalid: Vec<String>,
    ignored: Vec<String>,
    prefixes: Vec<String>,
}

impl Default for RussetConfig {
    fn default() -> Self {
        Self {
            output: "_site".into(),
            assets: vec!["public".into()],
            routes: vec![],
            revalidation: None,
            collections: vec![],
            sitemap: true,
            crawl: false,
            max_crawl_pages: 10_000,
            max_crawl_depth: 32,
            export_routes: false,
            smart_punctuation: false,
            serve_drafts: false,
            fail_on_broken_links: true,
            timeout: Duration::from_secs(30),
            max_body: 16 * 1024 * 1024,
            providers: vec![],
            tasks: vec![],
            concurrency: 1,
            #[cfg(feature = "inertia")]
            inertia: false,
            search: None,
            seo: crate::Seo::default(),
            invalid: vec![],
            ignored: vec![],
            prefixes: vec![],
        }
    }
}

impl RussetConfig {
    /// Export public Inertia pages with SSR and static navigation data.
    /// Requires the hooks in [`crate::inertia`]. Off by default.
    #[cfg(feature = "inertia")]
    pub fn inertia(&mut self, enabled: bool) -> &mut Self {
        self.inertia = enabled;
        self
    }

    /// Generate a JSON search index.
    pub fn search(&mut self, index: crate::Search) -> &mut Self {
        self.search = Some(index);
        self
    }
    /// Read the search settings.
    pub fn get_search(&self) -> Option<&crate::Search> {
        self.search.as_ref()
    }
    /// Maximum simultaneous handler futures. Defaults to one.
    /// With more than one, large static builds may also write pages in parallel.
    /// Later handlers may run before a write failure is reported.
    pub fn render_concurrency(&mut self, count: usize) -> &mut Self {
        self.concurrency = count;
        self
    }
    /// The number of handler futures allowed in flight.
    pub fn get_render_concurrency(&self) -> usize {
        self.concurrency
    }

    /// Sets social and search metadata defaults.
    pub fn seo(&mut self, seo: crate::Seo) -> &mut Self {
        self.seo = seo;
        self
    }
    /// Read the configured metadata defaults.
    pub fn get_seo(&self) -> &crate::Seo {
        &self.seo
    }

    /// Exempts one application path from crawling and link validation.
    pub fn ignore_link(&mut self, path: impl Into<String>) -> &mut Self {
        self.ignored.push(path.into());
        self
    }
    /// Exempts an entire route subtree, matching on segment boundaries.
    pub fn ignore_link_prefix(&mut self, path: impl Into<String>) -> &mut Self {
        self.prefixes.push(path.into());
        self
    }
    /// Exact exemptions and exempt subtrees.
    pub fn link_exemptions(&self) -> (&[String], &[String]) {
        (&self.ignored, &self.prefixes)
    }
    pub(crate) fn ignores(&self, path: &str) -> bool {
        let path = path.trim_end_matches('/');
        self.ignored.iter().any(|p| p.trim_end_matches('/') == path)
            || self.prefixes.iter().any(|prefix| {
                path.strip_prefix(prefix.trim_end_matches('/'))
                    .is_some_and(|s| s.is_empty() || s.starts_with('/'))
            })
    }

    /// Returns the configured timeout.
    pub fn get_timeout(&self) -> Duration {
        self.timeout
    }
    /// Returns the configured sitemap.
    pub fn get_sitemap(&self) -> bool {
        self.sitemap
    }
    /// Returns the configured max_body.
    pub fn get_max_body(&self) -> usize {
        self.max_body
    }
    /// Returns the configured max_crawl_pages.
    pub fn get_max_crawl_pages(&self) -> usize {
        self.max_crawl_pages
    }
    /// Returns the configured max_crawl_depth.
    pub fn get_max_crawl_depth(&self) -> usize {
        self.max_crawl_depth
    }

    /// Returns the configured output.
    pub fn get_output(&self) -> &Path {
        &self.output
    }
    /// Returns the configured assets.
    pub fn get_assets(&self) -> &[PathBuf] {
        &self.assets
    }
    /// Returns the configured routes.
    pub fn get_routes(&self) -> &[String] {
        &self.routes
    }
    /// Returns the configured collections.
    pub fn get_collections(&self) -> &[MarkdownCollection] {
        &self.collections
    }
    /// Returns the configured crawl.
    pub fn get_crawl(&self) -> bool {
        self.crawl
    }
    /// Returns the configured export routes.
    pub fn get_export_routes(&self) -> bool {
        self.export_routes
    }
    /// Returns the configured smart punctuation.
    pub fn get_smart_punctuation(&self) -> bool {
        self.smart_punctuation
    }
    /// Returns the configured fail on broken links.
    pub fn get_fail_on_broken_links(&self) -> bool {
        self.fail_on_broken_links
    }
    /// Returns the configured serve drafts.
    pub fn get_serve_drafts(&self) -> bool {
        self.serve_drafts
    }
    /// Returns the configured providers.
    pub fn get_providers(&self) -> &[Arc<dyn RouteProvider>] {
        &self.providers
    }
    /// Returns the configured tasks.
    pub fn get_tasks(&self) -> &[Arc<dyn BuildTask>] {
        &self.tasks
    }

    /// Whether to write sitemap.xml.
    pub fn sitemap(&mut self, value: bool) -> &mut Self {
        self.sitemap = value;
        self
    }

    /// Maximum duration per render.
    pub fn timeout(&mut self, value: Duration) -> &mut Self {
        self.timeout = value;
        self
    }

    /// Maximum response size in bytes.
    pub fn max_body(&mut self, value: usize) -> &mut Self {
        self.max_body = value;
        self
    }

    /// Maximum number of newly discovered pages.
    pub fn max_crawl_pages(&mut self, value: usize) -> &mut Self {
        self.max_crawl_pages = value;
        self
    }

    /// Maximum distance from an explicitly planned page.
    pub fn max_crawl_depth(&mut self, value: usize) -> &mut Self {
        self.max_crawl_depth = value;
        self
    }

    /// Sets the output directory. A build with drafts uses the same name with `-drafts`.
    pub fn output_dir(&mut self, path: impl Into<PathBuf>) -> &mut Self {
        self.output = path.into();
        self
    }

    /// Adds one URL path to export, such as `/about`.
    pub fn route(&mut self, path: impl Into<String>) -> &mut Self {
        self.routes.push(path.into());
        self
    }

    /// Adds one URL path for each value, such as `/projects/{slug}` with `["a", "b"]`.
    ///
    /// The pattern must contain `{slug}` exactly once.
    pub fn routes_from(
        &mut self,
        pattern: &str,
        values: impl IntoIterator<Item = impl AsRef<str>>,
    ) -> &mut Self {
        if pattern.matches("{slug}").count() != 1 {
            self.invalid.push(format!(
                "routes_from pattern {pattern} must contain {{slug}} exactly once"
            ));
        }
        for value in values {
            let value = value.as_ref();
            if !valid_slug(value) {
                self.invalid.push(format!(
                    "routes_from value {value:?} is not a valid slug. {SLUG_HINT}"
                ));
            }
            self.routes.push(pattern.replace("{slug}", value));
        }
        self
    }

    /// Adds a Markdown collection.
    pub fn collection(&mut self, collection: MarkdownCollection) -> &mut Self {
        self.collections.push(collection);
        self
    }

    /// Exports every `GET` route and every redirect route of the application that has no
    /// parameters, such as `route.get("/about", ..)` and `route.permanent_redirect("/old", "/new")`.
    ///
    /// Routes with parameters still need [`route`](Self::route), [`routes_from`](Self::routes_from)
    /// or a [`RouteProvider`]. Routes below `/_`, which are internal to Laravel, are left out.
    /// Enable this only if every such route is public.
    pub fn export_routes(&mut self, enabled: bool) -> &mut Self {
        self.export_routes = enabled;
        self
    }

    /// Follows the `<a href>` links of each exported page and exports the pages they point to.
    ///
    /// The configured routes are the entry points. A link that the application cannot render
    /// fails the build. Enable this only if every page that is reachable by a link is public.
    pub fn crawl(&mut self, enabled: bool) -> &mut Self {
        self.crawl = enabled;
        self
    }

    /// Writes typographic punctuation in Markdown: `'` becomes `’`, `"a"` becomes `“a”`, `--`
    /// becomes `–`, and `...` becomes `…`.
    pub fn smart_punctuation(&mut self, enabled: bool) -> &mut Self {
        self.smart_punctuation = enabled;
        self
    }

    /// Makes `russet:build` fail, without a change to the output, if a page has a broken link.
    pub fn fail_on_broken_links(&mut self, enabled: bool) -> &mut Self {
        self.fail_on_broken_links = enabled;
        self
    }

    /// Shows drafts and future-dated entries when the application runs as a server.
    pub fn serve_drafts(&mut self, enabled: bool) -> &mut Self {
        self.serve_drafts = enabled;
        self
    }

    /// Adds a directory whose files are copied to the output root.
    pub fn asset_dir(&mut self, path: impl Into<PathBuf>) -> &mut Self {
        self.assets.push(path.into());
        self
    }

    /// Adds a provider of URL paths that are known only at build time.
    pub fn route_provider(&mut self, provider: impl RouteProvider + 'static) -> &mut Self {
        self.providers.push(Arc::new(provider));
        self
    }

    /// Adds a custom step to the build.
    pub fn build_task(&mut self, task: impl BuildTask + 'static) -> &mut Self {
        self.tasks.push(Arc::new(task));
        self
    }

    /// The output directory for a normal build or for a build with drafts.
    ///
    /// A build with drafts writes to a sibling directory with the suffix `-drafts`.
    pub(crate) fn output_for(&self, drafts: bool) -> PathBuf {
        match self.output.file_name() {
            Some(name) if drafts => {
                let mut name = name.to_owned();
                name.push("-drafts");
                self.output.with_file_name(name)
            }
            _ => self.output.clone(),
        }
    }

    /// Opt independent public HTML routes into on-demand publication on Linux.
    ///
    /// Use exact canonical paths, such as `/products/1/`, already selected with
    /// `route` or `routes_from`. Changing one must not affect any other listed
    /// route. All unlisted outputs are rebuilt. Change `release` and run a full
    /// build when code, templates, shared data or configuration change.
    pub fn revalidation(
        &mut self,
        release: impl Into<String>,
        paths: impl IntoIterator<Item = impl Into<String>>,
    ) -> &mut Self {
        self.revalidation = Some(crate::revalidation::Policy {
            release: release.into(),
            paths: paths.into_iter().map(Into::into).collect(),
        });
        self
    }

    pub(crate) fn validate(&self) -> Result<()> {
        if let Some(message) = self.invalid.first() {
            return Err(BuildError::config(message.clone()));
        }
        self.validate_limits()?;
        if let Some(policy) = &self.revalidation {
            policy.validate(self)?;
        }
        self.validate_collections()?;
        if let Some(index) = &self.search {
            index.validate(self)?;
        }
        self.validate_directories()?;
        for path in self
            .routes
            .iter()
            .chain(&self.ignored)
            .chain(&self.prefixes)
        {
            validate_url_path(path)?;
        }
        Ok(())
    }

    fn validate_collections(&self) -> Result<()> {
        let mut names = std::collections::BTreeSet::new();
        for collection in &self.collections {
            collection.validate()?;
            #[cfg(feature = "inertia")]
            if collection.uses_inertia() && !self.inertia {
                return Err(BuildError::config(
                    "enable inertia(true) for Inertia collections",
                ));
            }
            if !names.insert(&collection.name) {
                return Err(BuildError::config(format!(
                    "duplicate collection {}",
                    collection.name
                )));
            }
        }
        Ok(())
    }

    fn validate_limits(&self) -> Result<()> {
        if self.concurrency == 0 {
            return Err(BuildError::config("render_concurrency must be positive"));
        }
        if self.timeout.is_zero()
            || self.max_body == 0
            || self.max_crawl_pages == 0
            || self.max_crawl_depth == 0
        {
            return Err(BuildError::config(
                "timeout, max_body, max_crawl_pages and max_crawl_depth must be positive",
            ));
        }
        Ok(())
    }

    fn validate_directories(&self) -> Result<()> {
        ensure_relative(&self.output)?;
        if first_component_in(&self.output, &RESERVED_OUTPUT) {
            return Err(BuildError::config(format!(
                "output directory {} must not replace an application directory",
                self.output.display()
            )));
        }
        for asset in &self.assets {
            ensure_relative(asset)?;
            if asset
                .components()
                .any(|c| PRIVATE_ASSETS.iter().any(|name| c.as_os_str() == *name))
            {
                return Err(BuildError::config(format!(
                    "asset directory {} is not a public directory",
                    asset.display()
                )));
            }
        }
        self.ensure_output_is_separate(&self.output)
    }

    /// Checks that `output` does not contain, and is not inside, a source directory.
    pub(crate) fn ensure_output_is_separate(&self, output: &Path) -> Result<()> {
        let sources = self
            .assets
            .iter()
            .chain(self.collections.iter().map(|c| &c.directory));
        for source in sources {
            if source.starts_with(output) || output.starts_with(source) {
                return Err(BuildError::config(format!(
                    "output directory {} overlaps source directory {}",
                    output.display(),
                    source.display()
                )));
            }
        }
        Ok(())
    }
}

fn first_component_in(path: &Path, names: &[&str]) -> bool {
    path.components()
        .next()
        .is_some_and(|c| names.iter().any(|name| c.as_os_str() == *name))
}

/// A directory of Markdown files that is published as a set of pages.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct MarkdownCollection {
    /// The name of the collection, such as `blog`.
    pub name: String,
    /// The source directory. The default is `content/<name>`.
    pub directory: PathBuf,
    /// The URL pattern of an entry. The default is `/<name>/{slug}/`.
    ///
    /// `{slug}` is the file name, such as `hello` for `content/blog/2026/hello.md`. `{path}` is
    /// the path in the collection directory, such as `2026/hello`.
    pub permalink: String,
    /// The view for an entry. The default is `russet::post`.
    pub template: String,
    /// The URL path and the view of the listing page.
    pub index: Option<(String, String)>,
    /// The number of entries on one listing page. The default is all entries on one page.
    pub per_page: Option<usize>,
    /// The RSS and Atom feeds.
    pub feeds: Vec<Feed>,
    /// The taxonomies, such as `tags`.
    pub taxonomies: Vec<Taxonomy>,
    /// Whether raw HTML in Markdown is kept. The default is false.
    pub raw_html: bool,
    /// The type of the front matter fields that Russet does not read.
    pub(crate) data_type: DataType,
    #[cfg(feature = "inertia")]
    pub(crate) entry_component: Option<String>,
    #[cfg(feature = "inertia")]
    pub(crate) selected_entries_only: bool,
    #[cfg(feature = "inertia")]
    pub(crate) index_component: Option<String>,
    #[cfg(feature = "inertia")]
    pub(crate) public_fields: Vec<String>,
}

impl MarkdownCollection {
    /// A collection of the files in `content/<name>`, published at `/<name>/{slug}/`.
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        Self {
            directory: PathBuf::from("content").join(&name),
            permalink: format!("/{name}/{{slug}}/"),
            name,
            template: "russet::post".into(),
            index: None,
            per_page: None,
            feeds: Vec::new(),
            taxonomies: Vec::new(),
            raw_html: false,
            data_type: DataType::of::<Metadata>(),
            #[cfg(feature = "inertia")]
            entry_component: None,
            #[cfg(feature = "inertia")]
            selected_entries_only: false,
            #[cfg(feature = "inertia")]
            index_component: None,
            #[cfg(feature = "inertia")]
            public_fields: Vec::new(),
        }
    }

    /// Reads the front matter of each entry into `T`, and fails the build if a file does not
    /// match it.
    ///
    /// `T` receives every field except the ones that Russet reads: `title`,
    /// `description`, `date`, `updated`, `slug`, `aliases`, `draft`, `search`, `tags` and `template`. Read the value
    /// with [`ContentEntry::data`](crate::ContentEntry::data). Templates receive it as `page.data`. Without this call, the
    /// data is a [`Metadata`](crate::Metadata) map.
    ///
    /// ```
    /// use russet::MarkdownCollection;
    /// use serde::{Deserialize, Serialize};
    /// #[derive(Deserialize, Serialize)]
    /// struct Post {
    ///     author: String,
    /// }
    ///
    /// MarkdownCollection::new("blog").front_matter::<Post>();
    /// ```
    pub fn front_matter<T>(mut self) -> Self
    where
        T: DeserializeOwned + Serialize + Send + Sync + 'static,
    {
        self.data_type = DataType::of::<T>();
        self
    }

    /// Sets the source directory, relative to the base directory of the application.
    pub fn directory(mut self, path: impl Into<PathBuf>) -> Self {
        self.directory = path.into();
        self
    }

    /// Sets the URL pattern of an entry, such as `/blog/{slug}/` or `/docs/{path}/`.
    ///
    /// `{slug}` is the file name without `.md`, and must be one full segment. `{path}` is the
    /// path of the file in the collection directory without `.md`, such as `guides/install`, and
    /// must be the last segment. For a file named `index.md`, both are the name or the path of its
    /// directory. The `slug` field of the front matter replaces either.
    pub fn permalink(mut self, path: impl Into<String>) -> Self {
        self.permalink = path.into();
        self
    }

    /// Sets the view of an entry. The `template` field of the front matter replaces it.
    /// Replaces a fixed Inertia renderer but keeps a selective `inertia_template`.
    pub fn template(mut self, name: impl Into<String>) -> Self {
        #[cfg(feature = "inertia")]
        if !self.selected_entries_only {
            self.entry_component = None;
        }
        self.template = name.into();
        self
    }

    /// Adds a listing page at `path`, rendered with the view `template`.
    pub fn index(mut self, path: impl Into<String>, template: impl Into<String>) -> Self {
        #[cfg(feature = "inertia")]
        {
            self.index_component = None;
        }
        self.index = Some((path.into(), template.into()));
        self
    }

    /// Splits the listing page into pages of `per_page` entries.
    ///
    /// Page 1 is the listing page, such as `/blog/`. Page 2 is `/blog/page/2/`, and so on.
    /// `/blog/page/1/` redirects to `/blog/`.
    pub fn paginate(mut self, per_page: usize) -> Self {
        self.per_page = Some(per_page);
        self
    }

    /// Adds a feed. A path, such as `"/rss.xml"`, adds an RSS feed. Use [`Feed::atom`] for an
    /// Atom feed. The path must end in `.xml`. Call it again for more feeds, such as an RSS and
    /// an Atom feed, or a feed for the site and one for the section.
    pub fn feed(mut self, feed: impl Into<Feed>) -> Self {
        self.feeds.push(feed.into());
        self
    }

    /// Adds a taxonomy: a list of the terms of a front matter field, and a page for each term.
    /// A name, such as `"tags"`, publishes `/tags/` and `/tags/<term>/` with the default views.
    /// Use [`Taxonomy`] to set the path and the views. Term pages have pages of the size that
    /// [`Self::paginate`] sets.
    pub fn taxonomy(mut self, taxonomy: impl Into<Taxonomy>) -> Self {
        self.taxonomies.push(taxonomy.into());
        self
    }

    /// Keeps raw HTML in Markdown. Enable this only for content that you trust.
    pub fn raw_html(mut self, enabled: bool) -> Self {
        self.raw_html = enabled;
        self
    }

    /// Returns true if the permalink has `{path}`, so the URL of an entry follows its directory.
    pub(crate) fn uses_path(&self) -> bool {
        self.permalink.contains("{path}")
    }

    /// The URL path of the entry with `slug`.
    pub(crate) fn entry_path(&self, slug: &str) -> String {
        let placeholder = if self.uses_path() { "{path}" } else { "{slug}" };
        // The root `index.md` of a `{path}` collection has an empty path.
        self.permalink.replace(placeholder, slug).replace("//", "/")
    }

    /// The URL path that a `{path}` collection starts at, such as `/docs/`.
    pub(crate) fn path_prefix(&self) -> &str {
        self.permalink.split("{path}").next().unwrap_or("/")
    }

    /// Returns true if a `{path}` collection has an `index.md` at its root, below `base`. Then
    /// the collection serves the URL that it starts at, such as `/docs/`.
    pub(crate) fn has_root(&self, base: &Path) -> bool {
        self.uses_path() && base.join(&self.directory).join("index.md").is_file()
    }

    /// Returns true if bundle files are published in the directory of an entry.
    pub(crate) fn has_entry_directories(&self) -> bool {
        self.permalink.ends_with("{slug}/") || self.permalink.ends_with("{path}/")
    }

    fn validate(&self) -> Result<()> {
        let name = &self.name;
        #[cfg(feature = "inertia")]
        if self.selected_entries_only && self.entry_component.as_ref() == Some(&self.template) {
            return Err(BuildError::config(format!(
                "collection {name}: template and inertia_template must have different names"
            )));
        }
        if !valid_slug(name) {
            return Err(BuildError::config(format!(
                "invalid collection name {name:?}. {SLUG_HINT}"
            )));
        }
        ensure_relative(&self.directory)?;
        let segments: Vec<&str> = self.permalink.split('/').collect();
        let count = |placeholder: &str| segments.iter().filter(|s| **s == placeholder).count();
        let valid = match (count("{slug}"), count("{path}")) {
            (1, 0) => true,
            // `{path}` has slashes, so it must be the last segment.
            (0, 1) => matches!(segments.as_slice(), [.., "{path}"] | [.., "{path}", ""]),
            _ => false,
        };
        if !valid || self.permalink.matches('{').count() != 1 {
            return Err(BuildError::config(format!(
                "permalink of collection {name} must have {{slug}} as one segment, or {{path}} as the last segment"
            )));
        }
        validate_url_path(&self.entry_path("example"))?;
        if let Some((path, _)) = &self.index {
            validate_url_path(path)?;
        }
        match self.per_page {
            Some(0) => {
                return Err(BuildError::config(format!(
                    "collection {name} must have at least one entry per page"
                )));
            }
            Some(_) if self.index.is_none() => {
                return Err(BuildError::config(format!(
                    "collection {name} needs an index to paginate"
                )));
            }
            _ => {}
        }
        let mut taxonomies = std::collections::BTreeSet::new();
        for taxonomy in &self.taxonomies {
            taxonomy.validate(name)?;
            if !taxonomies.insert(&taxonomy.name) {
                return Err(BuildError::config(format!(
                    "duplicate taxonomy {} in collection {name}",
                    taxonomy.name
                )));
            }
        }
        for feed in &self.feeds {
            if let Some(home) = &feed.home {
                validate_url_path(home)?;
            }
            validate_url_path(&feed.path)?;
            if !feed.path.ends_with(".xml") {
                return Err(BuildError::config(format!(
                    "feed path {} of collection {name} must end in .xml",
                    feed.path
                )));
            }
        }
        Ok(())
    }

    /// The URL path of listing page `page`. Page 1 is the index.
    pub(crate) fn page_path(&self, page: usize) -> Option<String> {
        let (index, _) = self.index.as_ref()?;
        Some(listing_path(index, page))
    }

    /// Include the page-one redirect after the canonical pages.
    pub(crate) fn listing_paths<'a>(
        &self,
        first: &'a str,
        count: usize,
    ) -> impl Iterator<Item = String> + 'a {
        (1..=self.page_count(count))
            .map(move |page| listing_path(first, page))
            .chain(self.per_page.map(|_| numbered_path(first, 1)))
    }

    /// The number of listing pages for `entries` entries. There is always at least one page.
    pub(crate) fn page_count(&self, entries: usize) -> usize {
        self.per_page
            .map_or(1, |per_page| entries.div_ceil(per_page).max(1))
    }
}

fn numbered_path(first: &str, page: usize) -> String {
    format!("{}/page/{page}/", first.trim_end_matches('/'))
}

pub(crate) fn listing_path(first: &str, page: usize) -> String {
    if page == 1 {
        first.to_owned()
    } else {
        numbered_path(first, page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(configure: impl FnOnce(&mut RussetConfig)) -> String {
        let mut config = RussetConfig::default();
        configure(&mut config);
        config.validate().unwrap_err().to_string()
    }

    #[test]
    fn defaults_are_valid() {
        assert!(RussetConfig::default().validate().is_ok());
    }

    #[test]
    fn routes_from_expands_one_placeholder() {
        let mut config = RussetConfig::default();
        config.routes_from("/projects/{slug}", ["a", "b"]);
        assert_eq!(config.routes, ["/projects/a", "/projects/b"]);
        assert!(config.validate().is_ok());
    }

    #[test]
    fn routes_from_reports_bad_patterns_and_values() {
        let pattern = error(|c| {
            c.routes_from("/projects", ["a"]);
        });
        assert!(pattern.contains("/projects"), "{pattern}");
        let value = error(|c| {
            c.routes_from("/projects/{slug}", ["a/b"]);
        });
        assert!(value.contains("a/b"), "{value}");
        let hint = error(|c| {
            c.routes_from("/releases/{slug}", ["v1.2"]);
        });
        assert!(
            hint.contains("v1.2") && hint.contains("ASCII letters") && !hint.contains("v12"),
            "{hint}"
        );
    }

    #[test]
    fn drafts_use_a_sibling_output_directory() {
        let mut config = RussetConfig::default();
        config.output_dir("build/site");
        assert_eq!(config.output_for(false), Path::new("build/site"));
        assert_eq!(config.output_for(true), Path::new("build/site-drafts"));
    }

    #[test]
    fn rejects_unsafe_output_directories() {
        for output in ["", "/tmp/site", "../site", "public", "src/site", "content"] {
            error(|c| {
                c.output_dir(output);
            });
        }
    }

    #[test]
    fn rejects_output_that_overlaps_a_source() {
        let message = error(|c| {
            c.output_dir("site").asset_dir("site/assets");
        });
        assert!(message.contains("overlaps"), "{message}");
        let mut config = RussetConfig::default();
        config.asset_dir("_site-drafts/assets");
        assert!(config.validate().is_ok());
        assert!(
            config
                .ensure_output_is_separate(&config.output_for(true))
                .is_err()
        );
    }

    #[test]
    fn rejects_private_asset_directories() {
        for asset in ["src", "storage/app", "../public", ".env"] {
            error(|c| {
                c.asset_dir(asset);
            });
        }
    }

    #[test]
    fn path_permalinks_end_with_the_path() {
        for permalink in ["/docs/{path}/", "/docs/{path}", "/{path}/"] {
            let mut config = RussetConfig::default();
            config.collection(MarkdownCollection::new("docs").permalink(permalink));
            assert!(config.validate().is_ok(), "{permalink}");
        }
        let docs = MarkdownCollection::new("docs").permalink("/docs/{path}/");
        assert_eq!(docs.entry_path("cli/install"), "/docs/cli/install/");
        assert!(docs.has_entry_directories());
    }

    #[test]
    fn listing_pages_have_paths_and_a_count() {
        let blog = MarkdownCollection::new("blog")
            .index("/blog/", "blog")
            .paginate(10);
        assert_eq!(blog.page_path(1).as_deref(), Some("/blog/"));
        assert_eq!(blog.page_path(3).as_deref(), Some("/blog/page/3/"));
        assert_eq!(blog.page_count(0), 1);
        assert_eq!(blog.page_count(10), 1);
        assert_eq!(blog.page_count(11), 2);
        let root = MarkdownCollection::new("blog").index("/", "blog");
        assert_eq!(root.page_path(2).as_deref(), Some("/page/2/"));
        assert_eq!(root.page_count(500), 1);
        assert!(root.listing_paths("/", 500).eq(["/"]));
        assert_eq!(MarkdownCollection::new("blog").page_path(1), None);
    }

    #[test]
    fn rejects_invalid_collections() {
        for collection in [
            MarkdownCollection::new("my blog"),
            MarkdownCollection::new("blog").directory("../content"),
            MarkdownCollection::new("blog").permalink("/blog/"),
            MarkdownCollection::new("blog").permalink("/blog/post-{slug}/"),
            MarkdownCollection::new("blog").permalink("/{slug}/{slug}/"),
            MarkdownCollection::new("blog").permalink("/{path}/{slug}/"),
            MarkdownCollection::new("docs").permalink("/docs/{path}/more/"),
            MarkdownCollection::new("docs").permalink("/docs/x{path}/"),
            MarkdownCollection::new("blog").permalink("blog/{slug}"),
            MarkdownCollection::new("blog").index("/blog?page=1", "blog"),
            MarkdownCollection::new("blog").feed("/feed"),
            MarkdownCollection::new("blog").feed(Feed::atom("/atom")),
            MarkdownCollection::new("blog").paginate(10),
            MarkdownCollection::new("blog")
                .index("/blog", "blog")
                .paginate(0),
        ] {
            let name = format!("{collection:?}");
            let mut config = RussetConfig::default();
            config.collection(collection);
            assert!(config.validate().is_err(), "{name}");
        }
        let duplicate = error(|c| {
            c.collection(MarkdownCollection::new("blog"))
                .collection(MarkdownCollection::new("blog"));
        });
        assert!(
            duplicate.contains("duplicate collection blog"),
            "{duplicate}"
        );
        let name = error(|c| {
            c.collection(MarkdownCollection::new("My Posts"));
        });
        assert!(
            name.contains("My Posts") && name.contains("underscores"),
            "{name}"
        );
    }

    #[test]
    fn positive_limits_and_strict_links_are_the_defaults() {
        let c = RussetConfig::default();
        assert!(c.fail_on_broken_links);
        assert_eq!(c.get_max_crawl_pages(), 10000);
        assert_eq!(c.get_max_crawl_depth(), 32);
        for set in [
            |c: &mut RussetConfig| {
                c.max_crawl_depth(0);
            },
            |c: &mut RussetConfig| {
                c.max_crawl_pages(0);
            },
            |c: &mut RussetConfig| {
                c.max_body(0);
            },
            |c: &mut RussetConfig| {
                c.timeout(Duration::ZERO);
            },
        ] {
            assert!(error(set).contains("positive"));
        }
    }
    #[test]
    fn pagination_covers_every_entry_once() {
        for size in 1..=32 {
            let collection = MarkdownCollection::new("blog")
                .index("/blog/", "list")
                .paginate(size);
            for count in 0..=256 {
                let pages = collection.page_count(count);
                assert!(pages >= 1 && pages * size >= count);
                assert!(pages == 1 || (pages - 1) * size < count);
                let mut paths = collection.listing_paths("/blog/", count);
                assert_eq!(paths.next().as_deref(), Some("/blog/"));
                for page in 2..=pages {
                    assert_eq!(paths.next(), Some(format!("/blog/page/{page}/")));
                }
                assert_eq!(paths.next().as_deref(), Some("/blog/page/1/"));
                assert_eq!(paths.next(), None);
            }
        }
    }
}
