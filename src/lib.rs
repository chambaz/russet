//! Publish selected Laravel Rust routes and Markdown collections as static HTML.
//!
//! Register [`RussetServiceProvider`], select routes and collections in
//! [`RussetConfig`], then run the `russet:build` command. Each page is rendered through the
//! application router, so handlers, middleware and views behave as they do on a server.
#![warn(missing_docs)]
mod build;
mod config;
mod console;
mod content;
mod dev;
mod error;
mod export;
mod feed;
#[cfg(feature = "inertia")]
pub mod inertia;
mod links;
mod paths;
mod plan;
mod provider;
mod publish;
mod revalidation;
pub use revalidation::RevalidationPlan;
mod search;
mod site;
mod suggest;
pub use search::{Search, SearchDocument, SearchProvider};
mod taxonomy;

pub use build::{
    BrokenLink, BuildContext, BuildOptions, BuildReport, BuildService, BuildStage, BuildTask,
    BuildTimings, InlineReason, PageWriterMode, PageWriterReport,
};
pub use config::{MarkdownCollection, RussetConfig};
pub use content::{ContentEntry, ContentRepository, Heading, Metadata};
pub use error::{BuildError, RenderFailure, Result};
pub use feed::Feed;
pub use plan::{ExportSource, ExportTarget, RouteProvider};
pub use provider::{RussetServiceProvider, Seo};
pub use taxonomy::{Taxonomy, Term, TermLink};
