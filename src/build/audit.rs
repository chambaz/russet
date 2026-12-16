//! Optional metadata checks. Read final HTML, including changes made by tasks.
use crate::{BuildError, ContentRepository, ExportTarget, Result, site::SiteUrl};
use htmlize::{unescape, unescape_attribute};
use lol_html::{RewriteStrSettings, element, html_content::UserData, rewrite_str, text};
use std::{collections::HashMap, path::Path};
use url::Url;

#[derive(Default)]
struct Metadata {
    title: String,
    description: bool,
    canonical: Option<String>,
}

fn metadata(html: &str) -> std::result::Result<Metadata, lol_html::errors::RewritingError> {
    struct Inert;
    let mut meta = Metadata::default();
    let html_title = std::cell::Cell::new(false);
    rewrite_str(
        html,
        RewriteStrSettings::new()
            .append_element_content_handler(element!("template *, svg *", |el| {
                el.set_user_data(Inert);
                Ok(())
            }))
            .append_element_content_handler(element!("title", |el| {
                // Inline SVG icons and inert templates do not set the document title.
                html_title.set(!el.user_data().is::<Inert>());
                Ok(())
            }))
            .append_element_content_handler(text!("title", |chunk| {
                if html_title.get() {
                    meta.title.push_str(chunk.as_str());
                }
                Ok(())
            }))
            .append_element_content_handler(element!("meta[name]", |el| {
                if !el.user_data().is::<Inert>()
                    && el
                        .get_attribute("name")
                        .is_some_and(|v| v.eq_ignore_ascii_case("description"))
                    && el
                        .get_attribute("content")
                        .is_some_and(|v| !unescape_attribute(v).trim().is_empty())
                {
                    meta.description = true;
                }
                Ok(())
            }))
            .append_element_content_handler(element!("link[rel][href]", |el| {
                if !el.user_data().is::<Inert>()
                    && el.get_attribute("rel").is_some_and(|v| {
                        v.split_ascii_whitespace()
                            .any(|r| r.eq_ignore_ascii_case("canonical"))
                    })
                    && let Some(value) = el.get_attribute("href")
                {
                    meta.canonical = Some(unescape_attribute(value).trim().to_owned());
                }
                Ok(())
            })),
    )?;
    meta.title = unescape(meta.title)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    Ok(meta)
}

pub(super) fn inspect(
    root: &Path,
    site: &SiteUrl,
    targets: &[ExportTarget],
    content: &ContentRepository,
) -> Result<Vec<String>> {
    let mut warnings = Vec::new();
    let mut titles = HashMap::new();
    let mut canonicals = HashMap::new();
    for target in targets {
        if !target.indexable(content) {
            continue;
        }
        let path = &target.canonical_path;
        let file = root.join(&target.output_path);
        let html = std::fs::read_to_string(&file).map_err(|e| BuildError::file(&file, e))?;
        let meta = metadata(&html).map_err(|e| BuildError::content(&file, e))?;
        if !meta.description {
            warnings.push(format!("{path}: missing description"));
        }
        let canonical = meta.canonical.filter(|v| !v.is_empty()).and_then(|href| {
            Url::parse(&site.absolute(path))
                .ok()?
                .join(&href)
                .ok()
                .map(String::from)
        });
        for (label, value, seen) in [
            ("title", Some(meta.title), &mut titles),
            ("canonical URL", canonical, &mut canonicals),
        ] {
            if let Some(value) = value.filter(|v| !v.is_empty()) {
                let first = *seen.entry(value).or_insert(path);
                if first != path {
                    warnings.push(format!("{path}: duplicate {label} (also on {first})"));
                }
            } else {
                warnings.push(format!("{path}: missing {label}"));
            }
        }
    }
    Ok(warnings)
}
