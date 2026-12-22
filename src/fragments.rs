//! Load trusted live HTML into selected regions of a static page.
use crate::{BuildError, Result};
use laravel::view::minijinja::{Error, ErrorKind, Value};
use pulldown_cmark_escape::escape_html;

/// Browser ES module. Serve it as JavaScript and call `mountFragments()` to opt in.
pub const LOADER: &str = include_str!("../packages/fragments/loader.js");

pub(crate) fn fragment(path: &str, fallback: &str) -> std::result::Result<Value, Error> {
    placeholder(path, fallback)
        .map(Value::from_safe_string)
        .map_err(|e| Error::new(ErrorKind::InvalidOperation, e.to_string()))
}

/// A safe, inert placeholder for a public page that fetches a live fragment.
///
/// The URL must be an absolute Laravel application path (without deployment
/// prefix) and should point to an explicitly live, authenticated GET handler.
/// Render a meaningful fallback so the exported page works without JavaScript.
/// The application must serve trusted HTML with `Cache-Control: private, no-store`
/// for personalized fragment responses.
pub fn placeholder(path: &str, fallback: &str) -> Result<String> {
    if !path.starts_with('/')
        || path.contains("//")
        || path.contains(['%', '?', '#', '\\', ' '])
        || path.chars().any(char::is_control)
        || path.split('/').any(|part| matches!(part, "." | ".."))
    {
        return Err(BuildError::InvalidPath(path.into()));
    }
    let mut html = String::from("<div data-russet-fragment=\"");
    escape_html(&mut html, path).unwrap_or_default();
    html.push_str("\">");
    escape_html(&mut html, fallback).unwrap_or_default();
    html.push_str("</div>");
    Ok(html)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emits_inert_markup_and_escapes_all_untrusted_fallback_content() {
        assert_eq!(
            placeholder("/account/menu", "<script>alert('x')</script>").unwrap(),
            "<div data-russet-fragment=\"/account/menu\">&lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt;</div>"
        );
    }

    #[test]
    fn accepts_unicode_paths_but_rejects_unsafe_destinations() {
        assert!(placeholder("/menu/été", "Loading…").is_ok());
        for invalid in [
            "",
            "https://example.org/menu",
            "//example.org/menu",
            "/foo/../admin",
            "/foo/./bar",
            "/foo//bar",
            "/foo/.",
            "/foo/..",
            "/foo/%2f",
            "/foo bar",
            "/menu?token=secret",
            "/menu#fragment",
            "/menu\\admin",
            "/menu\nadmin",
        ] {
            assert!(placeholder(invalid, "Loading…").is_err(), "{invalid:?}");
        }
    }
}
