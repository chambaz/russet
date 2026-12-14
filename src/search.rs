//! A static JSON document list for client-side search.
use crate::{BuildError, ContentRepository, Result, RussetConfig, site::SiteUrl};
use pulldown_cmark::{Event, Options, Parser};
use std::{collections::BTreeSet, fmt, sync::Arc};

/// One public result in the search index.
#[derive(Debug, serde::Serialize)]
#[non_exhaustive]
pub struct SearchDocument {
    /// Application path, without the deployment prefix.
    pub url: String,
    /// Display title.
    pub title: String,
    /// Optional summary.
    pub description: Option<String>,
    /// Plain text to search.
    pub content: String,
    /// Section titles in document order.
    pub headings: Vec<String>,
    /// Search labels.
    pub tags: Vec<String>,
    /// Result group. This need not be a Markdown collection.
    pub collection: String,
}

impl SearchDocument {
    /// Create a result for an application route, for example `("stars", "/stars/1", "Sirius")`.
    pub fn new(
        collection: impl Into<String>,
        url: impl Into<String>,
        title: impl Into<String>,
    ) -> Self {
        Self {
            collection: collection.into(),
            url: url.into(),
            title: title.into(),
            description: None,
            content: String::new(),
            headings: Vec::new(),
            tags: Vec::new(),
        }
    }
}

/// Supplies public documents when the search route runs, on the server and during export.
#[async_trait::async_trait]
pub trait SearchProvider: Send + Sync {
    /// Return only public results, in a stable order. Use `laravel::resolve` for services.
    async fn documents(&self) -> laravel::Result<Vec<SearchDocument>>;
}

/// A JSON index of published entries. All collections are selected by default.
#[derive(Clone)]
pub struct Search {
    pub(crate) path: String,
    collections: BTreeSet<String>,
    providers: Vec<Arc<dyn SearchProvider>>,
    unique_urls: bool,
}
impl fmt::Debug for Search {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Search")
            .field("path", &self.path)
            .field("collections", &self.collections)
            .field("providers", &self.providers.len())
            .field("unique_urls", &self.unique_urls)
            .finish()
    }
}
impl Search {
    /// Set the application path of the index, for example /search.json.
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            collections: BTreeSet::new(),
            providers: Vec::new(),
            unique_urls: false,
        }
    }
    /// Include a collection. Call repeatedly to select several collections.
    pub fn collection(mut self, name: impl Into<String>) -> Self {
        self.collections.insert(name.into());
        self
    }
    /// Append application documents after the selected Markdown entries, in provider order.
    pub fn provider(mut self, provider: impl SearchProvider + 'static) -> Self {
        self.providers.push(Arc::new(provider));
        self
    }
    /// Reject repeated result URLs during checks and builds. Off by default.
    pub fn unique_urls(mut self, enabled: bool) -> Self {
        self.unique_urls = enabled;
        self
    }

    /// Read only the URLs from the actual staged index, after crawling and tasks.
    pub(crate) fn staged_paths(
        &self,
        staging: &std::path::Path,
        site: &SiteUrl,
    ) -> Result<BTreeSet<String>> {
        #[derive(serde::Deserialize)]
        struct Entry {
            url: String,
        }
        let file = staging.join(crate::paths::output_path(&self.path)?.1);
        let bytes = std::fs::read(&file).map_err(|e| BuildError::file(&file, e))?;
        let entries: Vec<Entry> =
            serde_json::from_slice(&bytes).map_err(|e| BuildError::content(&file, e))?;
        let mut paths = BTreeSet::new();
        for entry in entries {
            let path = entry.url.strip_prefix(site.prefix()).ok_or_else(|| {
                BuildError::content(&file, format!("URL outside the site: {}", entry.url))
            })?;
            crate::paths::validate_url_path(path)?;
            if !paths.insert(path.to_owned()) && self.unique_urls {
                return Err(BuildError::content(
                    &file,
                    format!("duplicate search URL: {}", entry.url),
                ));
            }
        }
        Ok(paths)
    }
    pub(crate) fn validate(&self, config: &RussetConfig) -> Result<()> {
        crate::paths::validate_url_path(&self.path)?;
        if !self.path.ends_with(".json") {
            return Err(BuildError::config("search path must end with .json"));
        }
        for name in &self.collections {
            if !config.collections.iter().any(|c| &c.name == name) {
                return Err(BuildError::config(format!(
                    "unknown search collection {name}"
                )));
            }
        }
        Ok(())
    }
    pub(crate) async fn documents(
        &self,
        content: &ContentRepository,
        site: &SiteUrl,
    ) -> laravel::Result<Vec<SearchDocument>> {
        let mut documents: Vec<_> = content
            .all()
            .iter()
            .filter(|entry| !entry.draft && entry.searchable)
            .filter(|entry| {
                self.collections.is_empty() || self.collections.contains(&entry.collection)
            })
            .map(|entry| SearchDocument {
                url: format!("{}{}", site.prefix(), entry.permalink),
                title: entry.title.clone(),
                description: entry.description.clone(),
                content: plain_text(&entry.markdown),
                headings: entry
                    .toc
                    .iter()
                    .map(|heading| heading.title.clone())
                    .collect(),
                tags: entry.tags.clone(),
                collection: entry.collection.clone(),
            })
            .collect();
        for provider in &self.providers {
            for mut document in provider.documents().await? {
                crate::paths::validate_url_path(&document.url)
                    .map_err(|e| laravel::Error::msg(e.to_string()))?;
                document.url = format!(
                    "{}{}",
                    site.prefix(),
                    crate::paths::published_path(&document.url)
                );
                documents.push(document);
            }
        }
        Ok(documents)
    }
}

fn plain_text(markdown: &str) -> String {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_HEADING_ATTRIBUTES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH;
    let mut text = String::new();
    for event in Parser::new_ext(markdown, options) {
        if let Event::Text(value) | Event::Code(value) = event {
            for word in value.split_whitespace() {
                if !text.is_empty() {
                    text.push(' ');
                }
                text.push_str(word);
            }
        }
    }
    text
}
