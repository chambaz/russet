//! Markdown collections and the content repository.
mod data;
mod front_matter;
mod make;
mod markdown;
mod source_links;

pub(crate) use make::Make;
pub use markdown::Heading;
pub(crate) use markdown::Markdown;

pub(crate) use front_matter::DataType;
use front_matter::EntryData;
pub use front_matter::Metadata;

use crate::{
    BuildError, MarkdownCollection, Result, RussetConfig,
    paths::{output_path, valid_slug},
    taxonomy::{Term, TermLink, spellings},
};
use jiff::{ZonedDateTime, civil::Date};
use laravel::str::Str;
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use walkdir::WalkDir;

/// One Markdown file of a collection.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct ContentEntry {
    /// The name of the collection.
    pub collection: String,
    /// The URL segment of the entry, or its path in a `{path}` collection.
    pub slug: String,
    /// The `title` field of the front matter.
    pub title: String,
    /// The `description` field of the front matter.
    pub description: Option<String>,
    /// The URL path of the entry in the application, such as `/blog/hello/`.
    pub permalink: String,
    /// Former application paths that redirect to this entry in a static export.
    #[serde(skip)]
    pub aliases: Vec<String>,
    /// The publication date. Entries are sorted by it, newest first.
    pub date: Option<Date>,
    /// The date of the last change, for the sitemap and Atom feeds.
    pub updated: Option<Date>,
    /// True if the entry is marked as a draft or has a date in the future.
    pub draft: bool,
    #[serde(skip)]
    pub(crate) searchable: bool,
    /// The `tags` field of the front matter.
    pub tags: Vec<String>,
    /// The view of the entry.
    pub template: String,
    /// The front matter fields that Russet does not read. Read it with [`Self::data`].
    pub(crate) data: EntryData,
    /// The headings of the body, for a table of contents.
    pub toc: Vec<Heading>,
    /// The number of words in the body, without code blocks.
    pub word_count: usize,
    /// The reading time of the body in minutes, rounded up.
    pub reading_time: usize,
    /// The HTML of the body. Views receive it as `content`.
    #[serde(skip_serializing)]
    pub body_html: String,
    /// The Markdown source of the body, without the front matter.
    #[serde(skip_serializing)]
    pub markdown: String,
    /// The absolute path of the Markdown file.
    #[serde(skip_serializing)]
    pub source_path: PathBuf,
    /// The files next to `index.md` in a page bundle, such as images.
    #[serde(skip_serializing)]
    pub(crate) assets: Vec<PathBuf>,
    /// The terms of each taxonomy of the collection, by taxonomy name, with the URLs of their
    /// pages. Views read them as `page.terms`, such as `page.terms.tags`.
    pub terms: BTreeMap<String, Vec<TermLink>>,
}

impl ContentEntry {
    pub(crate) fn relative_asset<'a>(&self, file: &'a Path) -> Option<&'a Path> {
        file.strip_prefix(self.source_path.parent()?).ok()
    }
    /// Returns the source of the bundle file `name`, such as `photo.jpg` next to `index.md`.
    pub(crate) fn asset(&self, name: &str) -> Option<&Path> {
        let path = self.source_path.parent()?.join(name);
        let index = self.assets.binary_search(&path).ok()?;
        Some(&self.assets[index])
    }

    /// The front matter fields that Russet does not read, as the type of the collection.
    ///
    /// The type is set with [`MarkdownCollection::front_matter`], and is [`Metadata`] by
    /// default. Returns `None` if `T` is not the type of the collection.
    pub fn data<T: 'static>(&self) -> Option<&T> {
        self.data.get()
    }
}

/// A read-only snapshot of all collections, sorted newest first.
///
/// Inject it into a handler with `Inject<ContentRepository>`.
#[derive(Debug, Clone, Default)]
pub struct ContentRepository(
    Arc<RepositoryData>,
    #[cfg(feature = "images")] Option<Arc<str>>,
);

#[derive(Debug, Default)]
struct RepositoryData {
    #[cfg(feature = "images")]
    images: std::sync::Mutex<BTreeMap<String, PathBuf>>,
    #[cfg(feature = "images")]
    variants: std::sync::Mutex<crate::revalidation::Variants>,
    hashes: std::sync::Mutex<HashMap<PathBuf, String>>,
    data: serde_json::Value,
    template_data: std::sync::OnceLock<laravel::view::minijinja::Value>,
    sections: HashMap<String, serde_json::Value>,
    entries: Vec<ContentEntry>,
    permalinks: HashMap<String, Option<usize>>,
    collections: HashMap<String, CollectionIndex>,
    // Draft entry URLs and additional listing pages that exist only in a preview.
    preview_only: BTreeSet<String>,
    // Decoded output path -> entry and file positions in this snapshot.
    bundles: HashMap<String, (usize, usize)>,
    markdown_time: Duration,
}

/// Positions refer to the final sorted snapshot. Membership lists inherit its order.
#[derive(Debug, Default)]
struct CollectionIndex {
    positions: Vec<usize>,
    // Slugs point into `positions` so neighbors never cross collection boundaries.
    slugs: HashMap<String, usize>,
    paths: HashMap<String, usize>,
    tags: HashMap<String, Vec<usize>>,
    taxonomies: HashMap<String, TermIndex>,
}

#[derive(Debug, Default)]
struct TermIndex {
    terms: Vec<Term>,
    // Slug -> position in terms and matching entries in snapshot order.
    members: HashMap<String, (usize, Vec<usize>)>,
}

impl TermIndex {
    fn build(
        taxonomy: &crate::Taxonomy,
        positions: &[usize],
        entries: &[ContentEntry],
    ) -> Result<Self> {
        let mut groups = HashMap::<&str, (&TermLink, Vec<usize>)>::new();
        for &i in positions {
            let entry = &entries[i];
            for link in &entry.terms[&taxonomy.name] {
                let (first, members) = groups.entry(&link.slug).or_insert_with(|| (link, vec![]));
                if first.name != link.name {
                    let error = spellings(taxonomy, &first.name, &link.name, &first.permalink);
                    return Err(BuildError::content(&entry.source_path, error));
                }
                members.push(i);
            }
        }
        let mut groups: Vec<_> = groups.into_values().collect();
        groups.sort_by_cached_key(|(link, _)| (link.name.to_lowercase(), &link.name));
        let mut term_index = TermIndex::default();
        for (link, members) in groups {
            let count = members.len();
            term_index
                .members
                .insert(link.slug.clone(), (term_index.terms.len(), members));
            term_index.terms.push(Term {
                name: link.name.clone(),
                slug: link.slug.clone(),
                permalink: link.permalink.clone(),
                count,
            });
        }
        Ok(term_index)
    }
}

impl RepositoryData {
    fn index(&mut self, base: &Path, config: &RussetConfig) -> Result<()> {
        for collection in &config.collections {
            self.collections.entry(collection.name.clone()).or_default();
        }
        for (i, entry) in self.entries.iter().enumerate() {
            if entry.draft {
                self.preview_only.insert(entry.permalink.clone());
            }
            let index = self
                .collections
                .get_mut(&entry.collection)
                .expect("configured collection");
            index
                .slugs
                .insert(entry.slug.clone(), index.positions.len());
            index.positions.push(i);
            // A server can query content before the export plan detects a collision.
            self.permalinks
                .entry(entry.permalink.clone())
                .and_modify(|position| *position = None)
                .or_insert(Some(i));
            for tag in &entry.tags {
                let positions = index.tags.entry(tag.clone()).or_default();
                if positions.last() != Some(&i) {
                    positions.push(i);
                }
            }
            if !entry.assets.is_empty() {
                let path = crate::links::decode(entry.permalink.trim_start_matches('/'));
                for (file_index, asset) in entry.assets.iter().enumerate() {
                    if let Some(file) = entry.relative_asset(asset) {
                        self.bundles.insert(
                            format!("{path}{}", file.to_string_lossy().replace('\\', "/")),
                            (i, file_index),
                        );
                    }
                }
            }
        }
        for collection in &config.collections {
            let index = self
                .collections
                .get_mut(&collection.name)
                .expect("configured collection");
            let positions = &index.positions;
            let root = base.join(&collection.directory);
            for &i in positions {
                let path = self.entries[i]
                    .source_path
                    .strip_prefix(&root)
                    .expect("collection source");
                if let Some(path) = path.to_str() {
                    index
                        .paths
                        .insert(path.replace(std::path::MAIN_SEPARATOR, "/"), i);
                }
            }
            for taxonomy in &collection.taxonomies {
                let term_index = TermIndex::build(taxonomy, positions, &self.entries)?;
                index.taxonomies.insert(taxonomy.name.clone(), term_index);
            }
            if !self.preview_only.is_empty() {
                let published = positions
                    .iter()
                    .filter(|&&i| !self.entries[i].draft)
                    .count();
                let first_extra = collection.page_count(published) + 1;
                for page in first_extra..=collection.page_count(positions.len()) {
                    if let Some(path) = collection.page_path(page) {
                        self.preview_only.insert(path);
                    }
                }
            }
        }
        Ok(())
    }
}

impl ContentRepository {
    pub(crate) fn preview_only(&self, path: &str) -> bool {
        self.0.preview_only.contains(path)
    }

    #[cfg(feature = "images")]
    pub(crate) fn for_page(&self, path: &str) -> Self {
        Self(self.0.clone(), Some(path.into()))
    }

    #[cfg(feature = "images")]
    pub(crate) fn record_variant(&self, name: &str) {
        // The injected repository travels with the handler into blocking tasks.
        if let Some(page) = &self.1 {
            self.variants()
                .entry(page.to_string())
                .or_default()
                .insert(name.to_owned());
        }
    }

    #[cfg(feature = "images")]
    pub(crate) fn variants(&self) -> std::sync::MutexGuard<'_, crate::revalidation::Variants> {
        self.0
            .variants
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    #[cfg(feature = "images")]
    pub(crate) fn images(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, PathBuf>> {
        self.0
            .images
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
    pub(crate) fn asset_hash(
        &self,
        path: &Path,
        compute: impl FnOnce() -> std::io::Result<String>,
    ) -> std::io::Result<String> {
        let mut hashes = self
            .0
            .hashes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(hash) = hashes.get(path) {
            return Ok(hash.clone());
        }
        let hash = compute()?;
        hashes.insert(path.into(), hash.clone());
        Ok(hash)
    }

    /// Reads all configured collections below `base`.
    ///
    /// Drafts and future-dated entries are included only if `drafts` is true.
    pub(crate) fn discover(base: &Path, config: &RussetConfig, drafts: bool) -> Result<Self> {
        let today = ZonedDateTime::now().date();
        let markdown = |collection: &MarkdownCollection| Markdown {
            raw_html: collection.raw_html,
            smart_punctuation: config.smart_punctuation,
        };
        let mut sources = source_links::Sources::default();
        let mut entries = Vec::new();
        let mut batches = Vec::new();
        let mut section_sources = Vec::new();
        let mut sections = HashMap::new();
        for collection in &config.collections {
            let mut slugs = BTreeSet::new();
            let first = entries.len();
            let root = base.join(&collection.directory);
            // Hidden files and folders, such as `.obsidian/` and `.DS_Store`, are not content.
            let files = WalkDir::new(&root)
                .sort_by_file_name()
                .into_iter()
                .filter_entry(|file| {
                    file.depth() == 0 || !file.file_name().to_string_lossy().starts_with('.')
                });
            for file in files {
                let file = file.map_err(|e| BuildError::content(&root, e))?;
                if file.file_type().is_symlink() {
                    return Err(BuildError::Symlink(file.into_path()));
                }
                if file.file_type().is_file() && file.path() == root.join("_index.md") {
                    let path = file.path();
                    let text =
                        std::fs::read_to_string(path).map_err(|e| BuildError::file(path, e))?;
                    let (matter, body) =
                        front_matter::parse(&text).map_err(|e| BuildError::content(path, e))?;
                    if matter.title.trim().is_empty() {
                        return Err(BuildError::content(path, "empty section title"));
                    }
                    if !matter.aliases.is_empty() {
                        return Err(BuildError::content(
                            path,
                            "aliases require a collection entry, not _index.md",
                        ));
                    }
                    if drafts || !(matter.draft || matter.date.is_some_and(|d| d > today)) {
                        let permalink = collection.page_path(1);
                        if let Some(url) = &permalink {
                            sources.insert(path, url);
                        }
                        section_sources.push((
                            collection,
                            path.to_owned(),
                            matter,
                            body.to_owned(),
                            permalink,
                        ));
                    }
                    continue;
                }
                if !file.file_type().is_file()
                    || file.path().extension().and_then(|s| s.to_str()) != Some("md")
                    || file.file_name() == "_index.md"
                {
                    continue;
                }
                let entry = read_entry(&root, file.path(), collection, today)?;
                if !slugs.insert(entry.slug.clone()) {
                    return Err(BuildError::content(
                        file.path(),
                        format!("duplicate slug {}", entry.slug),
                    ));
                }
                if drafts || !entry.draft {
                    sources.insert(file.path(), &entry.permalink);
                }
                entries.push(entry);
            }
            batches.push((first..entries.len(), markdown(collection)));
        }
        // Resolve forward references only after every visible permalink is known.
        let start = Instant::now();
        for (collection, path, matter, body, permalink) in section_sources {
            let html = markdown(collection)
                .render_with_links(&body, |url| sources.resolve(&path, url))?
                .html;
            sections.insert(
                collection.name.clone(),
                serde_json::json!({
                    "title": matter.title, "description": matter.description,
                    "data": matter.data, "content": html, "permalink": permalink
                }),
            );
        }
        for (range, renderer) in batches {
            for entry in &mut entries[range] {
                let document = renderer.render_with_links(&entry.markdown, |url| {
                    sources.resolve(&entry.source_path, url)
                })?;
                entry.reading_time = document.reading_time();
                entry.word_count = document.words;
                entry.toc = document.headings;
                entry.body_html = document.html;
            }
        }
        let markdown_time = start.elapsed();
        entries.retain(|entry| drafts || !entry.draft);
        entries.sort_by(|a, b| {
            b.date
                .cmp(&a.date)
                .then_with(|| a.collection.cmp(&b.collection))
                .then_with(|| a.slug.cmp(&b.slug))
        });
        let mut data = RepositoryData {
            data: data::load(&base.join("data"))?,
            sections,
            entries,
            markdown_time,
            ..Default::default()
        };
        data.index(base, config)?;
        Ok(Self(
            Arc::new(data),
            #[cfg(feature = "images")]
            None,
        ))
    }

    /// Site data keyed by directory and file stem.
    pub fn data(&self) -> &serde_json::Value {
        &self.0.data
    }
    pub(crate) fn template_data(&self) -> &laravel::view::minijinja::Value {
        self.0
            .template_data
            .get_or_init(|| laravel::view::minijinja::Value::from_serialize(self.data()))
    }
    /// Optional landing page metadata and rendered body.
    pub fn section(&self, name: &str) -> Option<&serde_json::Value> {
        self.0.sections.get(name)
    }
    pub(crate) fn markdown_time(&self) -> Duration {
        self.0.markdown_time
    }

    /// The names of all configured collections, including empty ones.
    pub fn collections(&self) -> BTreeSet<&str> {
        self.0.collections.keys().map(String::as_str).collect()
    }

    fn select<'a>(
        &'a self,
        positions: Option<&'a Vec<usize>>,
    ) -> impl ExactSizeIterator<Item = &'a ContentEntry> {
        positions
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .map(|&i| &self.0.entries[i])
    }
    pub(crate) fn iter_collection(
        &self,
        name: &str,
    ) -> impl ExactSizeIterator<Item = &ContentEntry> {
        self.select(self.0.collections.get(name).map(|c| &c.positions))
    }
    /// The entries of one collection, newest first.
    pub fn entries(&self, collection: &str) -> Vec<&ContentEntry> {
        self.iter_collection(collection).collect()
    }

    /// Find one entry by collection and slug.
    pub fn find(&self, collection: &str, slug: &str) -> Option<&ContentEntry> {
        let index = self.0.collections.get(collection)?;
        let position = *index.slugs.get(slug)?;
        self.0.entries.get(index.positions[position])
    }

    /// Look up a source relative to the collection directory, using `/` separators.
    /// `guide` matches `guide.md` or `guide/index.md`. If both exist, use the full filename.
    pub fn by_path(&self, collection: &str, path: &str) -> Option<&ContentEntry> {
        let paths = &self.0.collections.get(collection)?.paths;
        let i = if path.ends_with(".md") {
            paths.get(path)?
        } else if path.is_empty() {
            paths.get("index.md")?
        } else {
            match (
                paths.get(&format!("{path}.md")),
                paths.get(&format!("{path}/index.md")),
            ) {
                (Some(i), None) | (None, Some(i)) => i,
                _ => return None,
            }
        };
        self.0.entries.get(*i)
    }

    /// Find a unique entry by its exact application permalink, without the deployment prefix.
    pub fn by_permalink(&self, permalink: &str) -> Option<&ContentEntry> {
        let i = self.0.permalinks.get(permalink)?.as_ref()?;
        self.0.entries.get(*i)
    }

    /// The preceding entry in collection order (newer for posts with distinct dates).
    pub fn previous(&self, entry: &ContentEntry) -> Option<&ContentEntry> {
        self.neighbor(entry, -1)
    }

    /// The following entry in collection order (older for posts with distinct dates).
    pub fn next(&self, entry: &ContentEntry) -> Option<&ContentEntry> {
        self.neighbor(entry, 1)
    }

    fn neighbor(&self, entry: &ContentEntry, offset: isize) -> Option<&ContentEntry> {
        let index = self.0.collections.get(&entry.collection)?;
        let position = index.slugs.get(&entry.slug)?.checked_add_signed(offset)?;
        self.0.entries.get(*index.positions.get(position)?)
    }

    /// The entries with the exact tag, newest first.
    pub fn tagged(&self, collection: &str, tag: &str) -> Vec<&ContentEntry> {
        self.select(
            self.0
                .collections
                .get(collection)
                .and_then(|c| c.tags.get(tag)),
        )
        .collect()
    }

    fn taxonomy(&self, collection: &str, taxonomy: &str) -> Option<&TermIndex> {
        self.0.collections.get(collection)?.taxonomies.get(taxonomy)
    }

    /// The terms of a taxonomy sorted by name.
    pub fn terms(&self, collection: &str, taxonomy: &str) -> &[Term] {
        self.taxonomy(collection, taxonomy)
            .map_or(&[], |t| t.terms.as_slice())
    }

    pub(crate) fn term(
        &self,
        collection: &str,
        taxonomy: &str,
        slug: &str,
    ) -> Option<(&Term, impl ExactSizeIterator<Item = &ContentEntry>)> {
        let index = self.taxonomy(collection, taxonomy)?;
        let (position, members) = index.members.get(slug)?;
        Some((&index.terms[*position], self.select(Some(members))))
    }

    /// The entries with the given term slug, newest first.
    pub fn term_entries(&self, collection: &str, taxonomy: &str, slug: &str) -> Vec<&ContentEntry> {
        self.term(collection, taxonomy, slug)
            .map(|(_, entries)| entries.collect())
            .unwrap_or_default()
    }

    /// All entries in the snapshot, newest first.
    pub fn all(&self) -> &[ContentEntry] {
        &self.0.entries
    }

    pub(crate) fn bundle(&self, path: &str) -> Option<(&ContentEntry, &Path)> {
        let &(owner, index) = self.0.bundles.get(path)?;
        let entry = &self.0.entries[owner];
        Some((entry, &entry.assets[index]))
    }
}

/// Both `guides/install.md` and `guides/install/index.md` map to `guides/install`
/// in a path collection and `install` in a slug collection.
fn source_slug(root: &Path, path: &Path, collection: &MarkdownCollection) -> String {
    let bundle = path.file_name().is_some_and(|name| name == "index.md");
    let stem;
    let page = if bundle {
        path.parent().unwrap_or(root)
    } else {
        stem = path.with_extension("");
        &stem
    };
    let mut segments = page
        .strip_prefix(root)
        .unwrap_or(Path::new(""))
        .iter()
        .map(|segment| segment.to_string_lossy().slug());
    if collection.uses_path() {
        segments.collect::<Vec<_>>().join("/")
    } else {
        segments.next_back().unwrap_or_default()
    }
}

/// A file named `index.md` is a page bundle: its slug is the name of its directory, and the other
/// files in the directory are its assets.
fn read_entry(
    root: &Path,
    path: &Path,
    collection: &MarkdownCollection,
    today: Date,
) -> Result<ContentEntry> {
    let source = std::fs::read_to_string(path).map_err(|e| BuildError::file(path, e))?;
    let (matter, body) = front_matter::parse(&source).map_err(|e| BuildError::content(path, e))?;
    if matter.title.trim().is_empty() {
        return Err(BuildError::content(path, "empty title"));
    }
    let bundle = path.file_name().is_some_and(|name| name == "index.md");
    let slug = matter
        .slug
        .unwrap_or_else(|| source_slug(root, path, collection));
    let valid = match collection.uses_path() {
        // An empty path is the root `index.md` of the collection.
        true => slug.is_empty() || slug.split('/').all(valid_slug),
        false => valid_slug(&slug),
    };
    if !valid {
        return Err(BuildError::content(path, format!("invalid slug {slug:?}")));
    }
    let (permalink, _) = output_path(&collection.entry_path(&slug))?;
    let draft = matter.draft || matter.date.is_some_and(|date| date > today);
    let terms = collection
        .taxonomies
        .iter()
        .map(|taxonomy| {
            let names = entry_terms(&taxonomy.name, &matter.tags, &matter.data)
                .map_err(|e| BuildError::content(path, e))?;
            let links = taxonomy
                .links(&names)
                .map_err(|e| BuildError::content(path, e))?;
            // Validate drafts too, but never create preview-only terms or links to them.
            Ok((
                taxonomy.name.clone(),
                if draft { Vec::new() } else { links },
            ))
        })
        .collect::<Result<_>>()?;
    let data =
        (collection.data_type.parse)(matter.data).map_err(|e| BuildError::content(path, e))?;
    let assets = if bundle { bundle_assets(path)? } else { vec![] };
    if !assets.is_empty() && !collection.has_entry_directories() {
        return Err(BuildError::content(
            path,
            "a page bundle with files needs a permalink that ends in {slug}/ or {path}/",
        ));
    }
    #[cfg(feature = "inertia")]
    validate_template(collection, matter.template.as_deref(), path)?;
    Ok(ContentEntry {
        collection: collection.name.clone(),
        permalink,
        slug,
        title: matter.title,
        description: matter.description,
        date: matter.date,
        updated: matter.updated,
        draft,
        searchable: matter.search.unwrap_or(true),
        aliases: matter.aliases,
        tags: matter.tags,
        data,
        template: matter
            .template
            .unwrap_or_else(|| collection.template.clone()),
        reading_time: 0,
        word_count: 0,
        toc: Vec::new(),
        body_html: String::new(),
        markdown: body.to_owned(),
        source_path: path.to_owned(),
        assets,
        terms,
    })
}

#[cfg(feature = "inertia")]
fn validate_template(
    collection: &MarkdownCollection,
    template: Option<&str>,
    path: &Path,
) -> Result<()> {
    if let (Some(component), Some(name)) = (&collection.entry_component, template)
        && name != component.as_str()
        && !(collection.selected_entries_only && name == collection.template)
    {
        let expected = if collection.selected_entries_only {
            format!("{component} or {}", collection.template)
        } else {
            component.clone()
        };
        return Err(BuildError::content(
            path,
            format!("undeclared template {name}; expected {expected}"),
        ));
    }
    Ok(())
}

/// The terms of the taxonomy `name` in the front matter of an entry: the tags for `tags`, or the
/// field `name` of the data. A missing field has no terms.
fn entry_terms(
    name: &str,
    tags: &[String],
    data: &serde_json::Map<String, serde_json::Value>,
) -> std::result::Result<Vec<String>, String> {
    use serde_json::Value;
    if name == "tags" {
        return Ok(tags.to_vec());
    }
    let invalid = || format!("the taxonomy field {name} must be a string or a list of strings");
    match data.get(name) {
        None | Some(Value::Null) => Ok(vec![]),
        Some(Value::String(term)) => Ok(vec![term.clone()]),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| item.as_str().map(str::to_owned).ok_or_else(invalid))
            .collect(),
        Some(_) => Err(invalid()),
    }
}

/// Returns the files next to the `index.md` of a page bundle, except Markdown and hidden files.
fn bundle_assets(index: &Path) -> Result<Vec<PathBuf>> {
    let Some(directory) = index.parent() else {
        return Ok(vec![]);
    };
    let mut assets = vec![];
    // A nested index owns its entire subtree, including when it is a draft.
    for file in WalkDir::new(directory).into_iter().filter_entry(|e| {
        e.depth() == 0
            || !(e.file_name().to_string_lossy().starts_with('.')
                || e.file_type().is_dir() && e.path().join("index.md").is_file())
    }) {
        let file = file.map_err(|e| BuildError::content(directory, e))?;
        if file.file_type().is_file() && file.path().extension().is_none_or(|s| s != "md") {
            assets.push(file.into_path());
        }
    }
    assets.sort();
    Ok(assets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn site(files: &[(&str, &str)]) -> (tempfile::TempDir, RussetConfig) {
        let temp = tempfile::tempdir().unwrap();
        for (path, content) in files {
            let path = temp.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        let mut config = RussetConfig::default();
        config.collection(MarkdownCollection::new("blog"));
        (temp, config)
    }

    fn discover(files: &[(&str, &str)], drafts: bool) -> Result<ContentRepository> {
        let (temp, config) = site(files);
        ContentRepository::discover(temp.path(), &config, drafts)
    }

    #[cfg(feature = "inertia")]
    #[test]
    fn selective_entries_accept_the_default_view_and_declared_component_only() {
        let (temp, mut config) = site(&[
            ("content/blog/implicit.md", "---\ntitle: A\n---\nText"),
            (
                "content/blog/explicit.md",
                "---\ntitle: B\ntemplate: record\n---\nText",
            ),
            (
                "content/blog/photo.md",
                "---\ntitle: C\ntemplate: Plate\n---\nText",
            ),
        ]);
        config.inertia(true);
        config.collections[0] = MarkdownCollection::new("blog")
            .template("record")
            .inertia_template("Plate");
        let repo = ContentRepository::discover(temp.path(), &config, false).unwrap();
        for (slug, expected) in [
            ("implicit", "record"),
            ("explicit", "record"),
            ("photo", "Plate"),
        ] {
            assert_eq!(repo.find("blog", slug).unwrap().template, expected);
        }
        fs::write(
            temp.path().join("content/blog/other.md"),
            "---\ntitle: D\ntemplate: Unknown\n---\nText",
        )
        .unwrap();
        let error = ContentRepository::discover(temp.path(), &config, false)
            .err()
            .unwrap();
        assert!(error.to_string().contains("Unknown"));
    }

    #[test]
    fn ambiguous_permalinks_do_not_pick_an_arbitrary_collection() {
        let (temp, mut config) = site(&[
            ("content/blog/intro.md", "---\ntitle: Blog\n---\n"),
            ("content/news/intro.md", "---\ntitle: News\n---\n"),
        ]);
        config.collection(MarkdownCollection::new("news").permalink("/blog/{slug}/"));
        let repo = ContentRepository::discover(temp.path(), &config, false).unwrap();
        assert!(repo.by_permalink("/blog/intro/").is_none());
        assert_eq!(repo.by_path("news", "intro").unwrap().title, "News");
    }

    #[test]
    fn reads_entries_with_metadata_and_permalinks() {
        let (temp, config) = site(&[
            (
                "content/blog/Hello World.md",
                "---\ntitle: Hello\ndate: 2020-01-01\ntags: [rust]\ncustom: yes\nextra:\n  author: Adam\n---\n**Bold**",
            ),
            ("content/blog/_index.md", "---\ntitle: Blog\n---\nIntro"),
            ("content/blog/notes.txt", "ignored"),
        ]);
        let repo = ContentRepository::discover(temp.path(), &config, false).unwrap();
        assert_eq!(repo.all().len(), 1);
        assert_eq!(repo.collections(), BTreeSet::from(["blog"]));
        let entry = repo.find("blog", "hello-world").unwrap();
        assert_eq!(entry.permalink, "/blog/hello-world/");
        assert_eq!(entry.template, "russet::post");
        let data: &Metadata = entry.data().unwrap();
        assert_eq!(data["custom"], "yes");
        assert_eq!(data["extra"]["author"], "Adam");
        let page = serde_json::to_value(entry).unwrap();
        assert_eq!(page["data"]["extra"]["author"], "Adam");
        assert!(page.get("body_html").is_none());
        assert!(entry.body_html.contains("<strong>Bold</strong>"));
        assert_eq!(repo.tagged("blog", "rust").len(), 1);
        assert!(repo.tagged("blog", "php").is_empty());
        assert!(repo.find("blog", "missing").is_none());
    }

    #[derive(Debug, serde::Deserialize, Serialize)]
    struct Post {
        author: String,
    }

    #[test]
    fn hidden_files_and_folders_are_not_content() {
        let repo = discover(
            &[
                ("content/blog/a.md", "---\ntitle: A\n---\n"),
                ("content/blog/.draft.md", "not an entry"),
                ("content/blog/.obsidian/notes.md", "not an entry"),
            ],
            false,
        )
        .unwrap();
        assert_eq!(repo.all().len(), 1);
    }

    #[test]
    fn typed_collections_check_every_file() {
        let (temp, mut config) = site(&[
            (
                "content/blog/good.md",
                "---\ntitle: Good\nauthor: Adam\n---\n",
            ),
            ("content/blog/bad.md", "---\ntitle: Bad\n---\n"),
        ]);
        config.collections[0] = MarkdownCollection::new("blog").front_matter::<Post>();
        let error = ContentRepository::discover(temp.path(), &config, false)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("bad.md") && error.contains("missing field `author`"),
            "{error}"
        );
        fs::remove_file(temp.path().join("content/blog/bad.md")).unwrap();
        let repo = ContentRepository::discover(temp.path(), &config, false).unwrap();
        let entry = repo.find("blog", "good").unwrap();
        assert_eq!(entry.data::<Post>().unwrap().author, "Adam");
        assert!(entry.data::<Metadata>().is_none());
    }

    #[test]
    fn excludes_drafts_and_future_entries_unless_requested() {
        let files = [
            ("content/blog/live.md", "---\ntitle: Live\n---\n"),
            (
                "content/blog/draft.md",
                "---\ntitle: Draft\ndraft: true\n---\n",
            ),
            (
                "content/blog/future.md",
                "+++\ntitle = \"Future\"\ndate = 2999-01-01\n+++\n",
            ),
        ];
        let published = discover(&files, false).unwrap();
        assert_eq!(published.all().len(), 1);
        assert!(!published.all()[0].draft);
        let all = discover(&files, true).unwrap();
        assert_eq!(all.all().len(), 3);
        assert!(all.find("blog", "draft").unwrap().draft);
        assert!(all.find("blog", "future").unwrap().draft);
    }

    #[test]
    fn sorts_newest_first_then_by_slug_with_undated_last() {
        let repo = discover(
            &[
                (
                    "content/blog/b.md",
                    "---\ntitle: B\ndate: 2020-01-01\n---\n",
                ),
                (
                    "content/blog/a.md",
                    "---\ntitle: A\ndate: 2020-01-01\n---\n",
                ),
                (
                    "content/blog/new.md",
                    "---\ntitle: N\ndate: 2021-01-01\n---\n",
                ),
                ("content/blog/undated.md", "---\ntitle: U\n---\n"),
            ],
            false,
        )
        .unwrap();
        let slugs: Vec<_> = repo.all().iter().map(|e| e.slug.as_str()).collect();
        assert_eq!(slugs, ["new", "a", "b", "undated"]);
    }

    #[test]
    fn nested_files_share_one_slug_namespace() {
        let error = discover(
            &[
                ("content/blog/2020/post.md", "---\ntitle: A\n---\n"),
                ("content/blog/2021/post.md", "---\ntitle: B\n---\n"),
            ],
            false,
        )
        .unwrap_err()
        .to_string();
        assert!(
            error.contains("duplicate slug post") && error.contains("2021"),
            "{error}"
        );
    }

    #[test]
    fn a_duplicate_slug_is_an_error_even_if_one_entry_is_a_draft() {
        let files = [
            ("content/blog/a.md", "---\ntitle: A\nslug: same\n---\n"),
            (
                "content/blog/b.md",
                "---\ntitle: B\nslug: same\ndraft: true\n---\n",
            ),
        ];
        assert!(discover(&files, false).is_err());
    }

    #[test]
    fn a_page_bundle_takes_its_slug_and_files_from_its_directory() {
        let repo = discover(
            &[
                (
                    "content/blog/My Essay/index.md",
                    "---\ntitle: Essay\n---\n# Intro\n\nSome words here.\n\n![Photo](photo.jpg)",
                ),
                ("content/blog/My Essay/photo.jpg", "jpg"),
                ("content/blog/My Essay/.DS_Store", "hidden"),
                ("content/blog/My Essay/notes.md", "---\ntitle: Notes\n---\n"),
            ],
            false,
        )
        .unwrap();
        let essay = repo.find("blog", "my-essay").unwrap();
        assert_eq!(essay.permalink, "/blog/my-essay/");
        assert_eq!(essay.assets.len(), 1);
        assert!(essay.asset("photo.jpg").is_some());
        assert!(essay.asset("notes.md").is_none());
        assert_eq!(essay.toc[0].id, "intro");
        assert_eq!(essay.word_count, 5, "with the image text");
        assert_eq!(essay.reading_time, 1);
        assert!(repo.find("blog", "notes").is_some());
    }

    #[test]
    fn path_collections_take_the_url_from_the_directory() {
        let (temp, mut config) = site(&[
            ("content/docs/intro.md", "---\ntitle: Intro\n---\nHello"),
            (
                "content/docs/CLI/Install Guide.md",
                "---\ntitle: Install\n---\n",
            ),
            (
                "content/docs/contracts/reference/index.md",
                "---\ntitle: Reference\n---\n",
            ),
            (
                "content/docs/contracts/storage.md",
                "---\ntitle: Storage\nslug: contracts/state\n---\n",
            ),
        ]);
        config.collections[0] = MarkdownCollection::new("docs").permalink("/docs/{path}/");
        let repo = ContentRepository::discover(temp.path(), &config, false).unwrap();
        let mut permalinks: Vec<_> = repo.all().iter().map(|e| e.permalink.as_str()).collect();
        permalinks.sort_unstable();
        assert_eq!(
            permalinks,
            [
                "/docs/cli/install-guide/",
                "/docs/contracts/reference/",
                "/docs/contracts/state/",
                "/docs/intro/",
            ]
        );
        assert_eq!(repo.find("docs", "intro").unwrap().markdown, "Hello");
        assert!(repo.find("docs", "contracts/reference").is_some());
    }

    #[test]
    fn a_root_index_is_the_start_of_a_path_collection() {
        let (temp, mut config) = site(&[("content/docs/index.md", "---\ntitle: Home\n---\n")]);
        config.collections[0] = MarkdownCollection::new("docs").permalink("/docs/{path}/");
        let repo = ContentRepository::discover(temp.path(), &config, false).unwrap();
        assert_eq!(repo.find("docs", "").unwrap().permalink, "/docs/");
    }

    #[test]
    fn terms_are_sorted_by_name_and_count_each_entry_once() {
        let (temp, mut config) = site(&[
            (
                "content/blog/a.md",
                "---\ntitle: A\ndate: 2020-01-01\ntags: [rust, Rust Tips, rust]\n---\n",
            ),
            (
                "content/blog/b.md",
                "---\ntitle: B\ndate: 2020-01-02\ntags: [axum, rust]\n---\n",
            ),
        ]);
        config.collections[0] = MarkdownCollection::new("blog").taxonomy("tags");
        let repo = ContentRepository::discover(temp.path(), &config, false).unwrap();
        let terms: Vec<_> = repo
            .terms("blog", "tags")
            .iter()
            .map(|term| (term.name.as_str(), term.permalink.as_str(), term.count))
            .collect();
        assert_eq!(
            terms,
            [
                ("axum", "/tags/axum/", 1),
                ("rust", "/tags/rust/", 2),
                ("Rust Tips", "/tags/rust-tips/", 1),
            ]
        );
        let rust: Vec<_> = repo
            .term_entries("blog", "tags", "rust")
            .iter()
            .map(|entry| entry.slug.as_str())
            .collect();
        assert_eq!(rust, ["b", "a"]);
        assert!(repo.terms("blog", "categories").is_empty());
    }

    #[test]
    fn bundle_files_need_a_directory_permalink() {
        let (temp, mut config) = site(&[
            ("content/blog/post/index.md", "---\ntitle: Post\n---\n"),
            ("content/blog/post/photo.jpg", "jpg"),
        ]);
        config.collections[0] = MarkdownCollection::new("blog").permalink("/blog/{slug}.html");
        let error = ContentRepository::discover(temp.path(), &config, false)
            .unwrap_err()
            .to_string();
        assert!(error.contains("{slug}/"), "{error}");
    }

    #[test]
    fn invalid_files_fail_with_the_file_name() {
        for (content, expected) in [
            ("---\ndate: 2020-01-01\n---\nNo title", "title"),
            ("---\ntitle: \"  \"\n---\n", "empty title"),
            ("---\ntitle: A\nslug: a/b\n---\n", "invalid slug"),
            ("No front matter", "front matter"),
        ] {
            let error = discover(&[("content/blog/bad.md", content)], false)
                .unwrap_err()
                .to_string();
            assert!(
                error.contains("bad.md") && error.contains(expected),
                "{error}"
            );
        }
    }

    #[test]
    fn a_missing_collection_directory_is_an_error() {
        let error = discover(&[], false).unwrap_err().to_string();
        assert!(error.contains("blog"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_content_is_rejected() {
        let (temp, config) = site(&[("content/blog/a.md", "---\ntitle: A\n---\n")]);
        std::os::unix::fs::symlink(
            temp.path().join("content/blog/a.md"),
            temp.path().join("content/blog/b.md"),
        )
        .unwrap();
        assert!(matches!(
            ContentRepository::discover(temp.path(), &config, false),
            Err(BuildError::Symlink(_))
        ));
    }
}
