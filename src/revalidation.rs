//! Reuse only independent public routes. Unknown dependencies always render.
use crate::{
    BuildError, ExportTarget, Result, RussetConfig,
    paths::{is_page, output_path, published_path},
    plan::{Asset, Plan},
    publish::{self, MANIFEST},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Clone)]
pub(crate) struct Policy {
    pub release: String,
    pub paths: BTreeSet<String>,
}

impl Policy {
    pub fn validate(&self, config: &RussetConfig) -> Result<()> {
        if self.release.trim().is_empty() || self.paths.is_empty() {
            return Err(BuildError::config(
                "revalidation needs a release ID and public routes",
            ));
        }
        if config.crawl || !config.tasks.is_empty() || !config.fail_on_broken_links {
            return Err(BuildError::config(
                "revalidation requires strict link checks, no crawling and no build tasks",
            ));
        }
        let routes: BTreeSet<_> = config.routes.iter().map(|p| published_path(p)).collect();
        for path in &self.paths {
            if !routes.contains(path) || !is_page(&output_path(path)?.1) || path == "/404.html" {
                return Err(BuildError::config(format!(
                    "revalidation needs an explicit HTML route at its canonical path: {path}"
                )));
            }
        }
        Ok(())
    }
}

/// Expected work for an exact-path refresh. Assets and the sitemap are rebuilt.
#[derive(Debug, Serialize)]
pub struct RevalidationPlan {
    /// Canonical paths to rebuild, including all potential dependents.
    pub rebuild: Vec<String>,
    /// Independent pages to copy from the current generation.
    pub reuse: Vec<String>,
}

#[derive(Serialize, Deserialize, PartialEq)]
struct Snapshot {
    html: String,
    json: Option<String>,
}

/// File names come from the newly validated plan, never from the manifest.
#[derive(Serialize, Deserialize)]
pub(crate) struct Generation {
    release: String,
    assets: String,
    pages: BTreeMap<String, Snapshot>,
    inertia_version: Option<String>,
}

fn hex(bytes: [u8; 32]) -> String {
    use std::fmt::Write;
    let mut result = String::with_capacity(64);
    for byte in bytes {
        write!(result, "{byte:02x}").unwrap();
    }
    result
}

fn rebuild(reason: &str) -> BuildError {
    BuildError::Publish(format!("{reason}; run russet:build"))
}

impl Generation {
    pub fn load(plan: &Plan, config: &RussetConfig, selected: &str) -> Result<Self> {
        if !cfg!(target_os = "linux") {
            return Err(rebuild("selective publication requires Linux"));
        }
        let Some(policy) = &config.revalidation else {
            return Err(BuildError::config(
                "configure revalidation before refreshing routes",
            ));
        };
        if !policy.paths.contains(selected) {
            return Err(BuildError::config(format!(
                "not a revalidation path: {selected}"
            )));
        }
        if !plan.output.is_dir() {
            return Err(rebuild("no published generation"));
        }
        publish::reject_symlinks(&plan.output)?;
        #[derive(Deserialize)]
        struct Manifest {
            generator: String,
            schema_version: u64,
            site_url: String,
            version: String,
            revalidation: Generation,
        }
        let bytes =
            fs::read(plan.output.join(MANIFEST)).map_err(|_| rebuild("no published generation"))?;
        let manifest: Manifest = serde_json::from_slice(&bytes)
            .map_err(|_| rebuild("missing or invalid revalidation metadata"))?;
        let previous = manifest.revalidation;
        if manifest.generator != publish::GENERATOR
            || manifest.schema_version != publish::SCHEMA_VERSION
            || manifest.site_url != plan.site.as_str()
            || manifest.version != env!("CARGO_PKG_VERSION")
            || previous.release != policy.release
            || !previous.pages.keys().eq(policy.paths.iter())
        {
            return Err(rebuild("site, release or revalidation paths changed"));
        }
        #[cfg(feature = "inertia")]
        let inertia = config.inertia;
        #[cfg(not(feature = "inertia"))]
        let inertia = false;
        if !inertia && previous.inertia_version.is_some() {
            return Err(rebuild("Inertia is no longer enabled"));
        }
        Ok(previous)
    }

    pub fn reuse(&self, path: &str, selected: &str) -> bool {
        path != selected && self.pages.contains_key(path)
    }

    pub fn impact(&self, targets: &[ExportTarget], selected: &str) -> RevalidationPlan {
        let (reuse, rebuild) = targets
            .iter()
            .map(|t| t.canonical_path.clone())
            .partition(|path| self.reuse(path, selected));
        RevalidationPlan { rebuild, reuse }
    }

    pub fn copy(
        &self,
        output: &Path,
        staging: &Path,
        target: &ExportTarget,
        #[cfg(feature = "inertia")] pages: &mut crate::inertia::Pages,
    ) -> Result<()> {
        publish::copy_new(
            staging,
            &target.output_path,
            &output.join(&target.output_path),
        )?;
        #[cfg(feature = "inertia")]
        if self.pages[&target.canonical_path].json.is_some() {
            let version = self
                .inertia_version
                .as_ref()
                .ok_or_else(|| rebuild("missing Inertia version"))?;
            pages.copy(output, staging, target, version)?;
        }
        Ok(())
    }

    pub fn capture(
        policy: &Policy,
        staging: &Path,
        targets: &[ExportTarget],
        assets: &[Asset],
        #[cfg(feature = "inertia")] inertia: &crate::inertia::Pages,
    ) -> Result<Self> {
        let mut pages = BTreeMap::new();
        for target in targets
            .iter()
            .filter(|t| policy.paths.contains(&t.canonical_path))
        {
            if target.redirect.is_some() {
                return Err(BuildError::config(format!(
                    "revalidation cannot reuse a redirect: {}",
                    target.canonical_path
                )));
            }
            #[cfg(feature = "inertia")]
            if let Some((html, json)) = inertia.digests(target) {
                pages.insert(
                    target.canonical_path.clone(),
                    Snapshot {
                        html: hex(html),
                        json: Some(hex(json)),
                    },
                );
                continue;
            };
            let html = hex(publish::digest(&staging.join(&target.output_path))?);
            pages.insert(target.canonical_path.clone(), Snapshot { html, json: None });
        }
        let mut hash = Sha256::new();
        for asset in assets {
            hash.update(asset.output_path.as_os_str().as_encoded_bytes());
            hash.update([0]);
            hash.update(publish::digest(&staging.join(&asset.output_path))?);
        }
        Ok(Self {
            release: policy.release.clone(),
            pages,
            #[cfg(feature = "inertia")]
            inertia_version: inertia.version(),
            #[cfg(not(feature = "inertia"))]
            inertia_version: None,
            assets: hex(hash.finalize().into()),
        })
    }

    pub fn verify(&self, next: &Self, selected: &str) -> Result<()> {
        if self.assets != next.assets || self.inertia_version != next.inertia_version {
            return Err(rebuild("assets or Inertia version changed"));
        }
        for (path, old) in &self.pages {
            let current = next
                .pages
                .get(path)
                .ok_or_else(|| rebuild("missing page"))?;
            if old.json.is_some() != current.json.is_some() || (path != selected && old != current)
            {
                return Err(rebuild(&format!("inconsistent published page: {path}")));
            }
        }
        Ok(())
    }
}

/// A single directory exchange is the commit point. The temporary directory
/// owns the old generation after the exchange, even if cleanup is interrupted.
pub(crate) fn exchange(stage: tempfile::TempDir, output: &Path) -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        use rustix::fs::{CWD, RenameFlags, renameat_with};
        publish::reject_symlinks(stage.path())?;
        renameat_with(CWD, stage.path(), CWD, output, RenameFlags::EXCHANGE)
            .map_err(|e| BuildError::file(output, e.into()))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (stage, output);
        Err(rebuild("selective publication requires Linux"))
    }
}
