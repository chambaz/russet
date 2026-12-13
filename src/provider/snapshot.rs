use crate::{ContentRepository, RussetConfig, dev};
use std::{
    future::Future,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

tokio::task_local! {
    /// The content snapshot of the build that is in progress.
    pub(super) static SNAPSHOT: ContentRepository;
}

/// Returns true while a build renders pages.
pub(crate) fn in_build() -> bool {
    SNAPSHOT.try_with(|_| ()).is_ok()
}

/// The content outside a build, read on first use.
///
/// In debug mode, the content is read again when a file of a collection changes.
#[derive(Default)]
pub(super) struct LiveContent {
    /// The fingerprint of the collection files, and the content that was read from them.
    cached: Mutex<Option<(u64, ContentRepository)>>,
}

impl LiveContent {
    pub(super) fn get(
        &self,
        base: &Path,
        config: &RussetConfig,
        watch: bool,
    ) -> crate::Result<ContentRepository> {
        let mut roots: Vec<PathBuf> = config
            .collections
            .iter()
            .map(|c| base.join(&c.directory))
            .collect();
        roots.push(base.join("data"));
        let stamp = match watch {
            true => dev::fingerprint(roots.iter().map(PathBuf::as_path), |_| false),
            false => 0,
        };
        let mut cached = self.cached.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((cached_stamp, content)) = cached.as_ref()
            && *cached_stamp == stamp
        {
            return Ok(content.clone());
        }
        let content = ContentRepository::discover(base, config, config.serve_drafts)?;
        *cached = Some((stamp, content.clone()));
        Ok(content)
    }
}

/// Runs `future` with `snapshot` as the repository that handlers receive.
pub(crate) async fn with_snapshot<T>(
    snapshot: ContentRepository,
    future: impl Future<Output = T>,
) -> T {
    SNAPSHOT.scope(snapshot, future).await
}
