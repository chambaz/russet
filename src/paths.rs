//! Validation and mapping of URL paths and filesystem paths.
use crate::{BuildError, Result};
use laravel::str::Str;
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

/// The characters that a URL path segment can have without percent-encoding.
const ENCODED: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

/// Percent-encodes a file name for a URL path segment: `My Photo@2x.png` becomes
/// `My%20Photo%402x.png`.
pub(crate) fn encode_segment(name: &str) -> String {
    percent_encoding::utf8_percent_encode(name, ENCODED).to_string()
}

pub(crate) fn encode_relative(path: &Path) -> String {
    path.iter()
        .map(|part| encode_segment(&part.to_string_lossy()))
        .collect::<Vec<_>>()
        .join("/")
}

/// The characters other than letters and digits that a URL path segment can have without
/// percent-encoding, as RFC 3986 defines them, and `%` for escapes. `:` and `*` are left out,
/// because Windows does not allow them in file names.
const SEGMENT_CHARACTERS: &[u8] = b"-._~!$&'()+,;=@%";

/// Decodes one URL path segment. Returns `None` if the segment is not safe as a file name.
fn decode_segment(segment: &str) -> Option<std::borrow::Cow<'_, str>> {
    let raw_safe = segment
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || SEGMENT_CHARACTERS.contains(&b));
    let escapes_valid = segment.split('%').skip(1).all(|escape| {
        escape.len() >= 2 && escape.as_bytes()[..2].iter().all(u8::is_ascii_hexdigit)
    });
    if !raw_safe || !escapes_valid {
        return None;
    }
    let decoded = percent_encoding::percent_decode_str(segment)
        .decode_utf8()
        .ok()?;
    portable(&decoded).then_some(decoded)
}

/// Checks that a URL path is absolute, has no query, and uses only safe segments.
///
/// A segment can have letters, digits, the other characters that RFC 3986 allows in a path
/// except `:` and `*`, such as `@` in `/@adam`, and percent-escapes, such as `My%20Photo.png`. Decoded, it must be a
/// safe file name.
pub(crate) fn validate_url_path(path: &str) -> Result<()> {
    visit_segments(path, |_| {})
}

fn visit_segments(path: &str, mut visit: impl FnMut(&str)) -> Result<()> {
    let invalid = || BuildError::InvalidPath(path.to_owned());
    let relative = path.strip_prefix('/').ok_or_else(invalid)?;
    for segment in relative.split_terminator('/') {
        if segment.is_empty() {
            return Err(invalid());
        }
        visit(&decode_segment(segment).ok_or_else(invalid)?);
    }
    Ok(())
}

/// Returns the published URL path of an application path: `/about` becomes `/about/`.
///
/// A path whose last segment has a file extension, such as `/feed.json`, is not changed. Add a
/// trailing slash to publish such a path as a page: `/v1.2/`.
pub(crate) fn published_path(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    let is_file = trimmed
        .rsplit('/')
        .next()
        .is_some_and(|segment| segment.contains('.'));
    if is_file && !path.ends_with('/') {
        trimmed.to_owned()
    } else {
        format!("{trimmed}/")
    }
}

/// Maps a URL path to its published URL path and its output file.
///
/// `/about` becomes `/about/` in `about/index.html`, and `/feed.json` stays `feed.json`.
pub(crate) fn output_path(path: &str) -> Result<(String, PathBuf)> {
    output_for(path, published_path(path))
}

/// Maps the URL path of a file to its output file. The path does not change, so a file without
/// an extension, such as `/docs/Makefile`, stays a file.
pub(crate) fn file_output_path(path: &str) -> Result<(String, PathBuf)> {
    if path.ends_with('/') {
        return Err(BuildError::InvalidPath(path.to_owned()));
    }
    output_for(path, path.to_owned())
}

/// The output file of a published URL path.
fn output_for(path: &str, published: String) -> Result<(String, PathBuf)> {
    let mut output = PathBuf::with_capacity(path.len() + "index.html".len());
    visit_segments(path, |part| output.push(part))?;
    if published.ends_with('/') {
        output.push("index.html");
    }
    Ok((published, output))
}

/// Returns true if an output file is an HTML page.
pub(crate) fn is_page(output: &Path) -> bool {
    output
        .extension()
        .is_some_and(|extension| extension == "html")
}

fn portable(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    !name.ends_with([' ', '.'])
        && !name.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*'])
        && !name.chars().any(char::is_control)
        && !matches!(
            stem.as_str(),
            "CON" | "NUL" | "PRN" | "AUX" | "CONIN$" | "CONOUT$"
        )
        && !stem
            .strip_prefix("COM")
            .or_else(|| stem.strip_prefix("LPT"))
            .is_some_and(|n| {
                matches!(
                    n,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
}

/// Checks that a filesystem path is relative and cannot leave its root.
pub(crate) fn ensure_relative(path: &Path) -> Result<()> {
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|c| !matches!(c, Component::Normal(s) if s.to_str().is_some_and(portable)))
    {
        return Err(BuildError::InvalidPath(format!(
            "expected a safe relative path, found {}",
            path.display()
        )));
    }
    Ok(())
}

/// Checks that no component of `path` below `base` is a symbolic link.
pub(crate) fn ensure_no_symlink(base: &Path, path: &Path) -> Result<()> {
    let mut current = base.to_owned();
    for component in path.components() {
        current.push(component);
        if fs::symlink_metadata(&current).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(BuildError::Symlink(current));
        }
    }
    Ok(())
}

/// Returns true if `value` can be used as one URL segment.
pub(crate) fn valid_slug(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Returns a hint for a value that is not a valid slug, such as `Try "my-post"` for `My Post`.
pub(crate) fn slug_hint(value: &str) -> String {
    let slug = value.slug();
    if valid_slug(&slug) {
        format!("Try {slug:?}")
    } else {
        "Use lowercase ASCII letters, numbers or hyphens".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_urls_to_output_files() {
        for (path, url, file) in [
            ("/", "/", "index.html"),
            ("/about", "/about/", "about/index.html"),
            ("/about/", "/about/", "about/index.html"),
            ("/blog/hello", "/blog/hello/", "blog/hello/index.html"),
            ("/404.html", "/404.html", "404.html"),
            ("/feed.json", "/feed.json", "feed.json"),
            ("/a/robots.txt", "/a/robots.txt", "a/robots.txt"),
            ("/v1.2/", "/v1.2/", "v1.2/index.html"),
            (
                "/files/My%20Photo%402x.png",
                "/files/My%20Photo%402x.png",
                "files/My Photo@2x.png",
            ),
        ] {
            let (canonical, output) = output_path(path).unwrap();
            assert_eq!(canonical, url, "{path}");
            assert_eq!(output, Path::new(file), "{path}");
        }
    }

    #[test]
    fn only_html_files_are_pages() {
        assert!(is_page(Path::new("about/index.html")));
        assert!(is_page(Path::new("404.html")));
        assert!(!is_page(Path::new("feed.json")));
        assert!(!is_page(Path::new("LICENSE")));
    }

    #[test]
    fn rejects_unsafe_url_paths() {
        for path in [
            "",
            "about",
            "/../x",
            "/a/./b",
            "/foo/%2e%2e",
            "//example.com",
            "/a//b",
            "/foo?x=1",
            "/foo#x",
            "/foo\\bar",
            "/{slug}",
            "/caf\u{e9}",
            "/a b",
            "/a:b",
            "/a*b",
            "/a\"b",
        ] {
            assert!(output_path(path).is_err(), "{path}");
        }
    }

    #[test]
    fn accepts_the_path_characters_of_rfc_3986() {
        let (published, output) = output_path("/@adam/it's(1)+2,3;a=b!$&").unwrap();
        assert_eq!(published, "/@adam/it's(1)+2,3;a=b!$&/");
        assert_eq!(output, Path::new("@adam/it's(1)+2,3;a=b!$&/index.html"));
    }

    #[test]
    fn rejects_unsafe_escapes() {
        for path in [
            "/%2e%2e/x",
            "/a%2fb",
            "/a%5cb",
            "/a%00",
            "/a%zz",
            "/a%2",
            "/%c3",
        ] {
            assert!(output_path(path).is_err(), "{path}");
        }
        assert_eq!(encode_segment("My Photo@2x.png"), "My%20Photo%402x.png");
        assert_eq!(encode_segment("caf\u{e9}.png"), "caf%C3%A9.png");
    }

    #[test]
    fn encoded_and_reserved_names_are_rejected() {
        for path in [
            "/a%3Ab/",
            "/a%2A/",
            "/%3Cb%3Ex/",
            "/Nul.txt",
            "/a%20/",
            "/com1/",
        ] {
            assert!(validate_url_path(path).is_err(), "{path}");
        }
    }

    #[test]
    fn rejects_paths_that_are_not_safe_relative_paths() {
        for path in ["", "/etc", "../up", "a/../b", "./a"] {
            assert!(ensure_relative(Path::new(path)).is_err(), "{path}");
        }
        assert!(ensure_relative(Path::new("a/b.txt")).is_ok());
    }

    #[test]
    fn slugs_are_single_safe_segments() {
        assert!(valid_slug("hello-world_2"));
        for slug in ["", "a/b", "a.b", "a b", "caf\u{e9}"] {
            assert!(!valid_slug(slug), "{slug}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn finds_symlinked_components() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir(temp.path().join("real")).unwrap();
        std::os::unix::fs::symlink(temp.path().join("real"), temp.path().join("link")).unwrap();
        assert!(ensure_no_symlink(temp.path(), Path::new("real/file")).is_ok());
        assert!(matches!(
            ensure_no_symlink(temp.path(), Path::new("link/file")),
            Err(BuildError::Symlink(_))
        ));
    }

    #[test]
    fn encoded_segments_round_trip_and_canonical_paths_are_idempotent() {
        let parts = [
            "a", "b c", "é", "☕", "+", ",", "@", "#", "%", "-", "_", ".",
        ];
        for left in parts {
            for right in parts {
                let file = format!("file{left}{right}");
                let encoded = encode_segment(&file);
                if file.ends_with('.') {
                    assert!(decode_segment(&encoded).is_none());
                    continue;
                }
                assert_eq!(decode_segment(&encoded).unwrap(), file);
                for suffix in ["", "/"] {
                    let (url, path) = output_path(&format!("/docs/{encoded}{suffix}")).unwrap();
                    assert_eq!(output_path(&url).unwrap(), (url, path));
                }
            }
        }
    }
}
