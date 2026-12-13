//! A static JSON document list for client-side search.
use crate::{BuildError, ContentRepository, Result, RussetConfig, site::SiteUrl};
use pulldown_cmark::{Event, Options, Parser};
use serde_json::json;
use std::collections::BTreeSet;

/// A JSON index of published entries. All collections are selected by default.
#[derive(Clone, Debug)]
pub struct Search {
    pub(crate) path: String,
    collections: BTreeSet<String>,
}
impl Search {
    /// Set the application path of the index, for example /search.json.
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            collections: BTreeSet::new(),
        }
    }
    /// Include a collection. Call repeatedly to select several collections.
    pub fn collection(mut self, name: impl Into<String>) -> Self {
        self.collections.insert(name.into());
        self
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
    pub(crate) fn documents(
        &self,
        content: &ContentRepository,
        site: &SiteUrl,
    ) -> Vec<serde_json::Value> {
        content
            .all()
            .iter()
            .filter(|entry| !entry.draft && entry.searchable)
            .filter(|entry| {
                self.collections.is_empty() || self.collections.contains(&entry.collection)
            })
            .map(|entry| {
                let headings: Vec<_> = entry.toc.iter().map(|heading| &heading.title).collect();
                json!({
                    "url": format!("{}{}", site.prefix(), entry.permalink),
                    "title": entry.title,
                    "description": entry.description,
                    "content": plain_text(&entry.markdown),
                    "headings": headings,
                    "tags": entry.tags,
                    "collection": entry.collection,
                })
            })
            .collect()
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
