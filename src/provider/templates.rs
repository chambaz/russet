use crate::{content::Markdown, site::SiteUrl};
use laravel::view::minijinja::{self, value::Kwargs};

/// The template filter `markdown`: `{{ text | markdown }}`, or `{{ text | markdown(inline=true) }}`
/// without the paragraph around a single paragraph. Raw HTML is escaped.
pub(super) fn markdown_filter(
    text: &str,
    options: &Kwargs,
    markdown: Markdown<'_>,
) -> Result<minijinja::Value, minijinja::Error> {
    let inline: Option<bool> = options.get("inline")?;
    options.assert_all_used()?;
    let html = markdown
        .render(text)
        .map_err(|e| minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, e.to_string()))?
        .html;
    let html = match inline.unwrap_or(false) {
        true => unwrap_paragraph(&html).unwrap_or(&html),
        false => &html,
    };
    Ok(minijinja::Value::from_safe_string(html.to_owned()))
}

/// Returns the content of `<p>..</p>` if the HTML is one paragraph.
fn unwrap_paragraph(html: &str) -> Option<&str> {
    let inner = html.trim_end().strip_prefix("<p>")?.strip_suffix("</p>")?;
    (!inner.contains("<p>")).then_some(inner)
}

/// The site data of collection views. `url` is the origin, such as `https://example.com`,
/// without the deployment prefix: links to the site get the prefix when the build rewrites them,
/// as they do with Laravel's `url()`.
pub(super) fn site_data(repo: &crate::ContentRepository) -> serde_json::Value {
    let app = &laravel::config().app;
    let site = SiteUrl::parse(&app.url).ok();
    let url = site.as_ref().map_or(app.url.as_str(), SiteUrl::origin);
    let prefix = site.as_ref().map_or("", SiteUrl::prefix);
    let extra = &repo.data()["site"];
    serde_json::json!({
        "url": url,
        "base_path": format!("{prefix}/"),
        "name": app.name,
        "title": extra["title"].as_str().unwrap_or(&app.name),
        "description": extra["description"].as_str().unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unwraps_only_a_single_paragraph() {
        assert_eq!(
            unwrap_paragraph("<p>One <em>a</em></p>\n"),
            Some("One <em>a</em>")
        );
        assert_eq!(unwrap_paragraph("<p>One</p>\n<p>Two</p>\n"), None);
        assert_eq!(unwrap_paragraph("<ul><li>a</li></ul>"), None);
    }
}
