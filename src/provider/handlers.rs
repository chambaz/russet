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
fn summaries(posts: Vec<&ContentEntry>, collection: &MarkdownCollection) -> Vec<serde_json::Value> {
    posts
        .into_iter()
        .map(|post| summary(post, collection))
        .collect()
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
impl ExportSource {
    fn mark(self, response: impl laravel::http::IntoResponse) -> Response {
        let mut response = response.into_response();
        if in_build() {
            response.extensions_mut().insert(self);
        }
        response
    }
}

pub(super) fn find<'a>(
    collection: &MarkdownCollection,
    repository: &'a ContentRepository,
    slug: &str,
) -> laravel::Result<&'a ContentEntry> {
    repository
        .find(&collection.name, slug)
        .ok_or_else(|| laravel::abort(404))
}

/// Keep adjacent links shallow and independent of private front matter.
#[derive(Serialize)]
struct Neighbor<'a> {
    title: &'a str,
    slug: &'a str,
    permalink: &'a str,
}

impl<'a> From<&'a ContentEntry> for Neighbor<'a> {
    fn from(entry: &'a ContentEntry) -> Self {
        Self {
            title: &entry.title,
            slug: &entry.slug,
            permalink: &entry.permalink,
        }
    }
}

#[derive(Serialize)]
struct EntryPage<'a> {
    #[serde(flatten)]
    entry: &'a ContentEntry,
    previous: Option<Neighbor<'a>>,
    next: Option<Neighbor<'a>>,
}

pub(super) fn entry(
    collection: &MarkdownCollection,
    repository: &ContentRepository,
    page: &ContentEntry,
) -> laravel::Result<Response> {
    let previous = repository.previous(page).map(Neighbor::from);
    let next = repository.next(page).map(Neighbor::from);
    #[cfg(feature = "inertia")]
    if let Some(name) = &collection.entry_component
        && (!collection.selected_entries_only || &page.template == name)
    {
        let mut public = summary(page, collection);
        public["toc"] = serde_json::json!(page.toc);
        public["previous"] = serde_json::json!(previous);
        public["next"] = serde_json::json!(next);
        if let Some(description) = &page.description {
            laravel::head::merge(laravel::head::Head::new().description(description));
        }
        if page.draft {
            laravel::head::merge(laravel::head::Head::new().robots(laravel::head::Robots::NoIndex));
        }
        let content = inertia_content(page, repository)?;
        return Ok(page.source().mark(component(
            name,
            &page.title,
            &page.permalink,
            props! {
                page => public, content => content, collection => collection.name.clone()
            },
        )));
    }
    super::context::current(
        PageKind::Entry,
        &page.permalink,
        &page.title,
        page.description.as_deref(),
        Some(&collection.name),
        None,
    );
    let entry = EntryPage {
        entry: page,
        previous,
        next,
    };
    let data =
        data! { page => entry, collection => &collection.name, site => site_data(repository) };
    Ok(page.source().mark(render_view(
        view(&page.template, data).with_html("content", Html::raw(page.body_html.clone())),
    )?))
}

/// Serves the entry at `path`, or the bundle file at `path`, such as `guides/install/map.png`.
pub(super) async fn path_entry(
    collection: &MarkdownCollection,
    repository: &ContentRepository,
    path: &str,
) -> laravel::Result<Response> {
    let path = path.trim_end_matches('/');
    if let Some(page) = repository.find(&collection.name, path) {
        return entry(collection, repository, page);
    }
    let prefix = crate::links::decode(collection.path_prefix().trim_start_matches('/'));
    let (owner, file) = repository
        .bundle(&format!("{prefix}{path}"))
        .filter(|(owner, _)| owner.collection == collection.name)
        .ok_or_else(|| laravel::abort(404))?;
    serve_bundle(owner, file).await
}

pub(super) async fn bundle_file(
    collection: &MarkdownCollection,
    repository: &ContentRepository,
    slug: &str,
    file: &str,
) -> laravel::Result<Response> {
    let owner = find(collection, repository, slug)?;
    let path = owner.asset(file).ok_or_else(|| laravel::abort(404))?;
    serve_bundle(owner, path).await
}

async fn serve_bundle(owner: &ContentEntry, path: &Path) -> laravel::Result<Response> {
    let bytes = tokio::fs::read(path)
        .await
        .map_err(|e| crate::BuildError::file(path, e))?;
    let content_type = mime_guess::from_path(path).first_or_octet_stream();
    Ok(owner
        .bundle_source()
        .mark(([(header::CONTENT_TYPE, content_type.to_string())], bytes)))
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

/// Slice a listing using the same page count and URLs as the export plan.
fn listing<'a>(
    collection: &MarkdownCollection,
    entries: impl ExactSizeIterator<Item = &'a ContentEntry>,
    first: &str,
    page: usize,
) -> laravel::Result<(Vec<&'a ContentEntry>, Pagination)> {
    let pages = collection.page_count(entries.len());
    if page == 0 || page > pages {
        return Err(laravel::abort(404));
    }
    let pagination = Pagination {
        page,
        pages,
        per_page: collection.per_page,
        total: entries.len(),
        previous: (page > 1).then(|| crate::config::listing_path(first, page - 1)),
        next: (page < pages).then(|| crate::config::listing_path(first, page + 1)),
    };
    let size = collection.per_page.unwrap_or(entries.len());
    let posts = entries.skip((page - 1) * size).take(size).collect();
    Ok((posts, pagination))
}

pub(super) fn index(
    collection: &MarkdownCollection,
    repository: &ContentRepository,
    numbered: Option<usize>,
) -> laravel::Result<Response> {
    let (first, template) = collection
        .index
        .as_ref()
        .ok_or_else(|| laravel::abort(404))?;
    let source = collection.index_source();
    if numbered == Some(1) {
        return Ok(source.mark(Redirect::to(first.clone()).permanent()));
    }
    let page = numbered.unwrap_or(1);
    let entries = repository.iter_collection(&collection.name);
    let (posts, pagination) = listing(collection, entries, first, page)?;
    let path = crate::config::listing_path(first, page);
    let section = repository.section(&collection.name);
    let title = section.and_then(|s| s["title"].as_str());
    let description = section.and_then(|s| s["description"].as_str());
    #[cfg(feature = "inertia")]
    if let Some(name) = &collection.index_component {
        let default_title = collection.name.headline();
        let title = title.unwrap_or(&default_title);
        let intro = serde_json::json!({"title":title,"description":description});
        let heading = if page == 1 {
            title.to_owned()
        } else {
            format!("{title} · Page {page}")
        };
        if let Some(description) = description {
            laravel::head::merge(laravel::head::Head::new().description(description));
        }
        let page = component(
            name,
            &heading,
            &path,
            props! {
                posts => summaries(posts, collection), pagination => pagination,
                section => intro, collection => collection.name.clone()
            },
        );
        return Ok(source.mark(page));
    }
    super::context::current(
        PageKind::Collection,
        &path,
        title.unwrap_or(&collection.name),
        description,
        Some(&collection.name),
        Some(page),
    );
    laravel::view::share("section", section);
    Ok(source.mark(render_view(view(
        template,
        data! { posts, pagination, collection => &collection.name, site => site_data(repository) },
    ))?))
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
    let source = collection.taxonomy_source(taxonomy);
    let terms = repository.terms(&collection.name, &taxonomy.name);
    #[cfg(feature = "inertia")]
    if taxonomy.inertia {
        let page = component(
            &taxonomy.list_view,
            &taxonomy.name.headline(),
            &taxonomy.path,
            props! {
                terms => serde_json::json!(terms), taxonomy => taxonomy.name.clone(),
                collection => collection.name.clone()
            },
        );
        return Ok(source.mark(page));
    }
    Ok(source.mark(render_view(view(
        &taxonomy.list_view,
        data! {
            terms,
            taxonomy => &taxonomy.name,
            collection => &collection.name,
            site => site_data(repository),
        },
    ))?))
}

/// Page `page` of the entries with the term whose URL segment is `slug`.
pub(super) fn term_page(
    collection: &MarkdownCollection,
    taxonomy: &Taxonomy,
    repository: &ContentRepository,
    slug: &str,
    numbered: Option<usize>,
) -> laravel::Result<Response> {
    let source = collection.taxonomy_source(taxonomy);
    if numbered == Some(1) {
        return Ok(source.mark(Redirect::to(taxonomy.term_path(slug)).permanent()));
    }
    let page = numbered.unwrap_or(1);
    let (term, entries) = repository
        .term(&collection.name, &taxonomy.name, slug)
        .ok_or_else(|| laravel::abort(404))?;
    let (posts, pagination) = listing(collection, entries, &term.permalink, page)?;
    let path = crate::config::listing_path(&term.permalink, page);
    super::context::current(
        PageKind::Term,
        &path,
        &term.name,
        None,
        Some(&collection.name),
        Some(page),
    );
    #[cfg(feature = "inertia")]
    if taxonomy.inertia {
        let page = component(
            &taxonomy.term_view,
            &term.name,
            &path,
            props! {
                term => serde_json::json!(term), posts => summaries(posts, collection),
                pagination => pagination, taxonomy => taxonomy.name.clone(),
                collection => collection.name.clone()
            },
        );
        return Ok(source.mark(page));
    }
    Ok(source.mark(render_view(view(
        &taxonomy.term_view,
        data! {
            term,
            posts,
            pagination,
            taxonomy => &taxonomy.name,
            collection => &collection.name,
            site => site_data(repository),
        },
    ))?))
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
    Ok(ExportSource::Feed {
        collection: collection.name.clone(),
    }
    .mark(([(header::CONTENT_TYPE, feed.content_type())], xml)))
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
