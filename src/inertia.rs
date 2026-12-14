//! Static Inertia pages. Enable `RussetConfig::inertia(true)` and call
//! [`configure`] and [`capture`] from the corresponding Laravel middleware hooks.
//! All resolved props, including shared props, are public.
use crate::{BuildError, ExportTarget, RenderFailure, Result, export::Rendered, site::SiteUrl};
use laravel::inertia::{Config, PageObject, RootPage, props};
use std::cell::RefCell;

mod collections;
mod document;
mod output;
#[cfg(test)]
mod tests;
pub(crate) use output::{Pages, ROOT};

struct Visit {
    url: String,
    base: String,
    page: RefCell<Option<std::result::Result<PageObject, String>>>,
}

tokio::task_local! {
    static VISIT: Visit;
}

/// Call from `inertia::Middleware::configure`. Live requests retain the original config.
pub fn configure(config: Config) -> Config {
    let Ok((url, base)) = VISIT.try_with(|v| (v.url.clone(), v.base.clone())) else {
        return config;
    };
    config
        .resolve_url_using(move |_| url.clone())
        .share(move |_| {
            props! { russet => serde_json::json!({"base": base, "version": 1}) }
        })
}

/// Call before rendering the root view in `inertia::Middleware::root_view`.
/// Returns an error if Laravel fell back to client rendering during a build.
pub fn capture(root: &RootPage<'_>) -> laravel::Result<()> {
    VISIT
        .try_with(|visit| {
            let page = root.page();
            let mut slot = visit.page.borrow_mut();
            let result = if slot.is_some() {
                Err(format!("{}: multiple Inertia renders", page.component))
            } else if !root.ssr() {
                Err(format!(
                    "{}: SSR unavailable. Enable INERTIA_SSR and start the renderer",
                    page.component
                ))
            } else {
                validate(page, visit).map(|()| page.clone())
            };
            let error = result.as_ref().err().cloned();
            *slot = Some(result);
            match error {
                Some(message) => Err(laravel::Error::msg(message)),
                None => Ok(()),
            }
        })
        .unwrap_or(Ok(()))
}

/// Render Vite tags for the static mount. Use in the root view instead of rewriting
/// the complete document, which would change the markup React hydrates.
pub fn vite<I, S>(entries: I) -> laravel::Result<laravel::view::Html>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let tags = laravel::view::vite(entries);
    if VISIT.try_with(|_| ()).is_err() {
        return Ok(tags);
    }
    let site = SiteUrl::parse(&laravel::config().app.url)?;
    let (html, _) =
        crate::links::Linker::new(&site, &|_| false).rewrite("/", &tags.into_string())?;
    Ok(laravel::view::Html::raw(html))
}

fn validate(page: &PageObject, visit: &Visit) -> std::result::Result<(), String> {
    let error = |message: &str| format!("{}: {message}", page.component);
    if page.url != visit.url
        || page.props.get("russet") != Some(&serde_json::json!({"base":visit.base,"version":1}))
    {
        return Err(error(
            "check inertia::configure and the reserved russet prop",
        ));
    }
    let m = &page.metadata;
    for (invalid, key) in [
        (!page.flash.is_empty(), "flash"),
        (
            page.clear_history || page.encrypt_history,
            "session history",
        ),
        (!m.deferred_props.is_empty(), "deferredProps"),
        (!m.rescued_props.is_empty(), "rescuedProps"),
        (!m.scroll_props.is_empty(), "scrollProps"),
        (!m.live_props.is_empty(), "liveProps"),
        (!m.once_props.is_empty(), "onceProps"),
        (
            !m.merge_props.is_empty()
                || !m.deep_merge_props.is_empty()
                || !m.prepend_props.is_empty()
                || !m.match_props_on.is_empty(),
            "mergeProps",
        ),
        (
            page.props
                .get("errors")
                .is_some_and(|v| !v.as_object().is_some_and(|m| m.is_empty())),
            "errors",
        ),
    ] {
        if invalid {
            return Err(error(&format!("remove {key} from the public page")));
        }
    }
    Ok(())
}

pub(crate) async fn render(
    site: &SiteUrl,
    target: &ExportTarget,
    limit: usize,
    request: impl Future<Output = std::result::Result<Rendered, RenderFailure>>,
) -> std::result::Result<Rendered, RenderFailure> {
    let visit = Visit {
        url: format!("{}{}", site.prefix(), target.canonical_path),
        base: format!("{}/", site.prefix()),
        page: RefCell::default(),
    };
    let (response, captured) = VISIT
        .scope(visit, async {
            let response = request.await;
            (response, VISIT.with(|v| v.page.take()))
        })
        .await;
    let page = captured.transpose().map_err(RenderFailure::Inertia)?;
    match (response?, page) {
        (Rendered::Page(html), Some(page)) => {
            if target.request_path == crate::export::NOT_FOUND_PAGE {
                return Err(RenderFailure::Inertia(
                    "use a plain HTML error page for /404.html".into(),
                ));
            }
            let (html, json) =
                document::prepare(&html, &page, limit).map_err(RenderFailure::Inertia)?;
            Ok(Rendered::Inertia {
                html,
                json,
                version: page.version,
            })
        }
        (Rendered::Page(html), None) => {
            document::ordinary(&html).map_err(RenderFailure::Inertia)?;
            Ok(Rendered::Page(html))
        }
        (_, Some(_)) => Err(RenderFailure::Inertia("expected an HTML page".into())),
        (other, None) => Ok(other),
    }
}
