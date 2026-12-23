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

#[cfg(feature = "images")]
pub(crate) type Variants = BTreeMap<String, BTreeSet<String>>;

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", deny_unknown_fields)]
enum Snapshot {
    Html { html: String },
    Inertia { html: String, json: String },
}

/// Page paths come from the new plan. Variant names use the image cache format.
#[derive(Serialize, Deserialize)]
pub(crate) struct Generation {
    release: String,
    assets: String,
    pages: BTreeMap<String, Snapshot>,
    images: BTreeMap<String, BTreeMap<String, String>>,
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
    pub fn load(plan: &Plan, config: &RussetConfig, selected: &str) -> Result<(Self, Destination)> {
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
        let directory = fs::metadata(&plan.output)?;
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
            || !previous.images.keys().eq(policy.paths.iter())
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
        if !cfg!(feature = "images") && previous.images.values().any(|v| !v.is_empty()) {
            return Err(rebuild("enable the images feature"));
        }
        Ok((
            previous,
            Destination {
                directory,
                manifest: Sha256::digest(bytes).into(),
            },
        ))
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
        #[cfg(feature = "images")] content: &crate::ContentRepository,
        #[cfg(feature = "inertia")] pages: &mut crate::inertia::Pages,
    ) -> Result<()> {
        publish::copy_new(
            staging,
            &target.output_path,
            &output.join(&target.output_path),
        )?;
        #[cfg(feature = "images")]
        for name in self.images[&target.canonical_path].keys() {
            // Only accept flat, content-addressed variant names.
            let Some((stem, "jpg" | "jpeg" | "png" | "webp")) = name.split_once('.') else {
                return Err(rebuild("invalid image variant"));
            };
            if stem.len() != 32 || !stem.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(rebuild("invalid image variant"));
            }
            content
                .variants()
                .entry(target.canonical_path.clone())
                .or_default()
                .insert(name.clone());
            content
                .images()
                .insert(name.clone(), output.join("_russet/images").join(name));
        }
        #[cfg(feature = "inertia")]
        if matches!(self.pages[&target.canonical_path], Snapshot::Inertia { .. }) {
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
        #[cfg(feature = "images")] content: &crate::ContentRepository,
        #[cfg(feature = "inertia")] inertia: &crate::inertia::Pages,
    ) -> Result<Self> {
        let mut pages = BTreeMap::new();
        let mut images = BTreeMap::new();
        #[cfg(feature = "images")]
        let mut variants = std::mem::take(&mut *content.variants());
        #[cfg(feature = "images")]
        let mut digests = BTreeMap::new();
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
            let dependencies = images
                .entry(target.canonical_path.clone())
                .or_insert_with(BTreeMap::new);
            #[cfg(feature = "images")]
            for name in variants.remove(&target.canonical_path).unwrap_or_default() {
                use std::collections::btree_map::Entry;
                let digest = match digests.entry(name.clone()) {
                    Entry::Occupied(entry) => entry.into_mut(),
                    Entry::Vacant(entry) => entry.insert(hex(publish::digest(
                        &staging.join("_russet/images").join(&name),
                    )?)),
                };
                dependencies.insert(name, digest.clone());
            }
            #[cfg(not(feature = "images"))]
            let _ = dependencies;
            #[cfg(feature = "inertia")]
            if let Some((html, json)) = inertia.digests(target) {
                pages.insert(
                    target.canonical_path.clone(),
                    Snapshot::Inertia {
                        html: hex(html),
                        json: hex(json),
                    },
                );
                continue;
            };
            let html = hex(publish::digest(&staging.join(&target.output_path))?);
            pages.insert(target.canonical_path.clone(), Snapshot::Html { html });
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
            images,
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
            if std::mem::discriminant(old) != std::mem::discriminant(current)
                || (path != selected && (old != current || self.images[path] != next.images[path]))
            {
                return Err(rebuild(&format!("inconsistent published page: {path}")));
            }
        }
        Ok(())
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) struct Destination {
    directory: fs::Metadata,
    manifest: [u8; 32],
}

#[cfg(target_os = "linux")]
impl Destination {
    fn matches(&self, path: &Path) -> Result<bool> {
        use std::os::unix::fs::MetadataExt;
        let current = fs::symlink_metadata(path)?;
        Ok(current.dev() == self.directory.dev()
            && current.ino() == self.directory.ino()
            && publish::digest(&path.join(MANIFEST))? == self.manifest)
    }
}

/// A single directory exchange is the commit point. The temporary directory
/// owns the old generation after the exchange, even if cleanup is interrupted.
pub(crate) fn exchange(
    stage: tempfile::TempDir,
    output: &Path,
    expected: Destination,
) -> Result<Option<std::path::PathBuf>> {
    #[cfg(target_os = "linux")]
    {
        use rustix::fs::{CWD, RenameFlags, renameat_with};
        publish::reject_symlinks(stage.path())?;
        publish::ensure_managed(output)?;
        if !expected.matches(output)? {
            return Err(BuildError::Publish(
                "published generation changed during refresh".into(),
            ));
        }
        renameat_with(CWD, stage.path(), CWD, output, RenameFlags::EXCHANGE)
            .map_err(|e| BuildError::file(output, e.into()))?;
        // A writer outside our lock could race the final check. Never let
        // TempDir delete a directory we cannot identify after the exchange.
        if !matches!(expected.matches(stage.path()), Ok(true)) {
            return Ok(Some(stage.keep()));
        }
        Ok(None)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (stage, output, expected);
        Err(rebuild("selective publication requires Linux"))
    }
}
