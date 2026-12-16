use super::handlers::*;
use crate::{ContentRepository, MarkdownCollection};
use laravel::{container::Inject, prelude::*, routing::Router};
use std::sync::Arc;

type Repository = Inject<ContentRepository>;

/// A root `index.md` adds a route for the prefix itself at boot.
pub(super) fn register_collection(
    route: &mut Router,
    collection: Arc<MarkdownCollection>,
    has_root: bool,
) {
    let entries = collection.clone();
    if collection.uses_path() {
        // One wildcard dispatches both entries and bundle files.
        let prefix = collection.path_prefix();
        if has_root {
            let root = collection.clone();
            route.get(prefix, move |repo: Repository| async move {
                path_entry(&root, &repo, "").await
            });
        }
        route.get(
            &format!("{prefix}{{*path}}"),
            move |Params(path): Params<String>, repo: Repository| async move {
                path_entry(&entries, &repo, &path).await
            },
        );
    } else {
        route.get(
            &collection.permalink,
            move |Params(slug): Params<String>, repo: Repository| async move {
                entry(&entries, &repo, find(&entries, &repo, &slug)?)
            },
        );
    }
    if let Some((path, _)) = &collection.index {
        let first = collection.clone();
        route.get(path, move |repo: Repository| async move {
            index(&first, &repo, None)
        });
        if collection.per_page.is_some() {
            let pages = collection.clone();
            route.get(
                &format!("{}/page/{{page}}", path.trim_end_matches('/')),
                move |Params(page): Params<usize>, repo: Repository| async move {
                    index(&pages, &repo, Some(page))
                },
            );
        }
    }
    for (i, taxonomy) in collection.taxonomies.iter().enumerate() {
        let list = collection.clone();
        route.get(&taxonomy.path, move |repo: Repository| async move {
            taxonomy_list(&list, &list.taxonomies[i], &repo)
        });
        let first = collection.clone();
        let term = format!("{}{{term}}", taxonomy.path);
        route.get(
            &term,
            move |Params(slug): Params<String>, repo: Repository| async move {
                term_page(&first, &first.taxonomies[i], &repo, &slug, None)
            },
        );
        if collection.per_page.is_some() {
            let pages = collection.clone();
            route.get(
                &format!("{term}/page/{{page}}"),
                move |Params((slug, page)): Params<(String, usize)>, repo: Repository| async move {
                    term_page(&pages, &pages.taxonomies[i], &repo, &slug, Some(page))
                },
            );
        }
    }
}

/// Dedicated downloads and feeds bypass web middleware.
pub(super) fn register_resources(route: &mut Router, collection: Arc<MarkdownCollection>) {
    if !collection.uses_path() && collection.has_entry_directories() {
        let files = collection.clone();
        route.get(
            &format!("{}{{*file}}", collection.permalink),
            move |Params((slug, file)): Params<(String, String)>, repo: Repository| async move {
                bundle_file(&files, &repo, &slug, &file).await
            },
        );
    }
    for (i, feed) in collection.feeds.iter().enumerate() {
        let owner = collection.clone();
        route.get(&feed.path, move |repo: Repository| async move {
            feed_response(&owner.feeds[i], &owner, &repo)
        });
    }
}
