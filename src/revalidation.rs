//! Experimental on-demand in-process snapshot cache for live Laravel routes.
//!
//! This deliberately does **not** modify Russet's immutable static export.
//! Use it around explicitly public, deterministic routes while a full
//! deployment/edge-aware regeneration system is being designed.
use std::{
    collections::HashMap,
    future::Future,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::Mutex as AsyncMutex;

/// Immutable, internally consistent bytes of a rendered public page.
///
/// If the page uses static Inertia, cache HTML and navigation JSON together.
/// Never cache private or user-specific page data.
#[derive(Debug, Clone)]
pub struct PageSnapshot {
    /// Complete public HTML response bytes. Never include per-user data.
    pub html: Vec<u8>,
    /// Matching, public Inertia navigation JSON, if the page uses Inertia.
    pub inertia_json: Option<Vec<u8>>,
}

/// Single-process cache of successful page renders, with per-route deduplication.
///
/// This is a building block for live routes, **not** persistent ISR. It does
/// not coordinate multiple app instances, CDN caches or static artifacts.
#[derive(Default)]
pub struct RevalidationCache {
    entries: Mutex<HashMap<String, Entry>>,
    locks: Mutex<HashMap<String, Arc<AsyncMutex<()>>>>,
}

struct Entry {
    snapshot: Arc<PageSnapshot>,
    expires_at: Instant,
}

impl RevalidationCache {
    /// Create an empty in-memory cache for a bounded set of public routes.
    pub fn new() -> Self {
        Self::default()
    }

    /// Return a fresh snapshot or render it once per path.
    ///
    /// Failed renders leave the previous snapshot intact; errors are returned
    /// instead of silently serving stale content. The caller must ensure that
    /// different variants (locale, tenant, authentication state) never share
    /// a key. Do not use this for private or personalized responses.
    pub async fn get_or_render<E, F, Fut>(
        &self,
        key: &str,
        ttl: Duration,
        render: F,
    ) -> Result<Arc<PageSnapshot>, E>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<PageSnapshot, E>>,
    {
        if let Some(snapshot) = self.fresh(key) {
            return Ok(snapshot);
        }
        // A separate async lock per route means unrelated pages can rebuild
        // concurrently, while a burst of requests cannot stampede one route.
        let lock = {
            let mut locks = self.locks.lock().unwrap_or_else(|e| e.into_inner());
            locks
                .entry(key.to_owned())
                .or_insert_with(|| Arc::new(AsyncMutex::new(())))
                .clone()
        };
        let _guard = lock.lock().await;
        if let Some(snapshot) = self.fresh(key) {
            return Ok(snapshot);
        }
        let snapshot = Arc::new(render().await?);
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(
                key.to_owned(),
                Entry {
                    snapshot: snapshot.clone(),
                    expires_at: Instant::now() + ttl,
                },
            );
        Ok(snapshot)
    }

    /// Invalidate a public route so its next request regenerates it.
    ///
    /// Invalidation is process-local. A deploy spanning multiple instances
    /// must use a shared cache and distributed invalidation mechanism.
    pub async fn invalidate(&self, key: &str) -> bool {
        let lock = {
            let mut locks = self.locks.lock().unwrap_or_else(|e| e.into_inner());
            locks
                .entry(key.to_owned())
                .or_insert_with(|| Arc::new(AsyncMutex::new(())))
                .clone()
        };
        // Wait for an in-flight regeneration before invalidating so it cannot
        // reinsert an obsolete snapshot after this method returns.
        let _guard = lock.lock().await;
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(key)
            .is_some()
    }

    /// Remove every cached response, for example after a configuration change.
    pub fn clear(&self) {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    fn fresh(&self, key: &str) -> Option<Arc<PageSnapshot>> {
        let entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        entries
            .get(key)
            .filter(|entry| Instant::now() < entry.expires_at)
            .map(|entry| entry.snapshot.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn page(name: &str) -> PageSnapshot {
        PageSnapshot {
            html: name.as_bytes().to_vec(),
            inertia_json: Some(format!("{{\"page\":\"{name}\"}}").into_bytes()),
        }
    }

    #[tokio::test]
    async fn caches_matching_html_and_json_and_expires() {
        let cache = RevalidationCache::new();
        let mut renders = 0;
        let first = cache
            .get_or_render("/article/", Duration::from_millis(20), || async {
                renders += 1;
                Ok::<_, ()>(page("one"))
            })
            .await
            .unwrap();
        let second = cache
            .get_or_render::<(), _, _>("/article/", Duration::from_secs(30), || async {
                panic!("still fresh")
            })
            .await
            .unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(renders, 1);
        tokio::time::sleep(Duration::from_millis(30)).await;
        let third = cache
            .get_or_render("/article/", Duration::from_secs(30), || async {
                Ok::<_, ()>(page("three"))
            })
            .await
            .unwrap();
        assert_eq!(third.html, b"three");
        assert_eq!(
            third.inertia_json.as_deref(),
            Some(&b"{\"page\":\"three\"}"[..])
        );
    }

    #[tokio::test]
    async fn invalidation_is_scoped_to_one_route() {
        let cache = RevalidationCache::new();
        for key in ["/a/", "/b/"] {
            cache
                .get_or_render(key, Duration::from_secs(60), || async {
                    Ok::<_, ()>(page(key))
                })
                .await
                .unwrap();
        }
        assert!(cache.invalidate("/a/").await);
        assert!(!cache.invalidate("/a/").await);
        assert!(cache.fresh("/a/").is_none());
        assert!(cache.fresh("/b/").is_some());
    }

    #[tokio::test]
    async fn failed_regeneration_does_not_replace_last_success() {
        let cache = RevalidationCache::new();
        cache
            .get_or_render("/a/", Duration::ZERO, || async {
                Ok::<_, &str>(page("old"))
            })
            .await
            .unwrap();
        let error = cache
            .get_or_render("/a/", Duration::from_secs(30), || async {
                Err::<PageSnapshot, _>("render failed")
            })
            .await
            .unwrap_err();
        assert_eq!(error, "render failed");
        let repaired = cache
            .get_or_render("/a/", Duration::from_secs(30), || async {
                Ok::<_, &str>(page("new"))
            })
            .await
            .unwrap();
        assert_eq!(repaired.html, b"new");
    }

    #[tokio::test]
    async fn concurrent_misses_do_not_duplicate_work() {
        let cache = Arc::new(RevalidationCache::new());
        let renders = Arc::new(AtomicUsize::new(0));
        let mut tasks = Vec::new();
        for _ in 0..12 {
            let cache = cache.clone();
            let renders = renders.clone();
            tasks.push(tokio::spawn(async move {
                cache
                    .get_or_render("/same/", Duration::from_secs(60), || async {
                        renders.fetch_add(1, Ordering::SeqCst);
                        tokio::task::yield_now().await;
                        Ok::<_, ()>(page("one"))
                    })
                    .await
                    .unwrap()
            }));
        }
        for task in tasks {
            assert_eq!(task.await.unwrap().html, b"one");
        }
        assert_eq!(renders.load(Ordering::SeqCst), 1);
    }
}
