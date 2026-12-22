//! The export plan: every page and asset of a build, validated before rendering starts.
use crate::{
    BuildError, BuildOptions, ContentRepository, Result, RussetConfig,
    paths::{
        encode_relative, ensure_no_symlink, ensure_relative, file_output_path, output_path,
        validate_url_path,
    },
    publish::MANIFEST,
    site::SiteUrl,
};
use laravel::Application;
use serde::{Serialize, Serializer};
use std::{
    collections::{HashMap, HashSet},
    fmt,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

/// Hidden asset directories that are safe to publish.
const PUBLIC_HIDDEN: [&str; 2] = [".well-known", ".vite"];

/// One page to render and publish.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct ExportTarget {
    /// The path that is requested from the application, such as `/about`.
    pub request_path: String,
    /// The published URL path without the deployment prefix, such as `/about/`.
    pub canonical_path: String,
    /// The output file relative to the output directory, such as `about/index.html`.
    pub output_path: PathBuf,
    /// Where the target comes from.
    pub source: ExportSource,
    /// The location that the route redirects to. It is known only after the route is rendered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub redirect: Option<String>,
    /// True if the page has `<meta name="robots">` with `noindex`. It is known only after the
    /// route is rendered.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub noindex: bool,
}

impl ExportTarget {
    pub(crate) fn indexable(&self, content: &ContentRepository) -> bool {
        self.request_path != crate::export::NOT_FOUND_PAGE
            && self.redirect.is_none()
            && !self.noindex
            && crate::paths::is_page(&self.output_path)
            && !content.preview_only(&self.canonical_path)
    }

    /// Creates the target for a URL path, such as `/about`. A bundle file is always a file, even
    /// without an extension.
    pub(crate) fn new(path: &str, source: ExportSource) -> Result<Self> {
        let (canonical_path, output_path) = match source {
            ExportSource::BundleFile { .. } => file_output_path(path)?,
            _ => output_path(path)?,
        };
        let request_path = match path.trim_end_matches('/') {
            "" => "/".to_owned(),
            trimmed => trimmed.to_owned(),
        };
        Ok(Self {
            request_path,
            canonical_path,
            output_path,
            source,
            redirect: None,
            noindex: false,
        })
    }
}

/// Where an export target comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExportSource {
    /// A path from `route` or `routes_from`.
    Route,
    /// A route of the application, found with `export_routes`.
    Registered,
    /// A path from a [`RouteProvider`].
    Programmatic,
    /// The listing page of a collection.
    CollectionIndex {
        /// The name of the collection.
        collection: String,
    },
    /// One entry of a collection.
    CollectionEntry {
        /// The name of the collection.
        collection: String,
        /// The slug of the entry.
        slug: String,
    },
    /// A static redirect from an entry's front matter.
    CollectionAlias {
        /// The name of the collection.
        collection: String,
        /// The entry's application path, without the deployment prefix.
        permalink: String,
    },
    /// A file of a page bundle, such as an image next to `index.md`.
    BundleFile {
        /// The name of the collection.
        collection: String,
        /// The slug of the entry that has the file.
        slug: String,
    },
    /// The feed of a collection.
    Feed {
        /// The name of the collection.
        collection: String,
    },
    /// The list of terms of a taxonomy, or a page of one term.
    Taxonomy {
        /// The name of the collection.
        collection: String,
        /// The name of the taxonomy.
        taxonomy: String,
    },
    /// A page that a crawl found through a link on the page `from`.
    Crawled {
        /// The URL path of the page that has the link.
        from: String,
    },
}

impl crate::MarkdownCollection {
    pub(crate) fn index_source(&self) -> ExportSource {
        ExportSource::CollectionIndex {
            collection: self.name.clone(),
        }
    }

    pub(crate) fn taxonomy_source(&self, taxonomy: &crate::Taxonomy) -> ExportSource {
        ExportSource::Taxonomy {
            collection: self.name.clone(),
            taxonomy: taxonomy.name.clone(),
        }
    }
}

impl crate::ContentEntry {
    pub(crate) fn source(&self) -> ExportSource {
        ExportSource::CollectionEntry {
            collection: self.collection.clone(),
            slug: self.slug.clone(),
        }
    }

    pub(crate) fn bundle_source(&self) -> ExportSource {
        ExportSource::BundleFile {
            collection: self.collection.clone(),
            slug: self.slug.clone(),
        }
    }
}

impl fmt::Display for ExportSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Route => f.write_str("route"),
            Self::Programmatic => f.write_str("programmatic"),
            Self::Registered => f.write_str("registered"),
            Self::CollectionIndex { collection } => write!(f, "collection:{collection}"),
            Self::CollectionEntry { collection, .. } => write!(f, "markdown:{collection}"),
            Self::CollectionAlias { collection, .. } => write!(f, "alias:{collection}"),
            Self::BundleFile { collection, .. } => write!(f, "file:{collection}"),
            Self::Feed { collection } => write!(f, "feed:{collection}"),
            Self::Taxonomy {
                collection,
                taxonomy,
            } => write!(f, "taxonomy:{collection}/{taxonomy}"),
            Self::Crawled { .. } => f.write_str("crawled"),
        }
    }
}

impl Serialize for ExportSource {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// Supplies URL paths that are known only at build time, such as one path for each database row.
#[async_trait::async_trait]
pub trait RouteProvider: Send + Sync {
    /// Returns concrete URL paths to export, such as `/projects/rust`.
    async fn paths(&self, app: &Application) -> Result<Vec<String>>;
}

/// An asset file to copy: its source and its path relative to the output directory.
pub(crate) struct Asset {
    pub source: PathBuf,
    pub output_path: PathBuf,
}

pub(crate) struct Plan {
    /// Keep the writer lock from discovery through publication.
    pub lock: Option<std::fs::File>,
    pub targets: Vec<ExportTarget>,
    pub content: ContentRepository,
    pub assets: Vec<Asset>,
    pub site: SiteUrl,
    /// The absolute output directory.
    pub output: PathBuf,
    /// The output files that are in use. A crawl adds the pages that it finds.
    pub outputs: OutputPaths,
    pub discovery: std::time::Duration,
}

impl Plan {
    /// Boots the application, reads the content, and validates every output of the build.
    ///
    /// A publisher holds the output lock before it takes its content snapshot.
    pub(crate) async fn create(
        app: &Application,
        options: &BuildOptions,
        publishing: bool,
    ) -> Result<Self> {
        // The provider checks the same things when the application boots. Check them first, so a
        // build reports them with their own error types.
        let config = app.config().section::<RussetConfig>();
        config.validate()?;
        let site = SiteUrl::parse(&app.config().app.url)?;
        app.boot().await?;
        let base = &app.config().app.base_path;
        let output = config.output_for(options.drafts);
        config.ensure_output_is_separate(&output)?;
        let sources = config
            .assets
            .iter()
            .chain(config.collections.iter().map(|c| &c.directory));
        for path in sources.chain([&output]) {
            ensure_no_symlink(base, path)?;
        }
        let output = base.join(output);
        let lock = publishing
            .then(|| crate::publish::lock(&output))
            .transpose()?;
        let started = std::time::Instant::now();
        let content = ContentRepository::discover(base, config, options.drafts)?;

        let discovery = started.elapsed();
        let mut candidates: Vec<(String, ExportSource)> = config
            .routes
            .iter()
            .map(|path| (path.clone(), ExportSource::Route))
            .collect();
        app.scope(async || {
            crate::provider::with_snapshot(content.clone(), async {
                for provider in &config.providers {
                    for path in provider.paths(app).await? {
                        candidates.push((path, ExportSource::Programmatic));
                    }
                }
                Ok::<(), BuildError>(())
            })
            .await
        })
        .await?;
        for collection in &config.collections {
            let name = &collection.name;
            let entries = content.iter_collection(name);
            if let Some((index, _)) = &collection.index {
                for path in collection.listing_paths(index, entries.len()) {
                    candidates.push((path, collection.index_source()));
                }
            }
            for taxonomy in &collection.taxonomies {
                let source = || collection.taxonomy_source(taxonomy);
                candidates.push((taxonomy.path.clone(), source()));
                for term in content.terms(name, &taxonomy.name) {
                    for path in collection.listing_paths(&term.permalink, term.count) {
                        candidates.push((path, source()));
                    }
                }
            }
            for feed in &collection.feeds {
                let source = ExportSource::Feed {
                    collection: name.clone(),
                };
                candidates.push((feed.path.clone(), source));
            }
            for entry in entries {
                candidates.push((entry.permalink.clone(), entry.source()));
                for asset in &entry.assets {
                    let file = entry
                        .relative_asset(asset)
                        .ok_or_else(|| BuildError::content(asset, "outside bundle"))?;
                    let path = format!("{}{}", entry.permalink, encode_relative(file));
                    validate_url_path(&path).map_err(|e| BuildError::content(asset, e))?;
                    candidates.push((path, entry.bundle_source()));
                }
            }
        }

        if let Some(index) = &config.search {
            candidates.push((index.path.clone(), ExportSource::Route));
        }
        // Registered routes that the configuration, providers and collections do not list. A
        // collection that serves its root, such as `/docs/` from `index.md`, lists it only if the
        // entry is in the build. A route that cannot be published stays in the list, so the
        // build fails with its path.
        if config.export_routes {
            let published = |path: &str| output_path(path).ok().map(|(published, _)| published);
            let listed: HashSet<String> = candidates
                .iter()
                .filter_map(|(path, _)| published(path))
                .chain(
                    config
                        .collections
                        .iter()
                        .filter(|collection| collection.has_root(base))
                        .filter_map(|collection| published(collection.path_prefix())),
                )
                .collect();
            for path in registered_routes(app) {
                if published(&path).is_none_or(|published| !listed.contains(&published)) {
                    candidates.push((path, ExportSource::Registered));
                }
            }
        }

        // Add aliases after route discovery so an alias cannot suppress a registered route.
        for entry in content.all() {
            for alias in &entry.aliases {
                candidates.push((
                    alias.clone(),
                    ExportSource::CollectionAlias {
                        collection: entry.collection.clone(),
                        permalink: entry.permalink.clone(),
                    },
                ));
            }
        }

        let mut outputs = OutputPaths::default();
        #[cfg(feature = "inertia")]
        if config.inertia {
            outputs.insert(Path::new(crate::inertia::ROOT), "Inertia navigation data")?;
        }
        let mut targets = Vec::with_capacity(candidates.len());
        for (path, source) in candidates {
            let target = ExportTarget::new(&path, source)?;
            outputs.insert_target(&target)?;
            targets.push(target);
        }
        targets.sort_by(|a, b| a.canonical_path.cmp(&b.canonical_path));

        outputs.insert(Path::new(MANIFEST), "manifest")?;
        if config.sitemap {
            outputs.insert(Path::new("sitemap.xml"), "sitemap")?;
        }
        let assets = discover_assets(base, &config.assets, &mut outputs)?;
        Ok(Self {
            lock,
            targets,
            content,
            assets,
            site,
            output,
            outputs,
            discovery,
        })
    }
}

/// The routes of the application that a build can export without more information: `GET`
/// routes and redirect routes, with no parameters and no domain. Routes below `/_`, such as
/// `/_workflow/resume`, are internal to Laravel and are left out.
fn registered_routes(app: &Application) -> Vec<String> {
    app.routes()
        .iter()
        .filter(|route| {
            let get = route.methods.iter().any(|method| method == "GET");
            let redirect = route.methods.iter().any(|method| method == "ANY")
                && route.handler.starts_with("redirect ");
            (get || redirect)
                && route.domain.is_none()
                && !route.uri.contains('{')
                && !route.uri.starts_with("/_")
        })
        .map(|route| route.uri.clone())
        .collect()
}

fn discover_assets(
    base: &Path,
    directories: &[PathBuf],
    outputs: &mut OutputPaths,
) -> Result<Vec<Asset>> {
    let mut assets = vec![];
    for directory in directories {
        let root = base.join(directory);
        if !root.exists() {
            continue;
        }
        for entry in WalkDir::new(&root).sort_by_file_name() {
            let entry = entry.map_err(|e| BuildError::content(&root, e))?;
            if entry.file_type().is_symlink() {
                return Err(BuildError::Symlink(entry.into_path()));
            }
            if !entry.file_type().is_file() {
                continue;
            }
            let Ok(relative) = entry.path().strip_prefix(&root) else {
                continue;
            };
            let hidden = relative.components().any(|c| {
                let name = c.as_os_str().to_string_lossy();
                name.starts_with('.') && !PUBLIC_HIDDEN.contains(&name.as_ref())
            });
            if hidden {
                return Err(BuildError::HiddenAsset(relative.to_owned()));
            }
            outputs.insert(relative, format!("asset {}", relative.display()))?;
            assets.push(Asset {
                output_path: relative.to_owned(),
                source: entry.into_path(),
            });
        }
    }
    Ok(assets)
}

/// The set of output files of a build.
///
/// Paths are compared without ASCII case, because some filesystems ignore case. A file cannot
/// have the same path as another file or as a directory of another file.
#[derive(Default)]
pub(crate) struct OutputPaths {
    /// Each file and where it comes from.
    files: HashMap<PathBuf, String>,
    /// Each directory and one file below it.
    directories: HashMap<PathBuf, PathBuf>,
}

impl OutputPaths {
    pub(crate) fn insert_target(&mut self, target: &ExportTarget) -> Result<()> {
        let origin = format!("{} ({})", target.request_path, target.source);
        self.insert(&target.output_path, origin)
    }

    /// Returns true if the output file is in use. The comparison ignores ASCII case.
    pub(crate) fn contains(&self, path: &Path) -> bool {
        let key = PathBuf::from(path.to_string_lossy().to_ascii_lowercase());
        self.files.contains_key(&key)
    }

    /// Consume an immutable plan without cloning every file name.
    pub(crate) fn into_files(self) -> HashSet<PathBuf> {
        self.files.into_keys().collect()
    }

    /// The output files, in lowercase.
    pub(crate) fn files(&self) -> HashSet<PathBuf> {
        self.files.keys().cloned().collect()
    }

    /// Return the origin of a conflicting output without reserving another file.
    pub(crate) fn conflicting_origin(&self, path: &Path) -> Option<&str> {
        let key = PathBuf::from(path.to_string_lossy().to_ascii_lowercase());
        self.files.get(self.conflict_key(&key)?).map(String::as_str)
    }

    fn conflict_key<'a>(&'a self, key: &'a Path) -> Option<&'a Path> {
        if self.files.contains_key(key) {
            Some(key)
        } else if let Some(file) = self.directories.get(key) {
            Some(file.as_path())
        } else {
            key.ancestors()
                .skip(1)
                .find(|ancestor| self.files.contains_key(*ancestor))
        }
    }

    pub(crate) fn insert(&mut self, path: &Path, origin: impl Into<String>) -> Result<()> {
        ensure_relative(path)?;
        let key = PathBuf::from(path.to_string_lossy().to_ascii_lowercase());
        if let Some(existing) = self.conflict_key(&key) {
            return Err(BuildError::Collision {
                path: path.to_owned(),
                origin: origin.into(),
                existing_path: existing.to_owned(),
                existing_origin: self.files[existing].clone(),
            });
        }
        for ancestor in key.ancestors().skip(1) {
            if !ancestor.as_os_str().is_empty() {
                self.directories
                    .entry(ancestor.to_owned())
                    .or_insert_with(|| key.clone());
            }
        }
        self.files.insert(key, origin.into());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outputs(paths: &[&str]) -> OutputPaths {
        let mut outputs = OutputPaths::default();
        for path in paths {
            outputs.insert(Path::new(path), *path).unwrap();
        }
        outputs
    }

    #[test]
    fn insertion_matches_component_prefix_conflicts_in_either_order() {
        let names = ["a", "A", "a/b", "a/B", "a/b/c", "ab", "b/a", "b", "a/bc"];
        for a in names {
            for b in names {
                for c in names {
                    let mut paths = OutputPaths::default();
                    let mut accepted = Vec::<PathBuf>::new();
                    for name in [a, b, c] {
                        let key = PathBuf::from(name.to_ascii_lowercase());
                        let conflict = accepted
                            .iter()
                            .any(|p| p.starts_with(&key) || key.starts_with(p));
                        assert_eq!(
                            paths.insert(Path::new(name), name).is_err(),
                            conflict,
                            "{a} {b} {c}"
                        );
                        if !conflict {
                            accepted.push(key);
                        }
                        assert_eq!(paths.files.len(), accepted.len());
                    }
                }
            }
        }
    }

    #[test]
    fn separate_files_do_not_collide() {
        outputs(&[
            "index.html",
            "about/index.html",
            "about/team/index.html",
            "a.txt",
        ]);
    }

    #[test]
    fn the_same_file_collides_without_case() {
        let error = outputs(&["about/index.html"])
            .insert(Path::new("About/Index.html"), "asset")
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("About/Index.html (asset)")
                && error.contains("about/index.html (about/index.html)"),
            "{error}"
        );
    }

    #[test]
    fn a_file_collides_with_a_directory_of_the_same_name() {
        let mut existing = outputs(&["feed/index.html", "404.html"]);
        assert!(existing.insert(Path::new("feed"), "asset").is_err());
        assert!(
            existing
                .insert(Path::new("404.html/index.html"), "page")
                .is_err()
        );
    }

    #[test]
    fn unsafe_paths_are_rejected() {
        let mut outputs = OutputPaths::default();
        assert!(outputs.insert(Path::new("../escape"), "asset").is_err());
    }

    #[test]
    fn sources_keep_their_manifest_names() {
        let entry = ExportSource::CollectionEntry {
            collection: "blog".into(),
            slug: "hello".into(),
        };
        assert_eq!(entry.to_string(), "markdown:blog");
        assert_eq!(serde_json::to_value(&entry).unwrap(), "markdown:blog");
        assert_eq!(serde_json::to_value(ExportSource::Route).unwrap(), "route");
    }
}
