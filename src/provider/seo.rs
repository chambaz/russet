use crate::{RussetConfig, feed::escape, site::SiteUrl};
use laravel::view::minijinja::{
    Error, State, Value,
    value::{Kwargs, Object, from_args},
};
use std::{cell::RefCell, sync::Arc};

/// Defaults for the optional seo() template helper.
#[derive(Clone, Debug, Default)]
pub struct Seo {
    title: Option<String>,
    description: Option<String>,
    image: Option<String>,
    alt: Option<String>,
    separator: Option<String>,
}
impl Seo {
    /// Use defaults from the application and site data.
    pub fn new() -> Self {
        Self::default()
    }
    /// Site title.
    pub fn title(mut self, value: impl Into<String>) -> Self {
        self.title = Some(value.into());
        self
    }
    /// Fallback description.
    pub fn description(mut self, value: impl Into<String>) -> Self {
        self.description = Some(value.into());
        self
    }
    /// Social image path.
    pub fn image(mut self, value: impl Into<String>) -> Self {
        self.image = Some(value.into());
        self
    }
    /// Alternative text of the social image.
    pub fn image_alt(mut self, value: impl Into<String>) -> Self {
        self.alt = Some(value.into());
        self
    }
    /// Separator between the page title and site name.
    pub fn title_separator(mut self, value: impl Into<String>) -> Self {
        self.separator = Some(value.into());
        self
    }
}
#[derive(Default, serde::Serialize)]
pub(super) struct Page {
    pub kind: PageKind,
    pub collection: Option<String>,
    pub page_number: Option<usize>,
    pub path: String,
    pub title: String,
    pub description: String,
    pub url: String,
}

#[derive(Clone, Copy, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum PageKind {
    #[default]
    Route,
    Error,
    Entry,
    Collection,
    Taxonomy,
    Term,
}

tokio::task_local! {
    pub(super) static META: RefCell<Page>;
}

#[derive(serde::Serialize)]
struct Metadata {
    preview_only: bool,
    title: String,
    description: String,
    image: String,
    canonical: String,
    kind: PageKind,
}

fn metadata() -> Result<Metadata, Error> {
    let repo = super::context::repository()?;
    let config = laravel::config();
    let defaults = &config.section::<RussetConfig>().seo;
    let extra = &repo.data()["site"];
    let name = defaults
        .title
        .as_deref()
        .or(extra["title"].as_str())
        .unwrap_or(&config.app.name);
    let image = defaults
        .image
        .as_deref()
        .or(extra["image"].as_str())
        .unwrap_or_default();
    META.try_with(|slot| {
        let page = slot.borrow();
        let mut title = if page.title == config.app.name || page.title == name {
            name.to_owned()
        } else {
            page.title.clone()
        };
        let separator = defaults.separator.as_deref().unwrap_or(" - ");
        let include_site = title != name;
        if let Some(number) = page.page_number.filter(|&number| number > 1) {
            title.push_str(&format!("{separator}Page {number}"));
        }
        if include_site {
            title.push_str(separator);
            title.push_str(name);
        }
        let description = if page.description.is_empty() {
            defaults
                .description
                .as_deref()
                .or(extra["description"].as_str())
                .unwrap_or_default()
                .to_owned()
        } else {
            page.description.clone()
        };
        Metadata {
            preview_only: repo.preview_only(&page.path),
            title,
            description,
            image: absolute(image),
            canonical: page.url.clone(),
            kind: page.kind,
        }
    })
    .map_err(|_| {
        Error::new(
            laravel::view::minijinja::ErrorKind::InvalidOperation,
            "seo requires a request",
        )
    })
}

fn absolute(path: &str) -> String {
    if path.is_empty() || path.starts_with("https://") || path.starts_with("http://") {
        return path.to_owned();
    }
    SiteUrl::parse(&laravel::config().app.url)
        .map(|s| s.application_url(path))
        .unwrap_or_default()
}

#[derive(Debug)]
pub(super) struct Tags;
impl Object for Tags {
    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        Some(
            metadata()
                .and_then(|meta| Value::from_serialize(meta).get_item(key))
                .unwrap_or_else(Value::from),
        )
    }
    fn call(self: &Arc<Self>, state: &State<'_, '_>, args: &[Value]) -> Result<Value, Error> {
        let (opts,): (Kwargs,) = from_args(args)?;
        let config = laravel::config();
        let site = config.section::<RussetConfig>();
        let meta = metadata()?;
        let field = |key: &str, default: String| -> Result<String, Error> {
            Ok(escape(&opts.get::<Option<String>>(key)?.unwrap_or(default)))
        };
        let title = field("title", meta.title)?;
        let description = field("description", meta.description)?;
        let image = absolute(&field("image", meta.image)?);
        let alt = escape(
            &opts
                .get::<Option<String>>("image_alt")?
                .or_else(|| site.seo.alt.clone())
                .unwrap_or_default(),
        );
        let canonical = field("canonical", meta.canonical)?;
        let noindex = opts.get::<Option<bool>>("noindex")?.unwrap_or(false);
        opts.assert_all_used()?;
        let article = meta.kind == PageKind::Entry;
        let kind = if article { "article" } else { "website" };
        let mut out = format!(
            r#"<title>{title}</title><meta name="description" content="{description}"><meta property="og:type" content="{kind}"><meta property="og:title" content="{title}"><meta property="og:description" content="{description}"><meta name="twitter:title" content="{title}"><meta name="twitter:description" content="{description}">"#
        );
        let page = state.lookup("page").unwrap_or(Value::UNDEFINED);
        if noindex || meta.kind == PageKind::Error || meta.preview_only {
            out.push_str(r#"<meta name="robots" content="noindex, nofollow">"#)
        } else {
            out.push_str(&format!(r#"<link rel="canonical" href="{canonical}"><meta property="og:url" content="{canonical}">"#))
        }
        if !image.is_empty() {
            out.push_str(&format!(r#"<meta name="twitter:card" content="summary_large_image"><meta property="og:image" content="{image}"><meta property="og:image:alt" content="{alt}"><meta name="twitter:image" content="{image}"><meta name="twitter:image:alt" content="{alt}">"#))
        } else {
            out.push_str(r#"<meta name="twitter:card" content="summary">"#)
        }
        for (key, property) in [("date", "published_time"), ("updated", "modified_time")] {
            if article
                && let Ok(date) = page.get_attr(key)
                && date.is_true()
            {
                out.push_str(&format!(
                    r#"<meta property="article:{property}" content="{}">"#,
                    escape(&date.to_string())
                ))
            }
        }
        for feed in site.collections.iter().flat_map(|c| &c.feeds) {
            out.push_str(&format!(
                r#"<link rel="alternate" type="{}" href="{}">"#,
                feed.content_type().split(';').next().unwrap_or_default(),
                escape(&feed.path)
            ))
        }
        Ok(Value::from_safe_string(out))
    }
}
