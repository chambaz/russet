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
        content.all().iter().filter(|e|!e.draft && e.searchable && (self.collections.is_empty()||self.collections.contains(&e.collection))).map(|e|{
 let mut text=String::new();
 for event in Parser::new_ext(&e.markdown,Options::ENABLE_TABLES|Options::ENABLE_HEADING_ATTRIBUTES|Options::ENABLE_FOOTNOTES|Options::ENABLE_STRIKETHROUGH){
 if let Event::Text(value)|Event::Code(value)=event{text.push_str(&value);text.push(' ');}
 }
 json!({"url":format!("{}{}",site.prefix(),e.permalink),"title":e.title,"description":e.description,"content":text.split_whitespace().collect::<Vec<_>>().join(" "),"headings":e.toc.iter().map(|h|&h.title).collect::<Vec<_>>(),"tags":e.tags,"collection":e.collection})
 }).collect()
    }
}
