use super::{in_build, seo::PageKind, templates::site_data};
use crate::{
    ContentEntry, ContentRepository, ExportSource, Feed, MarkdownCollection, RussetConfig,
    Taxonomy, paths::ensure_relative, site::SiteUrl,
};
use axum::http::header;
#[cfg(feature = "inertia")]
use laravel::inertia::{self, props};
use laravel::{prelude::*, view::Html};
use serde::Serialize;
use std::path::Path;

#[cfg(feature = "inertia")]
fn summary(page: &ContentEntry, collection: &MarkdownCollection) -> serde_json::Value {
    serde_json::json!({
        "title":page.title, "description":page.description, "date":page.date,
        "updated":page.updated, "permalink":page.permalink, "terms":page.terms,
        "tags":page.tags, "slug":page.slug, "reading_time":page.reading_time,
        "data":page.data.select(&collection.public_fields)
    })
}

#[cfg(feature = "inertia")]
fn component(name: &str, title: &str, path: &str, mut props: inertia::Props) -> inertia::Page {
    let root = laravel::config().app.url.trim_end_matches('/').to_owned();
    laravel::head::merge(
        laravel::head::Head::new()
            .title(title)
            .canonical_url(format!("{root}{path}")),
    );
    props.extend(props! { current => path.to_owned(), site => laravel::config().app.name.clone() });
    inertia::render(name, props)
}

/// A collection view that failed to render during a build. The provider copies it to the error
/// response, because the framework builds that response from the error alone.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{0}")]
pub(crate) struct ViewFailure(pub String);

/// Renders the view during a build, so that a template error reaches the build report.
fn render_view(template: laravel::view::View) -> laravel::Result<Response> {
    if !in_build() {
        return Ok(template.into_response());
    }
    let html = template
        .render()
        .map_err(|error| ViewFailure(format!("template {}: {error}", template.name())))?;
    Ok(html.into_response())
}

/// Only the build consumes this marker. Middleware can modify the response body
/// without losing the identity of the handler that produced it.
fn marked(response: impl laravel::http::IntoResponse, source: ExportSource) -> Response {
    let mut response = response.into_response();
    if in_build() {
        response.extensions_mut().insert(source);
    }
    response
}

pub(super) fn listing_response(
    collection: &MarkdownCollection,
    response: impl laravel::http::IntoResponse,
) -> Response {
    marked(
        response,
        ExportSource::CollectionIndex {
            collection: collection.name.clone(),
        },
    )
}

pub(super) fn taxonomy_response(
    collection: &MarkdownCollection,
    taxonomy: &Taxonomy,
    response: impl laravel::http::IntoResponse,
) -> Response {
    marked(
        response,
        ExportSource::Taxonomy {
            collection: collection.name.clone(),
            taxonomy: taxonomy.name.clone(),
        },
    )
}

fn find<'a>(
    collection: &MarkdownCollection,
    repository: &'a ContentRepository,
    slug: &str,
) -> laravel::Result<&'a ContentEntry> {
    repository
        .find(&collection.name, slug)
        .ok_or_else(|| laravel::abort(404))
}

pub(super) fn entry(
    collection: &MarkdownCollection,
    repository: &ContentRepository,
    slug: &str,
) -> laravel::Result<Response> {
    let page = find(collection, repository, slug)?;
    #[cfg(feature = "inertia")]
    if let Some(name) = &collection.entry_component
        && (!collection.selected_entries_only || &page.template == name)
    {
        let mut public = summary(page, collection);
        public["toc"] = serde_json::json!(page.toc);
        if let Some(description) = &page.description {
            laravel::head::merge(laravel::head::Head::new().description(description));
        }
        if page.draft {
            laravel::head::merge(laravel::head::Head::new().robots(laravel::head::Robots::NoIndex));
        }
        let content = inertia_content(page, repository)?;
        return Ok(marked(
            component(
                name,
                &page.title,
                &page.permalink,
                props! {
                    page => public, content => content, collection => collection.name.clone()
                },
            ),
            ExportSource::CollectionEntry {
                collection: collection.name.clone(),
                slug: page.slug.clone(),
            },
        ));
    }
    super::context::current(
        PageKind::Entry,
        &page.permalink,
        &page.title,
        page.description.as_deref(),
        Some(&collection.name),
        None,
    );
    let data =
        data! { page => page, collection => &collection.name, site => site_data(repository) };
    Ok(marked(
        render_view(
            view(&page.template, data).with_html("content", Html::raw(page.body_html.clone())),
        )?,
        ExportSource::CollectionEntry {
            collection: collection.name.clone(),
            slug: page.slug.clone(),
        },
    ))
}

/// Serves the entry at `path`, or the bundle file at `path`, such as `guides/install/map.png`.
pub(super) async fn path_entry(
    collection: &MarkdownCollection,
    repository: &ContentRepository,
    path: &str,
) -> laravel::Result<Response> {
    let path = path.trim_end_matches('/');
    if repository.find(&collection.name, path).is_some() {
        return entry(collection, repository, path);
    }
    let prefix = crate::links::decode(collection.path_prefix().trim_start_matches('/'));
    let (owner, file) = repository
        .bundle(&format!("{prefix}{path}"))
        .filter(|(owner, _)| owner.collection == collection.name)
        .ok_or_else(|| laravel::abort(404))?;
    serve_bundle(collection, &owner.slug, file).await
}

pub(super) async fn bundle_file(
    collection: &MarkdownCollection,
    repository: &ContentRepository,
    slug: &str,
    file: &str,
) -> laravel::Result<Response> {
    let path = find(collection, repository, slug)?
        .asset(file)
        .ok_or_else(|| laravel::abort(404))?;
    serve_bundle(collection, slug, path).await
}

async fn serve_bundle(
    collection: &MarkdownCollection,
    slug: &str,
    path: &Path,
) -> laravel::Result<Response> {
    let bytes = tokio::fs::read(path)
        .await
        .map_err(|e| crate::BuildError::file(path, e))?;
    let content_type = mime_guess::from_path(path).first_or_octet_stream();
    Ok(marked(
        ([(header::CONTENT_TYPE, content_type.to_string())], bytes),
        ExportSource::BundleFile {
            collection: collection.name.clone(),
            slug: slug.to_owned(),
        },
    ))
}

/// The position of a listing page, for links to the other pages.
#[derive(Serialize)]
struct Pagination {
    /// The number of this page, from 1.
    page: usize,
    pages: usize,
    per_page: Option<usize>,
    /// The number of entries on all pages.
    total: usize,
    previous: Option<String>,
    next: Option<String>,
}

/// Page `page` of `entries`, in pages of `per_page`, and its position. `page_path` returns the
/// URL path of a page. A page after the last is not found.
fn listing<'a>(
    entries: impl ExactSizeIterator<Item = &'a ContentEntry>,
    per_page: Option<usize>,
    page: usize,
    page_path: impl Fn(usize) -> String,
) -> laravel::Result<(Vec<&'a ContentEntry>, Pagination)> {
    let pages = per_page.map_or(1, |per_page| entries.len().div_ceil(per_page).max(1));
    if page == 0 || page > pages {
        return Err(laravel::abort(404));
    }
    let pagination = Pagination {
        page,
        pages,
        per_page,
        total: entries.len(),
        previous: (page > 1).then(|| page_path(page - 1)),
        next: (page < pages).then(|| page_path(page + 1)),
    };
    let posts = match per_page {
        Some(per_page) => entries.skip((page - 1) * per_page).take(per_page).collect(),
        None => entries.collect(),
    };
    Ok((posts, pagination))
}

pub(super) fn index(
    collection: &MarkdownCollection,
    repository: &ContentRepository,
    template: &str,
    page: usize,
) -> laravel::Result<Response> {
    let page_path = |page| collection.page_path(page).unwrap_or_default();
    let entries = repository.iter_collection(&collection.name);
    let (posts, pagination) = listing(entries, collection.per_page, page, page_path)?;
    let section = repository.section(&collection.name);
    #[cfg(feature = "inertia")]
    if let Some(name) = &collection.index_component {
        let default_title = collection.name.headline();
        let title = section
            .and_then(|s| s["title"].as_str())
            .unwrap_or(&default_title);
        let intro =
            serde_json::json!({"title":title,"description":section.map(|s| &s["description"])});
        let heading = if page == 1 {
            title.to_owned()
        } else {
            format!("{title} · Page {page}")
        };
        if let Some(description) = intro["description"].as_str() {
            laravel::head::merge(laravel::head::Head::new().description(description));
        }
        return Ok(listing_response(
            collection,
            component(
                name,
                &heading,
                &page_path(page),
                props! {
                    posts => posts.into_iter().map(|p| summary(p, collection)).collect::<Vec<_>>(), pagination => pagination,
                    section => intro, collection => collection.name.clone()
                },
            ),
        ));
    }
    super::context::current(
        PageKind::Collection,
        &page_path(page),
        section
            .and_then(|s| s["title"].as_str())
            .unwrap_or(&collection.name),
        section.and_then(|s| s["description"].as_str()),
        Some(&collection.name),
        Some(page),
    );
    laravel::view::share("section", section);
    Ok(listing_response(
        collection,
        render_view(view(
            template,
            data! { posts, pagination, collection => &collection.name, site => site_data(repository) },
        ))?,
    ))
}

/// The list of the terms of a taxonomy.
pub(super) fn taxonomy_list(
    collection: &MarkdownCollection,
    taxonomy: &Taxonomy,
    repository: &ContentRepository,
) -> laravel::Result<Response> {
    super::context::current(
        PageKind::Taxonomy,
        &taxonomy.path,
        &taxonomy.name,
        None,
        Some(&collection.name),
        None,
    );
    let terms = repository.terms(&collection.name, &taxonomy.name);
    #[cfg(feature = "inertia")]
    if taxonomy.inertia {
        return Ok(taxonomy_response(
            collection,
            taxonomy,
            component(
                &taxonomy.list_view,
                &taxonomy.name.headline(),
                &taxonomy.path,
                props! {
                    terms => serde_json::json!(terms), taxonomy => taxonomy.name.clone(), collection => collection.name.clone()
                },
            ),
        ));
    }
    Ok(taxonomy_response(
        collection,
        taxonomy,
        render_view(view(
            &taxonomy.list_view,
            data! {
                terms,
                taxonomy => &taxonomy.name,
                collection => &collection.name,
                site => site_data(repository),
            },
        ))?,
    ))
}

/// Page `page` of the entries with the term whose URL segment is `slug`.
pub(super) fn term_page(
    collection: &MarkdownCollection,
    taxonomy: &Taxonomy,
    repository: &ContentRepository,
    slug: &str,
    page: usize,
) -> laravel::Result<Response> {
    let term = repository
        .term(&collection.name, &taxonomy.name, slug)
        .ok_or_else(|| laravel::abort(404))?;
    let entries = repository.iter_term(&collection.name, &taxonomy.name, slug);
    let page_path = |page| taxonomy.term_path(slug, page);
    let (posts, pagination) = listing(entries, collection.per_page, page, page_path)?;
    super::context::current(
        PageKind::Term,
        &page_path(page),
        &term.name,
        None,
        Some(&collection.name),
        Some(page),
    );
    #[cfg(feature = "inertia")]
    if taxonomy.inertia {
        return Ok(taxonomy_response(
            collection,
            taxonomy,
            component(
                &taxonomy.term_view,
                &term.name,
                &page_path(page),
                props! {
                    term => serde_json::json!(term), posts => posts.into_iter().map(|p| summary(p, collection)).collect::<Vec<_>>(),
                    pagination => pagination, taxonomy => taxonomy.name.clone(), collection => collection.name.clone()
                },
            ),
        ));
    }
    Ok(taxonomy_response(
        collection,
        taxonomy,
        render_view(view(
            &taxonomy.term_view,
            data! {
                term,
                posts,
                pagination,
                taxonomy => &taxonomy.name,
                collection => &collection.name,
                site => site_data(repository),
            },
        ))?,
    ))
}

#[cfg(feature = "inertia")]
fn inertia_content(page: &ContentEntry, repository: &ContentRepository) -> crate::Result<String> {
    if !in_build() {
        return Ok(page.body_html.clone());
    }
    let config = laravel::config();
    let site = SiteUrl::parse(&config.app.url)?;
    let files = file_resolver(&config, repository);
    let (html, _) =
        crate::links::Linker::new(&site, &files).rewrite(&page.permalink, &page.body_html)?;
    Ok(html)
}

// Live requests, path providers and build tasks can render routes without a file plan.
fn file_resolver<'a>(
    config: &'a laravel::config::Config,
    repository: &'a ContentRepository,
) -> impl Fn(&str) -> bool + 'a {
    let base = &config.app.base_path;
    let assets = &config.section::<RussetConfig>().assets;
    move |path: &str| {
        if let Some(found) = crate::build::planned_file(path) {
            return found;
        }
        ensure_relative(Path::new(path)).is_ok()
            && (assets.iter().any(|dir| base.join(dir).join(path).is_file())
                || repository.bundle(path).is_some())
    }
}

pub(super) fn feed_response(
    feed: &Feed,
    collection: &MarkdownCollection,
    repository: &ContentRepository,
) -> laravel::Result<Response> {
    let config = laravel::config();
    let site = SiteUrl::parse(&config.app.url)?;
    let is_file = file_resolver(&config, repository);
    let xml = feed.render(&site, &config.app.name, collection, repository, &is_file)?;
    Ok(marked(
        ([(header::CONTENT_TYPE, feed.content_type())], xml),
        ExportSource::Feed {
            collection: collection.name.clone(),
        },
    ))
}

#[cfg(all(test, feature = "inertia"))]
#[tokio::test]
async fn inertia_markdown_resolves_files_before_the_render_plan_exists() {
    use std::fs;
    let dir = tempfile::tempdir().unwrap();
    let post = dir.path().join("content/blog/one");
    fs::create_dir_all(&post).unwrap();
    fs::create_dir(dir.path().join("public")).unwrap();
    fs::write(dir.path().join("public/CREDITS"), "Credits").unwrap();
    fs::write(post.join("LIST"), "List").unwrap();
    fs::write(
        post.join("index.md"),
        "---\ntitle: One\n---\n[List](LIST) [Credits](/CREDITS)",
    )
    .unwrap();
    let app = laravel::Application::configure()
        .for_testing(dir.path())
        .with_env("APP_URL", "https://example.org/demo")
        .with_providers(|p| {
            p.add(crate::RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>()
                .inertia(true)
                .collection(MarkdownCollection::new("blog").inertia("Post"));
        })
        .create();
    let repo = ContentRepository::discover(dir.path(), app.config().section(), false).unwrap();
    app.scope(async || {
        super::with_snapshot(repo.clone(), async {
            let html = inertia_content(repo.find("blog", "one").unwrap(), &repo).unwrap();
            assert!(html.contains(r#"href="/demo/blog/one/LIST""#));
            assert!(html.contains(r#"href="/demo/CREDITS""#));
        })
        .await
    })
    .await;
}
