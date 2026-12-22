use common::*;
use laravel::{Application, prelude::*, testing::MakesHttpRequests, view::Html};
use russet::{
    BuildError, BuildOptions, BuildService, ContentRepository, Feed, MarkdownCollection,
    RussetConfig, RussetServiceProvider, Taxonomy,
};
use std::{fs, path::Path};
use support::*;

#[path = "integration/aliases.rs"]
mod aliases;
#[path = "integration/collections.rs"]
mod collections;
#[path = "integration/common.rs"]
mod common;
#[path = "integration/development.rs"]
mod development;
#[path = "integration/extensions.rs"]
mod extensions;
#[path = "integration/feeds.rs"]
mod feeds;
#[path = "integration/links.rs"]
mod links;
#[path = "integration/navigation.rs"]
mod navigation;
#[path = "integration/publishing.rs"]
mod publishing;
#[cfg(target_os = "linux")]
#[path = "integration/revalidation.rs"]
mod revalidation;
#[path = "integration/routing.rs"]
mod routing;
#[path = "integration/source_links.rs"]
mod source_links;
mod support;
#[path = "integration/taxonomies.rs"]
mod taxonomies;
