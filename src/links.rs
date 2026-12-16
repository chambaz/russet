//! Links in exported HTML: rewriting them for the published site, and collecting them.
//!
//! An application writes links for its own router, such as `/about` or
//! `https://example.com/about`. The published site serves that page at `/about/`, below the
//! deployment prefix. Each link to the site is rewritten to the published URL.
use crate::{BuildError, Result, paths::published_path, site::SiteUrl};
use htmlize::{escape_attribute, unescape_attribute};
use lol_html::{RewriteStrSettings, element, html_content::UserData, rewrite_str};
use std::{cell::RefCell, collections::HashSet};
use url::Url;

/// The attributes that hold one URL.
const URL_ATTRIBUTES: [&str; 4] = ["href", "src", "poster", "action"];

/// The links of one page to other paths of the site, and the ids that links can point to.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct PageLinks {
    #[cfg(feature = "inertia")]
    pub outside_mount: Vec<String>,
    /// Site paths from `<a href>`, such as `/about/`. These are pages that a crawl can export.
    pub anchors: Vec<String>,
    /// Site paths from all other links except form actions, such as `/css/site.css`.
    pub resources: Vec<String>,
    /// The site path and the decoded fragment of each `<a href>` with a fragment, such as
    /// `("/about/", "team")` for `/about#team`. A link such as `#team` has the path of the page.
    pub fragments: Vec<(String, String)>,
    /// The `id` attributes of the page, and the `name` attributes of its `<a>` elements.
    pub ids: HashSet<String>,
    /// True if the page has `<meta name="robots">` with `noindex`.
    pub noindex: bool,
}

#[derive(Clone, Copy)]
enum Kind {
    Anchor,
    Resource,
    /// A form action. It is rewritten but not collected, because a static site has no forms.
    Action,
}

/// A link to the site, resolved from the page that contains it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct SiteLink {
    /// The published URL path without the deployment prefix, such as `/about/`.
    pub path: String,
    /// The value to write in the published page.
    pub published: String,
    /// The decoded fragment, such as `team` for `/about#team`.
    pub fragment: Option<String>,
}

/// The form of a rewritten link.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    /// An absolute link stays absolute, and a relative link becomes a path.
    Keep,
    /// Every link becomes an absolute URL.
    Absolute,
    /// Inspect URLs that already contain the deployment prefix.
    Published,
}

/// Rewrites links for the published site.
pub(crate) struct Linker<'a> {
    site: &'a SiteUrl,
    /// Returns true if a decoded site path, such as `LICENSE` for `/LICENSE`, is a file of the
    /// output. A link to such a file keeps its path, even without a file extension.
    is_file: &'a (dyn Fn(&str) -> bool + Sync),
}

impl<'a> Linker<'a> {
    pub(crate) fn new(site: &'a SiteUrl, is_file: &'a (dyn Fn(&str) -> bool + Sync)) -> Self {
        Self { site, is_file }
    }

    /// The URL of a page at the published path `page`, such as `/blog/post/`.
    fn page_url(&self, page: &str) -> Option<Url> {
        Url::parse(&format!("{}{page}", self.site.origin())).ok()
    }

    /// The published path of a path of the application: `/about` becomes `/about/`, and a file
    /// keeps its path.
    fn published_path(&self, path: &str) -> String {
        if self.is_file(path) {
            path.to_owned()
        } else {
            published_path(path)
        }
    }

    /// Returns true if the site path `path`, such as `/LICENSE`, is a file of the output.
    pub(crate) fn is_file(&self, path: &str) -> bool {
        let file = path.trim_start_matches('/');
        !path.ends_with('/') && !file.is_empty() && (self.is_file)(&decode(file))
    }

    /// Resolves `link` from the page at the published path `page`, such as `/blog/post/`.
    ///
    /// Returns `None` for a link to another site,
    /// and for a scheme such as `mailto:`.
    pub(crate) fn resolve(&self, page: &str, link: &str) -> Option<SiteLink> {
        self.resolve_from(&self.page_url(page)?, link, Form::Keep)
    }

    pub(crate) fn published_destination(&self, page: &str, link: &str) -> Option<SiteLink> {
        let base = self.page_url(&format!("{}{page}", self.site.prefix()))?;
        self.resolve_from(&base, link, Form::Published)
    }

    fn resolve_from(&self, base: &Url, link: &str, form: Form) -> Option<SiteLink> {
        let link = link.trim();
        if link.is_empty() {
            return None;
        }
        let url = base.join(link).ok()?;
        if !self.site.same_origin(&url) {
            return None;
        }
        // An application route may start with the same segments as the deployment
        // prefix. Only files read back from staging already include that prefix.
        let path = if form == Form::Published {
            let relative = url.path().strip_prefix(self.site.prefix())?;
            if relative.is_empty() {
                "/".to_owned()
            } else if relative.starts_with('/') {
                relative.to_owned()
            } else {
                return None;
            }
        } else {
            self.published_path(url.path())
        };
        let is_absolute =
            link.starts_with("//") || (link.contains(':') && Url::parse(link).is_ok());
        let mut published = if is_absolute || form == Form::Absolute {
            self.site.origin().to_owned()
        } else {
            String::new()
        };
        published.push_str(self.site.prefix());
        published.push_str(&path);
        if let Some(query) = url.query() {
            published.push('?');
            published.push_str(query);
        }
        if let Some(fragment) = url.fragment() {
            published.push('#');
            published.push_str(fragment);
        }
        let fragment = url.fragment().filter(|f| !f.is_empty()).map(decode);
        Some(SiteLink {
            path,
            published,
            fragment,
        })
    }

    /// Rewrites the site links of the HTML page at the published path `page`, and returns the
    /// page with its links.
    ///
    /// The attributes `href`, `src`, `poster`, `action` and `srcset` of all elements are
    /// rewritten. So are `imagesrcset` of `<link>`, `data` of `<object>`, `formaction` of
    /// `<button>` and `<input>`, and `xlink:href` of SVG `<use>` and `<image>`. The `content` of
    /// a `<meta>` element is rewritten if it is an absolute URL of the site. Relative links
    /// resolve from `<base href>` if the page has one.
    pub(crate) fn rewrite(&self, page: &str, html: &str) -> Result<(String, PageLinks)> {
        self.rewrite_as(page, html, Form::Keep)
    }

    /// Rewrites the site links of an HTML fragment to absolute URLs, for use outside the site.
    pub(crate) fn absolutize(&self, page: &str, html: &str) -> Result<String> {
        Ok(self.rewrite_as(page, html, Form::Absolute)?.0)
    }

    /// Read final HTML without modifying the file or adding a second prefix.
    pub(crate) fn inspect(&self, page: &str, html: &str) -> Result<PageLinks> {
        self.rewrite_as(
            &format!("{}{page}", self.site.prefix()),
            html,
            Form::Published,
        )
        .map(|(_, links)| links)
    }

    fn rewrite_as(&self, page: &str, html: &str, form: Form) -> Result<(String, PageLinks)> {
        let failed = |reason: String| BuildError::Render {
            path: page.to_owned(),
            linked_from: None,
            reason: crate::RenderFailure::Body(reason),
        };
        let page_url = self
            .page_url(page)
            .ok_or_else(|| failed(format!("{page} is not a valid path")))?;
        let links = RefCell::new(PageLinks::default());
        // Relative links resolve from the page, or from `<base href>` after it.
        let base = RefCell::new(page_url.clone());
        let publish = |link: &str, kind: Kind| {
            let resolved = self.resolve_from(&base.borrow(), link, form);
            #[cfg(feature = "inertia")]
            if form == Form::Published
                && !link.trim().is_empty()
                && resolved.is_none()
                && let Ok(url) = base.borrow().join(link.trim())
                && self.site.same_origin(&url)
            {
                links.borrow_mut().outside_mount.push(url.path().to_owned());
            }
            let resolved = resolved?;
            let mut links = links.borrow_mut();
            match kind {
                Kind::Anchor => {
                    if let Some(fragment) = resolved.fragment {
                        links.fragments.push((resolved.path.clone(), fragment));
                    }
                    if !link.trim().starts_with(['#', '?']) || *base.borrow() != page_url {
                        links.anchors.push(resolved.path);
                    }
                }
                Kind::Resource => links.resources.push(resolved.path),
                Kind::Action => {}
            }
            if form == Form::Published
                || (form == Form::Keep && link.trim().starts_with(['#', '?']))
            {
                None
            } else {
                Some(resolved.published)
            }
        };
        let mut seen_base = false;
        let mut css = String::new();
        // Template contents belong to a separate document fragment.
        struct InTemplate;
        let template_contents = element!("template *", |element| {
            element.set_user_data(InTemplate);
            Ok(())
        });
        let handler = element!("*", |element| {
            // A bare element has no links. Headings commonly have only an id.
            match element.attributes() {
                [] => return Ok(()),
                [attr] if attr.name() == "id" => {
                    if !element.user_data().is::<InTemplate>() {
                        links
                            .borrow_mut()
                            .ids
                            .insert(unescape_attribute(attr.value()).into_owned());
                    }
                    return Ok(());
                }
                _ => {}
            }
            let in_template = element.user_data().is::<InTemplate>();
            let tag = element.tag_name();
            if let Some(style) = element.get_attribute("style").map(unescape_attribute) {
                let css = rewrite_css(&style, &publish);
                if css != style {
                    element.set_attribute("style", &escape_attribute(css))?;
                }
            }
            if tag == "meta"
                && element
                    .get_attribute("http-equiv")
                    .is_some_and(|v| v.eq_ignore_ascii_case("refresh"))
                && let Some(value) = element.get_attribute("content").map(unescape_attribute)
                && let Some((delay, target)) = value.split_once(';')
                && let Some((key, url)) = target.split_once('=')
                && key.trim().eq_ignore_ascii_case("url")
                && let Some(url) = publish(url.trim().trim_matches(['\'', '"']), Kind::Anchor)
            {
                element
                    .set_attribute("content", &escape_attribute(format!("{delay}; url={url}")))?;
            }

            if tag == "base"
                && let Some(href) = element.get_attribute("href").map(unescape_attribute)
            {
                // Browsers only use the first base with an href, even if the href is empty.
                if seen_base
                    || element.namespace_uri() != "http://www.w3.org/1999/xhtml"
                    || in_template
                {
                    return Ok(());
                }
                seen_base = true;
                // The base resolves from the page URL, so publish it before it changes the base.
                if let Some(published) = publish(&href, Kind::Action) {
                    element.set_attribute("href", &escape_attribute(published))?;
                }
                if let Ok(url) = page_url.join(href.trim()) {
                    *base.borrow_mut() = url;
                }
                return Ok(());
            }
            if !in_template {
                let anchor_name = (tag == "a").then_some("name");
                for name in ["id"].into_iter().chain(anchor_name) {
                    if let Some(id) = element.get_attribute(name) {
                        links
                            .borrow_mut()
                            .ids
                            .insert(unescape_attribute(id).into_owned());
                    }
                }
            }
            // Only interpret special attributes on the elements that define them.
            let (extra, candidates) = match tag.as_str() {
                "object" => (Some("data"), None),
                "use" | "image" | "feimage" => (Some("xlink:href"), None),
                "button" | "input" => (Some("formaction"), None),
                "link" => (None, Some("imagesrcset")),
                _ => (None, Some("srcset")),
            };
            for name in URL_ATTRIBUTES.into_iter().chain(extra) {
                let Some(value) = element.get_attribute(name) else {
                    continue;
                };
                let value = unescape_attribute(value);
                let kind = match (tag.as_str(), name) {
                    ("a", "href") => {
                        // A template can supply its own targets when instantiated.
                        if in_template
                            && form != Form::Absolute
                            && value.trim_start().starts_with('#')
                            && *base.borrow() == page_url
                        {
                            continue;
                        }
                        Kind::Anchor
                    }
                    (_, "action" | "formaction") => Kind::Action,
                    _ => Kind::Resource,
                };
                if let Some(published) = publish(&value, kind) {
                    element.set_attribute(name, &escape_attribute(published))?;
                }
            }
            if let Some(candidates) = candidates
                && let Some(value) = element.get_attribute(candidates).map(unescape_attribute)
            {
                let updated = rewrite_srcset(&value, |url| publish(url, Kind::Resource));
                if updated != value {
                    element.set_attribute(candidates, &escape_attribute(updated))?;
                }
            }
            if tag == "meta"
                && !in_template
                && element
                    .get_attribute("name")
                    .is_some_and(|name| name.eq_ignore_ascii_case("robots"))
                && element
                    .get_attribute("content")
                    .is_some_and(|content| content.to_ascii_lowercase().contains("noindex"))
            {
                links.borrow_mut().noindex = true;
            }
            if tag == "meta"
                && let Some(value) = element.get_attribute("content").map(unescape_attribute)
                && Url::parse(value.trim()).is_ok()
                && let Some(published) = publish(&value, Kind::Resource)
            {
                element.set_attribute("content", &escape_attribute(published))?;
            }
            Ok(())
        });
        let styles = lol_html::text!("style", |chunk| {
            css.push_str(chunk.as_str());
            if chunk.last_in_text_node() {
                let result = rewrite_css(&css, &publish);
                css.clear();
                chunk.replace(&result, lol_html::html_content::ContentType::Html);
            } else {
                chunk.remove();
            }
            Ok(())
        });
        let settings = RewriteStrSettings::new()
            .append_element_content_handler(template_contents)
            .append_element_content_handler(handler)
            .append_element_content_handler(styles);
        let html = rewrite_str(html, settings)
            .map_err(|error| failed(format!("HTML could not be parsed: {error}")))?;
        Ok((html, links.into_inner()))
    }
}

/// A candidate URL runs up to ASCII whitespace. Commas inside a URL (including
/// data URIs) belong to it. A trailing comma ends a descriptorless candidate.
/// Replace only the URL slices so spacing and descriptors survive unchanged.
fn rewrite_srcset(input: &str, mut rewrite: impl FnMut(&str) -> Option<String>) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    let mut copied = 0;
    while cursor < bytes.len() {
        if bytes[cursor].is_ascii_whitespace() || bytes[cursor] == b',' {
            cursor += 1;
            continue;
        }
        let start = cursor;
        while cursor < bytes.len() && !bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        let token = &input[start..cursor];
        let url = token.trim_end_matches(',');
        if let Some(new) = rewrite(url) {
            out.push_str(&input[copied..start]);
            out.push_str(&new);
            copied = start + url.len();
        }
        if url.len() == token.len() {
            let mut in_parens = false;
            while cursor < bytes.len() {
                match bytes[cursor] {
                    b'(' => in_parens = true,
                    b')' => in_parens = false,
                    b',' if !in_parens => break,
                    _ => {}
                }
                cursor += 1;
            }
        }
    }
    out.push_str(&input[copied..]);
    out
}

/// Decodes a percent-encoded path or fragment, such as `My%20Photo.png`.
pub(crate) fn decode(text: &str) -> String {
    percent_encoding::percent_decode_str(text)
        .decode_utf8_lossy()
        .into_owned()
}

/// Builds the page that is published for a route that redirects to the published URL `location`.
///
/// A script keeps the query and the fragment of the old URL, unless `location` has its own.
/// Without JavaScript, a meta refresh redirects without them.
pub(crate) fn redirect_page(location: &str) -> String {
    let url = location
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let script_url = serde_json::to_string(location)
        .unwrap_or_default()
        .replace("</", "<\\/");
    format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Redirecting</title><meta name="robots" content="noindex"><link rel="canonical" href="{url}"><noscript><meta http-equiv="refresh" content="0; url={url}"></noscript><script>const to = new URL({script_url}, location.href); if (!to.search) to.search = location.search; if (!to.hash) to.hash = location.hash; location.replace(to.href);</script></head><body><a href="{url}">{url}</a></body></html>"#
    )
}

/// Preserve unrelated tokens, including string literals and comments.
fn rewrite_css(css: &str, publish: &impl Fn(&str, Kind) -> Option<String>) -> String {
    use cssparser::{Parser, ParserInput, Token};
    fn scan(
        parser: &mut Parser<'_, '_>,
        changes: &mut Vec<(usize, usize, String)>,
        publish: &impl Fn(&str, Kind) -> Option<String>,
        depth: usize,
    ) {
        if depth > 64 {
            return;
        }
        loop {
            let start = parser.position().byte_index();
            let url = match parser.next_including_whitespace_and_comments() {
                Err(_) => break,
                Ok(Token::UnquotedUrl(v)) => v.to_string(),
                Ok(Token::Function(name)) if name.eq_ignore_ascii_case("url") => {
                    let Ok(s) = parser.parse_nested_block::<_, _, ()>(|p| {
                        Ok(p.expect_string_cloned()?.to_string())
                    }) else {
                        continue;
                    };
                    s
                }
                Ok(
                    Token::Function(_)
                    | Token::CurlyBracketBlock
                    | Token::ParenthesisBlock
                    | Token::SquareBracketBlock,
                ) => {
                    let _ = parser.parse_nested_block::<_, _, ()>(|p| {
                        scan(p, changes, publish, depth + 1);
                        Ok(())
                    });
                    continue;
                }
                _ => continue,
            };
            if !url.starts_with('#')
                && let Some(rewritten) = publish(&url, Kind::Resource)
            {
                let mut replacement = String::from("url(");
                cssparser::serialize_string(&rewritten, &mut replacement).expect("write to string");
                replacement.push(')');
                changes.push((start, parser.position().byte_index(), replacement));
            }
        }
    }
    let mut changes = Vec::new();
    scan(
        &mut Parser::new(&mut ParserInput::new(css)),
        &mut changes,
        publish,
        0,
    );
    let mut result = css.to_owned();
    for (start, end, value) in changes.into_iter().rev() {
        result.replace_range(start..end, &value)
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(url: &str) -> SiteUrl {
        SiteUrl::parse(url).unwrap()
    }

    fn no_files(_: &str) -> bool {
        false
    }

    fn published(site_url: &str, page: &str, link: &str) -> Option<String> {
        let site = site(site_url);
        Linker::new(&site, &no_files)
            .resolve(page, link)
            .map(|link| link.published)
    }

    fn rewrite(site: &SiteUrl, page: &str, html: &str) -> Result<(String, PageLinks)> {
        Linker::new(site, &no_files).rewrite(page, html)
    }

    #[test]
    fn site_links_get_the_prefix_and_keep_their_form() {
        let root = "https://example.com";
        let docs = "https://example.com/docs";
        for (site, link, expected) in [
            (root, "/about", "/about/"),
            (root, "/about?page=2#team", "/about/?page=2#team"),
            (
                root,
                "https://example.com/about",
                "https://example.com/about/",
            ),
            (docs, "/", "/docs/"),
            (docs, "/about", "/docs/about/"),
            (docs, "/css/site.css?id=1", "/docs/css/site.css?id=1"),
            (docs, "https://example.com", "https://example.com/docs/"),
            (
                docs,
                "//example.com/about",
                "https://example.com/docs/about/",
            ),
            (docs, "/docs/intro", "/docs/docs/intro/"),
        ] {
            assert_eq!(
                published(site, "/", link).as_deref(),
                Some(expected),
                "{link}"
            );
        }
    }

    #[test]
    fn relative_links_resolve_from_the_published_path() {
        let site = "https://example.com/docs";
        for (link, expected) in [
            ("other", "/docs/blog/post/other/"),
            ("../about", "/docs/blog/about/"),
            ("image.png", "/docs/blog/post/image.png"),
            ("./", "/docs/blog/post/"),
        ] {
            assert_eq!(
                published(site, "/blog/post/", link).as_deref(),
                Some(expected),
                "{link}"
            );
        }
    }

    #[test]
    fn absolutize_makes_every_site_link_absolute() {
        let html = r##"<a href="/about">A</a> <img src="photo.jpg"> <a href="#note">N</a> <a href="https://other.example/">O</a>"##;
        let site = site("https://example.com/docs");
        let output = Linker::new(&site, &no_files)
            .absolutize("/blog/post/", html)
            .unwrap();
        assert_eq!(
            output,
            r##"<a href="https://example.com/docs/about/">A</a> <img src="https://example.com/docs/blog/post/photo.jpg"> <a href="https://example.com/docs/blog/post/#note">N</a> <a href="https://other.example/">O</a>"##
        );
    }

    #[test]
    fn other_links_are_not_changed() {
        for link in [
            "",
            "https://other.example/about",
            "http://example.com/about",
            "https://example.com:8443/about",
            "mailto:me@example.com",
            "javascript:void(0)",
            "data:text/plain,hi",
            "tel:+123",
        ] {
            assert_eq!(published("https://example.com", "/", link), None, "{link}");
        }
    }

    #[test]
    fn rewrites_a_page_and_collects_its_links() {
        let html = r##"<html><head>
<link rel="stylesheet" href="/css/site.css">
<link rel="canonical" href="https://example.com/blog/post">
<meta property="og:url" content="https://example.com/blog/post">
<meta name="description" content="/not/a/link">
</head><body>
<a href="/about">About</a> <a href="#top">Top</a> <a href="https://laravel.com">Laravel</a>
<img src="/img/a.png" srcset="/img/a.png 1x, /img/a@2x.png 2x">
<video poster="/img/p.jpg"></video>
<form action="/search"></form>
</body></html>"##;
        let (output, links) =
            rewrite(&site("https://example.com/docs"), "/blog/post/", html).unwrap();
        for expected in [
            r#"href="/docs/css/site.css""#,
            r#"<link rel="canonical" href="https://example.com/docs/blog/post/">"#,
            r#"content="https://example.com/docs/blog/post/""#,
            r#"content="/not/a/link""#,
            r#"<a href="/docs/about/">"#,
            r##"<a href="#top">"##,
            r#"<a href="https://laravel.com">"#,
            r#"src="/docs/img/a.png""#,
            r#"srcset="/docs/img/a.png 1x, /docs/img/a@2x.png 2x""#,
            r#"poster="/docs/img/p.jpg""#,
            r#"action="/docs/search/""#,
        ] {
            assert!(output.contains(expected), "{expected}\n{output}");
        }
        assert_eq!(links.anchors, ["/about/"]);
        assert_eq!(
            links.fragments,
            [("/blog/post/".to_owned(), "top".to_owned())]
        );
        assert_eq!(
            links.resources,
            [
                "/css/site.css",
                "/blog/post/",
                "/blog/post/",
                "/img/a.png",
                "/img/a.png",
                "/img/a@2x.png",
                "/img/p.jpg",
            ]
        );
    }

    #[test]
    fn rewrites_the_attributes_of_single_elements() {
        let html = r##"<link rel="preload" as="image" imagesrcset="/a.png 1x, /b.png 2x"><object data="/guide.pdf"></object><svg><use xlink:href="/sprite.svg#home"/><use xlink:href="#local"/></svg><form><button formaction="/send">Send</button></form><p data="/not-a-link"></p>"##;
        let (output, links) = rewrite(&site("https://example.com/docs"), "/", html).unwrap();
        for expected in [
            r#"imagesrcset="/docs/a.png 1x, /docs/b.png 2x""#,
            r#"<object data="/docs/guide.pdf">"#,
            r##"xlink:href="/docs/sprite.svg#home""##,
            r##"<use xlink:href="#local"/>"##,
            r#"<button formaction="/docs/send/">"#,
            r#"<p data="/not-a-link">"#,
        ] {
            assert!(output.contains(expected), "{expected}\n{output}");
        }
        assert_eq!(
            links.resources,
            ["/a.png", "/b.png", "/guide.pdf", "/sprite.svg", "/"]
        );
    }

    #[test]
    fn id_only_elements_match_the_full_attribute_path() {
        let site = site("https://example.org/docs");
        for tag in ["h2", "a", "div", "span"] {
            for value in ["", "a&amp;b", "&#x23;", "café"] {
                let ids = |extra: &str| {
                    let source = format!(r#"<{tag} ID="{value}"{extra}></{tag}>"#);
                    let (html, links) = rewrite(&site, "/", &source).unwrap();
                    assert_eq!(html, source);
                    links.ids
                };
                assert_eq!(ids(""), ids(" class=other"));
            }
        }
    }

    #[test]
    fn collects_ids_and_fragment_links() {
        let html = r##"<h2 id="intro">I</h2><a name="old"></a><a href="#intro">a</a> <a href="/guide#caf%C3%A9">b</a> <a href="#">c</a> <img id="pic" src="/x.png#y">"##;
        let (_, links) = rewrite(&site("https://example.com"), "/page/", html).unwrap();
        assert_eq!(
            links.ids,
            HashSet::from(["intro".to_owned(), "old".to_owned(), "pic".to_owned()])
        );
        assert_eq!(
            links.fragments,
            [
                ("/page/".to_owned(), "intro".to_owned()),
                ("/guide/".to_owned(), "caf\u{e9}".to_owned()),
            ]
        );
    }

    #[test]
    fn links_to_files_keep_their_path() {
        let site = site("https://example.com/docs");
        let is_file = |path: &str| matches!(path, "LICENSE" | "files/My Photo");
        let linker = Linker::new(&site, &is_file);
        let published = |link| linker.resolve("/", link).map(|link| link.published);
        assert_eq!(published("/LICENSE").as_deref(), Some("/docs/LICENSE"));
        assert_eq!(
            published("/files/My%20Photo").as_deref(),
            Some("/docs/files/My%20Photo")
        );
        assert_eq!(published("/about").as_deref(), Some("/docs/about/"));
    }

    #[test]
    fn only_html_bases_outside_templates_set_the_document_base() {
        let site = site("https://example.org/docs");
        let linker = Linker::new(&site, &|_| false);
        for inert in [
            r#"<template><base href="/unused/"></template>"#,
            r#"<template><template></template><base href="/unused/"></template>"#,
            r#"<svg><base href="/unused/"></base></svg>"#,
        ] {
            for (base, expected) in [
                ("", "/guide/intro/"),
                (r#"<base href="/manual/">"#, "/manual/intro/"),
            ] {
                let source = format!(r#"{inert}{base}<a href="intro">Intro</a>"#);
                let (html, links) = linker.rewrite("/guide/", &source).unwrap();
                assert_eq!(links.anchors, [expected], "{source}");
                assert!(html.contains(&format!(r#"href="/docs{expected}""#)));
                assert_eq!(linker.inspect("/guide/", &html).unwrap(), links);
            }
        }
    }

    #[test]
    fn only_the_first_base_with_href_affects_relative_urls() {
        for mount in ["", "/guide", "/guide/v2"] {
            let site = site(&format!("https://example.org{mount}"));
            let linker = Linker::new(&site, &|file| file.ends_with("LICENSE"));
            for base in ["sub/", "../manual/", "/guide/"] {
                let expected = Url::parse("https://example.org/guide/")
                    .unwrap()
                    .join(base)
                    .unwrap();
                let html = format!(
                    r#"<base target="_blank"><base href="{base}"><base href="/unused/"><a href="LICENSE?q=1#x">Read</a>"#
                );
                let (output, links) = linker.rewrite("/guide/", &html).unwrap();
                let file = format!("{}LICENSE", expected.path());
                assert_eq!(links.anchors, [file.as_str()]);
                assert!(output.contains(&format!(r#"href="{mount}{file}?q=1#x""#)));
                assert_eq!(linker.inspect("/guide/", &output).unwrap(), links);
            }
        }
    }

    #[test]
    fn a_relative_base_resolves_from_the_page_once() {
        let html = r##"<head><base href="sub/"></head><img src="a.png">"##;
        let (output, _) = rewrite(&site("https://example.com"), "/based/", html).unwrap();
        assert!(output.contains(r#"<base href="/based/sub/">"#), "{output}");
        assert!(
            output.contains(r#"<img src="/based/sub/a.png">"#),
            "{output}"
        );
    }

    #[test]
    fn relative_links_resolve_from_the_base_element() {
        let html = r##"<head><base href="/manual/"></head><img src="diagram.svg"><a href="#part">P</a><a href="intro">I</a>"##;
        let (output, links) = rewrite(&site("https://example.com/docs"), "/about/", html).unwrap();
        for expected in [
            r#"<base href="/docs/manual/">"#,
            r#"<img src="/docs/manual/diagram.svg">"#,
            r#"<a href="/docs/manual/intro/">"#,
        ] {
            assert!(output.contains(expected), "{expected}\n{output}");
        }
        assert_eq!(links.resources, ["/manual/diagram.svg"]);
        assert_eq!(
            links.fragments,
            [("/manual/".to_owned(), "part".to_owned())]
        );
    }

    #[test]
    fn a_root_site_only_gets_trailing_slashes() {
        let html = r#"<a href="/about">About</a><a href="/blog/">Blog</a>"#;
        let (output, _) = rewrite(&site("https://example.com"), "/", html).unwrap();
        assert_eq!(
            output,
            r#"<a href="/about/">About</a><a href="/blog/">Blog</a>"#
        );
    }

    #[test]
    fn redirect_pages_escape_the_location() {
        let page = redirect_page("/a?b=1&c=\"</script>");
        assert!(page.contains(r#"content="0; url=/a?b=1&amp;c=&quot;&lt;/script&gt;""#));
        assert!(
            page.contains(r#"<link rel="canonical" href="/a?b=1&amp;c=&quot;&lt;/script&gt;">"#)
        );
        assert!(
            page.contains(r#"new URL("/a?b=1&c=\"<\/script>", location.href)"#),
            "{page}"
        );
        assert_eq!(page.matches("</script>").count(), 1, "{page}");
    }

    #[test]
    fn detects_noindex_pages() {
        let site = site("https://example.com");
        let (_, links) = rewrite(
            &site,
            "/",
            r#"<meta name="Robots" content="NOINDEX, follow">"#,
        )
        .unwrap();
        assert!(links.noindex);
        let (_, links) =
            rewrite(&site, "/", r#"<meta name="description" content="noindex">"#).unwrap();
        assert!(!links.noindex);
    }

    #[test]
    fn rewriting_and_inspection_agree_on_published_paths() {
        for prefix in ["", "/guide", "/guide/v2"] {
            let root = site(&format!("https://example.com{prefix}"));
            let linker = Linker::new(&root, &no_files);
            for target in [
                "",
                "  ",
                "/",
                "/blog",
                "/a%20b/",
                "../x",
                "/guide/report.html",
                "?q=1",
                "#local",
            ] {
                let html = format!(r#"<a href="{target}">go</a><form action="{target}"></form>"#);
                let (published, original) = linker.rewrite("/page/", &html).unwrap();
                assert_eq!(linker.inspect("/page/", &published).unwrap(), original);
            }
        }
    }

    #[test]
    fn rewritten_attributes_match_staged_inspection_and_feed_urls() {
        for prefix in ["", "/assets", "/v2/assets"] {
            let root = site(&format!("https://example.org{prefix}"));
            let linker = Linker::new(&root, &|name| name == "assets/LICENSE");
            for name in ["LICENSE", "My%20Photo.png", "caf%C3%A9.svg", "a,b.png"] {
                let path = format!("/assets/{name}");
                let markup = format!(
                    r#"<link imagesrcset="data:image/png;base64,AA 1x, {path} 2x"><object data="{path}"></object><svg><use xlink:href="{path}#pic"/></svg><input formaction="{path}"><p style="background:url('{path}')"></p><meta http-equiv="refresh" content="0;url={path}">"#
                );
                let (html, links) = linker.rewrite("/blog/", &markup).unwrap();
                assert_eq!(links.resources, vec![path.clone(); 4]);
                assert_eq!(links.anchors, [path.as_str()]);
                assert_eq!(linker.inspect("/blog/", &html).unwrap(), links);
                assert_eq!(html.matches(&format!("{prefix}{path}")).count(), 6);
                let feed = linker.absolutize("/blog/", &markup).unwrap();
                assert_eq!(feed.matches(&root.absolute(&path)).count(), 6);
            }
        }
    }

    #[test]
    fn responsive_urls_keep_descriptors_commas_and_whitespace() {
        let input = "data:image/png;base64,ABCD 1x,  /a,b.png 2x,
/icon.svg, /other.png 600w";
        let out = rewrite_srcset(input, |s| s.starts_with('/').then(|| format!("/prefix{s}")));
        assert_eq!(
            out,
            "data:image/png;base64,ABCD 1x,  /prefix/a,b.png 2x,
/prefix/icon.svg, /prefix/other.png 600w"
        );
    }

    #[test]
    fn rewrites_links_in_meta_refresh_and_css() {
        let site = site("https://example.org/docs");
        let html = r#"<meta http-equiv="Refresh" content="0; URL=/home"><style>p{background:url(/a.jpg)}</style><p style="background:url('/b.jpg')">"#;
        let (output, links) = rewrite(&site, "/", html).unwrap();
        for target in ["/docs/home/", "/docs/a.jpg", "/docs/b.jpg"] {
            assert!(output.contains(target), "{output}");
        }
        assert_eq!(links.resources.len(), 2);
    }

    #[test]
    fn a_repeated_id_does_not_fail_the_page() {
        let html = r#"<svg><linearGradient id="g"/></svg><svg><linearGradient id="g"/></svg>"#;
        let (_, links) = rewrite(&site("https://example.com"), "/", html).unwrap();
        assert_eq!(links.ids, HashSet::from(["g".to_owned()]));
    }

    #[test]
    fn template_contents_do_not_provide_ids_or_noindex() {
        let root = site("https://example.org/docs");
        let linker = Linker::new(&root, &no_files);
        let html = concat!(
            r#"<template id="tmpl">"#,
            r#"<div id="ghost"></div>"#,
            r#"<div id="ghost-attr" class="card"></div>"#,
            r#"<a name="legacy" href="/about#team">About</a>"#,
            r#"<meta name="robots" content="noindex">"#,
            r#"<template><a href="&#35;inner">Inner</a><div id="inner"></div></template>"#,
            r#"<span id="nested"></span>"#,
            r#"<meta name="robots" content="noindex">"#,
            r#"</template>"#,
            r#"<div id="live"></div>"#,
        );
        let (output, links) = linker.rewrite("/", html).unwrap();
        assert_eq!(
            links.ids,
            HashSet::from(["tmpl".to_owned(), "live".to_owned()])
        );
        assert!(!links.noindex);
        assert_eq!(links.anchors, ["/about/"]);
        assert_eq!(links.fragments, [("/about/".into(), "team".into())]);
        assert!(output.contains(r#"href="/docs/about/#team""#), "{output}");
        assert_eq!(linker.inspect("/", &output).unwrap(), links);
        let absolute = linker.absolutize("/", html).unwrap();
        assert!(absolute.contains(r#"href="https://example.org/docs/#inner""#));
    }

    #[test]
    fn template_fragments_still_follow_a_document_base() {
        let root = site("https://example.org/docs");
        let linker = Linker::new(&root, &no_files);
        let html = r##"<base href="/other/"><template><a href="#panel">Open</a></template>"##;
        let (output, links) = linker.rewrite("/", html).unwrap();
        assert_eq!(links.fragments, [("/other/".into(), "panel".into())]);
        assert_eq!(linker.inspect("/", &output).unwrap(), links);
    }
}
