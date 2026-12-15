use super::handlers::*;
use crate::{ContentRepository, MarkdownCollection, Taxonomy};
use laravel::{container::Inject, prelude::*};
use std::sync::Arc;

/// Registers the entry, listing and taxonomy routes of a collection.
///
/// `has_root` is true if a `{path}` collection has an `index.md` at its root. Then the collection
/// also serves the URL that it starts at, such as `/docs/`. A new root `index.md` needs a restart.
pub(super) fn register_collection(
    route: &mut laravel::routing::Router,
    collection: Arc<MarkdownCollection>,
    has_root: bool,
) {
    if collection.uses_path() {
        // `{path}` has slashes, so one wildcard route serves the entries and their bundle files.
        let prefix = collection.path_prefix();
        if has_root {
            let entries = Arc::clone(&collection);
            route.get(prefix, move |repository: Inject<ContentRepository>| {
                let collection = Arc::clone(&entries);
                async move { path_entry(&collection, &repository, "").await }
            });
        }
        let entries = Arc::clone(&collection);
        route.get(
            &format!("{prefix}{{*path}}"),
            move |Params(path): Params<String>, repository: Inject<ContentRepository>| {
                let collection = Arc::clone(&entries);
                async move { path_entry(&collection, &repository, &path).await }
            },
        );
    } else {
        let entries = Arc::clone(&collection);
        route.get(
            &collection.permalink,
            move |Params(slug): Params<String>, repository: Inject<ContentRepository>| {
                let collection = Arc::clone(&entries);
                async move { entry(&collection, &repository, &slug) }
            },
        );
    }
    if let Some((path, template)) = collection.index.clone() {
        let listing = Arc::clone(&collection);
        let first = template.clone();
        route.get(&path, move |repository: Inject<ContentRepository>| {
            let collection = Arc::clone(&listing);
            let template = first.clone();
            async move { index(&collection, &repository, &template, 1) }
        });
        if collection.per_page.is_some() {
            let listing = Arc::clone(&collection);
            route.get(
                &format!("{}/page/{{page}}", path.trim_end_matches('/')),
                move |Params(page): Params<usize>, repository: Inject<ContentRepository>| {
                    let collection = Arc::clone(&listing);
                    let template = template.clone();
                    async move {
                        // Page 1 is the index itself.
                        match page {
                            1 => {
                                let path = collection.page_path(1).unwrap_or_default();
                                Ok(listing_response(
                                    &collection,
                                    Redirect::to(path).permanent(),
                                ))
                            }
                            page => index(&collection, &repository, &template, page),
                        }
                    }
                },
            );
        }
    }
    for taxonomy in collection.taxonomies.clone() {
        register_taxonomy(route, Arc::clone(&collection), Arc::new(taxonomy));
    }
}

/// Dedicated downloads and feeds do not need web middleware. A `{path}` wildcard
/// must still dispatch both pages and bundle files through the same route.
pub(super) fn register_resources(
    route: &mut laravel::routing::Router,
    collection: Arc<MarkdownCollection>,
) {
    if !collection.uses_path() && collection.has_entry_directories() {
        let files = Arc::clone(&collection);
        route.get(
            &format!("{}{{*file}}", collection.permalink),
            move |Params((slug, file)): Params<(String, String)>,
                  repository: Inject<ContentRepository>| {
                let collection = Arc::clone(&files);
                async move { bundle_file(&collection, &repository, &slug, &file).await }
            },
        );
    }
    for feed in collection.feeds.clone() {
        let feed = Arc::new(feed);
        let collection = Arc::clone(&collection);
        route.get(
            &feed.path.clone(),
            move |repository: Inject<ContentRepository>| {
                let collection = Arc::clone(&collection);
                let feed = Arc::clone(&feed);
                async move { feed_response(&feed, &collection, &repository) }
            },
        );
    }
}

/// Registers the list of terms of a taxonomy, and the pages of each term.
fn register_taxonomy(
    route: &mut laravel::routing::Router,
    collection: Arc<MarkdownCollection>,
    taxonomy: Arc<Taxonomy>,
) {
    let (list, list_taxonomy) = (Arc::clone(&collection), Arc::clone(&taxonomy));
    route.get(
        &taxonomy.path,
        move |repository: Inject<ContentRepository>| {
            let (collection, taxonomy) = (Arc::clone(&list), Arc::clone(&list_taxonomy));
            async move { taxonomy_list(&collection, &taxonomy, &repository) }
        },
    );
    let (term, term_taxonomy) = (Arc::clone(&collection), Arc::clone(&taxonomy));
    route.get(
        &format!("{}{{term}}", taxonomy.path),
        move |Params(slug): Params<String>, repository: Inject<ContentRepository>| {
            let (collection, taxonomy) = (Arc::clone(&term), Arc::clone(&term_taxonomy));
            async move { term_page(&collection, &taxonomy, &repository, &slug, 1) }
        },
    );
    if collection.per_page.is_some() {
        route.get(
            &format!("{}{{term}}/page/{{page}}", taxonomy.path),
            move |Params((slug, page)): Params<(String, usize)>,
                  repository: Inject<ContentRepository>| {
                let (collection, taxonomy) = (Arc::clone(&collection), Arc::clone(&taxonomy));
                async move {
                    // Page 1 is the term page itself.
                    match page {
                        1 => {
                            let path = taxonomy.term_path(&slug, 1);
                            Ok(taxonomy_response(
                                &collection,
                                &taxonomy,
                                Redirect::to(path).permanent(),
                            ))
                        }
                        page => term_page(&collection, &taxonomy, &repository, &slug, page),
                    }
                }
            },
        );
    }
}
