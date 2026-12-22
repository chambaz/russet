//! Explicitly opt-in live HTML fragments inside an otherwise static page.
//!
//! This module emits inert HTML markers. Their frontend enhancement and
//! live endpoint are intentionally application-owned, not implicit prerendering.
use crate::{BuildError, Result};

/// A safe, inert placeholder for a public page that fetches a live fragment.
///
/// The URL must be an absolute Laravel application path (without deployment
/// prefix) and should point to an explicitly live, authenticated GET handler.
/// Render a meaningful fallback so the exported page works without JavaScript.
/// The application must serve trusted HTML with `Cache-Control: private, no-store`
/// for personalized fragment responses.
pub fn placeholder(path: &str, fallback: &str) -> Result<String> {
    validate(path)?;
    Ok(format!(
        "<div data-russet-fragment=\"{}\" aria-busy=\"true\">{}</div>",
        escape(path),
        escape(fallback),
    ))
}

fn validate(path: &str) -> Result<()> {
    if !path.starts_with('/')
        || path.starts_with("//")
        || path.chars().any(char::is_control)
        || path.contains('%')
        || path.chars().any(|ch| matches!(ch, '?' | '#' | '\\'))
        || path.split('/').any(|part| part == "." || part == "..")
        || path[1..].contains("//")
    {
        return Err(BuildError::InvalidPath(path.into()));
    }
    Ok(())
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emits_inert_markup_and_escapes_all_untrusted_fallback_content() {
        assert_eq!(
            placeholder("/account/menu", "<script>alert('x')</script>").unwrap(),
            "<div data-russet-fragment=\"/account/menu\" aria-busy=\"true\">&lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt;</div>"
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
            "/menu?token=secret",
            "/menu#fragment",
            "/menu\\admin",
            "/menu\nadmin",
        ] {
            assert!(placeholder(invalid, "Loading…").is_err(), "{invalid:?}");
        }
    }
}
