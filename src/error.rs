use axum::http::StatusCode;
use std::{io, path::PathBuf, time::Duration};

/// The result type of every Russet operation.
pub type Result<T> = std::result::Result<T, BuildError>;

/// An error that stops a build, a check or a preview.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BuildError {
    /// The static site configuration or `APP_URL` is not valid.
    #[error("invalid configuration: {0}")]
    Config(String),
    /// A command received an invalid argument.
    #[error("{0}")]
    InvalidArgument(String),
    /// A URL path or an output path is not safe to export.
    #[error("invalid export path: {0}")]
    InvalidPath(String),
    /// A content file could not be read, parsed or validated.
    #[error("{}: {message}", path.display())]
    Content {
        /// The content file.
        path: PathBuf,
        /// What is wrong with the file.
        message: String,
    },
    /// Two sources write the same output file, or a file and a directory share a name.
    #[error(
        "output collision: {} ({origin}) with {} ({existing_origin})",
        path.display(),
        existing_path.display()
    )]
    Collision {
        /// The output file of the second source.
        path: PathBuf,
        /// The second source.
        origin: String,
        /// The output file of the first source.
        existing_path: PathBuf,
        /// The first source.
        existing_origin: String,
    },
    /// A route did not return a page that can be published.
    #[error(
        "failed to render {path}{}: {reason}",
        linked_from.as_ref().map(|page| format!(" (linked from {page})")).unwrap_or_default()
    )]
    Render {
        /// The URL path that was requested.
        path: String,
        /// The page whose link a crawl followed to find this path.
        linked_from: Option<String>,
        /// Why the response cannot be published.
        reason: RenderFailure,
    },
    /// A symbolic link was found where only regular files and directories are allowed.
    #[error("symlink not allowed: {}", .0.display())]
    Symlink(PathBuf),
    /// An asset directory contains a hidden file.
    #[error("hidden asset not allowed: {}", .0.display())]
    HiddenAsset(PathBuf),
    /// Another build holds the lock for the same output directory.
    #[error("another build is running for {}", .0.display())]
    Locked(PathBuf),
    /// The output directory has content that Russet did not generate.
    #[error("refusing to replace unmanaged output directory {}", .0.display())]
    UnmanagedOutput(PathBuf),
    /// Pages link to paths that are not in the output, and the configuration does not allow it.
    #[error("{}", describe_links(.0))]
    BrokenLinks(Vec<crate::BrokenLink>),
    /// A chain of generated redirects returns to a page it already visited.
    #[error("redirect cycle at {0}")]
    RedirectCycle(String),
    /// A registered build task failed.
    #[error("build task {name} failed: {error}")]
    Task {
        /// The name of the task.
        name: String,
        /// The error of the task.
        #[source]
        error: Box<BuildError>,
    },
    /// The next discovered page exceeds a configured crawl limit.
    #[error("crawl limit {limit} exceeded at {path} (linked from {from})")]
    CrawlLimit {
        /// The limit and its value, such as `max_crawl_pages=10000`.
        limit: String,
        /// The URL path that exceeds the limit.
        path: String,
        /// The page that links to the path.
        from: String,
    },
    /// A task removed a file required by the export plan.
    #[error("build task removed the output of {0}")]
    MissingOutput(String),
    /// The new output could not replace the previous output.
    #[error("publication failed: {0}")]
    Publish(String),
    /// The application failed to boot.
    #[error("application error: {0}")]
    Application(String),
    /// A file operation failed.
    #[error("{}: {error}", path.display())]
    File {
        /// The file or directory.
        path: PathBuf,
        /// The error of the operation.
        #[source]
        error: io::Error,
    },
    /// An input or output error without a path.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// An error from a route provider or a build task.
    #[error("{0}")]
    Other(String),
}

impl From<laravel::Error> for BuildError {
    fn from(error: laravel::Error) -> Self {
        Self::Application(error.to_string())
    }
}

impl BuildError {
    /// Creates an error from a message, for use in route providers and build tasks.
    pub fn other(message: impl Into<String>) -> Self {
        Self::Other(message.into())
    }

    pub(crate) fn config(message: impl Into<String>) -> Self {
        Self::Config(message.into())
    }

    pub(crate) fn content(path: impl Into<PathBuf>, message: impl ToString) -> Self {
        Self::Content {
            path: path.into(),
            message: message.to_string(),
        }
    }

    pub(crate) fn file(path: impl Into<PathBuf>, error: io::Error) -> Self {
        Self::File {
            path: path.into(),
            error,
        }
    }
}

/// The reason a route could not be published.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum RenderFailure {
    /// An Inertia response cannot be published as a static page.
    #[cfg(feature = "inertia")]
    #[error("Inertia: {0}")]
    Inertia(String),
    /// The view failed to render.
    #[error("{0}")]
    Template(String),
    /// The path does not make a valid request URL.
    #[error("invalid URL: {0}")]
    InvalidUrl(String),
    /// The router served a different handler at a managed URL.
    #[error("expected {expected}, but another handler rendered this URL ({actual})")]
    UnexpectedSource {
        /// The source that the export plan expects, such as a Markdown file.
        expected: String,
        /// The handler that rendered the URL.
        actual: String,
    },
    /// The status is not `200 OK`, and the response is not a redirect.
    #[error("HTTP {0}, expected 200 OK")]
    Status(StatusCode),
    /// A page has a content type other than `text/html`.
    #[error("expected text/html, received {}", if .0.is_empty() { "no content type" } else { .0 })]
    ContentType(String),
    /// The response took longer than the configured timeout.
    #[error("request timeout after {0:?}")]
    Timeout(Duration),
    /// The body could not be read, or is larger than the configured limit.
    #[error("response body: {0}")]
    Body(String),
    /// The body of a page is not UTF-8.
    #[error("response is not valid UTF-8")]
    InvalidUtf8,
}

fn describe_links(links: &[crate::BrokenLink]) -> String {
    match links.first() {
        Some(first) => format!(
            "{} broken link{} ({} on {})",
            links.len(),
            if links.len() == 1 { "" } else { "s" },
            first.path,
            first.linked_from
        ),
        None => "0 broken links".to_owned(),
    }
}
