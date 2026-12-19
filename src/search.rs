//! A static JSON document list for client-side search.
use crate::{BuildError, ContentRepository, Result, RussetConfig, site::SiteUrl};
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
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
                crate::paths::validate_url_path(&document.url)?;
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
    let mut text = String::new();
    let mut separator = Separator::None;
    for event in Parser::new_ext(markdown, crate::content::Markdown::OPTIONS) {
        match event {
            Event::Text(value) | Event::Code(value) => {
                push_text(&mut text, &mut separator, &value);
            }
            Event::Start(Tag::Image { .. })
            | Event::End(TagEnd::Image)
            | Event::FootnoteReference(_) => {
                if separator == Separator::None {
                    separator = Separator::Word;
                }
            }
            Event::SoftBreak | Event::HardBreak | Event::Rule => separator = Separator::Space,
            Event::InlineHtml(html) if is_html_break(&html) => separator = Separator::Space,
            Event::Start(tag) if !is_inline(tag.to_end()) => separator = Separator::Space,
            Event::End(tag) if !is_inline(tag) => separator = Separator::Space,
            _ => {}
        }
    }
    text
}

#[derive(PartialEq, Eq)]
enum Separator {
    None,
    // Image alt text and omitted footnote markers separate words, not punctuation.
    Word,
    Space,
}

fn push_text(out: &mut String, separator: &mut Separator, value: &str) {
    if value.is_empty() {
        return;
    }
    if value.starts_with(char::is_whitespace) {
        *separator = Separator::Space;
    }
    for word in value.split_whitespace() {
        let space = match separator {
            Separator::None => false,
            Separator::Word => {
                out.ends_with(char::is_alphanumeric) && word.starts_with(char::is_alphanumeric)
            }
            Separator::Space => !out.is_empty(),
        };
        if space {
            out.push(' ');
        }
        out.push_str(word);
        *separator = Separator::Space;
    }
    if !value.ends_with(char::is_whitespace) {
        *separator = Separator::None;
    }
}

fn is_inline(tag: TagEnd) -> bool {
    matches!(
        tag,
        TagEnd::Emphasis
            | TagEnd::Strong
            | TagEnd::Strikethrough
            | TagEnd::Superscript
            | TagEnd::Subscript
            | TagEnd::Link
    )
}

fn is_html_break(html: &str) -> bool {
    let Some(rest) = html
        .trim()
        .as_bytes()
        .strip_prefix(b"<")
        .and_then(|b| b.strip_suffix(b">"))
    else {
        return false;
    };
    rest.len() >= 2
        && rest[..2].eq_ignore_ascii_case(b"br")
        && rest
            .get(2)
            .is_none_or(|b| *b == b'/' || b.is_ascii_whitespace())
}

#[cfg(test)]
mod tests {
    use super::plain_text;

    #[test]
    fn preserves_inline_word_and_punctuation_boundaries() {
        assert_eq!(
            plain_text("A micro**service** and `foo`bar."),
            "A microservice and foobar."
        );
        assert_eq!(
            plain_text("See [the build command](/docs/build/)."),
            "See the build command."
        );
        assert_eq!(
            plain_text(r"Escaped foo\_bar and a&amp;b."),
            "Escaped foo_bar and a&b."
        );
        assert_eq!(plain_text("`foo` `bar` and `a   b`"), "foo bar and a b");
        assert_eq!(
            plain_text("A *very* ~~old~~ [link](https://example.org)![icon](x.png)."),
            "A very old link icon."
        );
        assert_eq!(plain_text("one<em>two</em>."), "onetwo.");
    }

    #[test]
    fn images_and_footnote_markers_separate_words_without_detaching_punctuation() {
        assert_eq!(plain_text("[Next](/next/)![arrow](x.png)."), "Next arrow.");
        assert_eq!(
            plain_text("left![micro**service**](x)right"),
            "left microservice right"
        );
        assert_eq!(plain_text("one![](x)two ![a](x)![b](y)"), "one two a b");
        assert_eq!(plain_text("one[^1]two[^1].\n\n[^1]: Note"), "one two. Note");
        assert_eq!(
            plain_text("(![猫](cat)) 一[^1]二\n\n[^1]: 注"),
            "(猫) 一 二 注"
        );
    }

    #[test]
    fn separates_blocks_breaks_lists_and_tables() {
        assert_eq!(
            plain_text("## Heading\n\nLine one\nline two  \nline three\n\nNext para."),
            "Heading Line one line two line three Next para."
        );
        assert_eq!(
            plain_text("one<br>two<br />three<BR>four"),
            "one two three four"
        );
        assert_eq!(
            plain_text("- outer\n  - inner\n- second"),
            "outer inner second"
        );
        assert_eq!(
            plain_text("| ColA | ColB |\n| --- | --- |\n| one<br>two | three |"),
            "ColA ColB one two three"
        );
        assert_eq!(
            plain_text("Intro\n\n```rust\nlet x = 1;\n```\n\nOutro"),
            "Intro let x = 1; Outro"
        );
    }

    #[test]
    fn indexes_rendered_extensions_as_plain_text() {
        assert_eq!(
            plain_text("- [x] Ship it\n- [ ] Test it"),
            "Ship it Test it"
        );
        assert_eq!(plain_text("> [!NOTE]\n> Read this."), "Read this.");
    }

    #[test]
    fn keeps_typed_quotes_dashes_and_ellipses() {
        let text = r#"It's "quoted" -- and more..."#;
        assert_eq!(plain_text(text), text);
    }
}
