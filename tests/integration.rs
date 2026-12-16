use common::*;
use laravel::{Application, prelude::*, testing::MakesHttpRequests, view::Html};
use russet::{
    BuildError, BuildOptions, BuildService, ContentRepository, Feed, MarkdownCollection,
    RussetConfig, RussetServiceProvider, Taxonomy,
};
use std::{fs, path::Path};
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
#[path = "integration/models.rs"]
mod models;
#[path = "integration/publishing.rs"]
mod publishing;
#[path = "integration/routing.rs"]
mod routing;
#[path = "integration/taxonomies.rs"]
mod taxonomies;
