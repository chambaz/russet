//! Check paths and fragments against the final output of the build.
use crate::{
    BrokenLink, BuildError, ExportTarget, Result,
    links::{self, Linker},
    paths::ensure_relative,
    site::SiteUrl,
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
};

/// A document has one identity even when linked as /about/ or /about/index.html.
fn document_path(path: &str) -> PathBuf {
    let decoded = links::decode(path);
    let mut file = PathBuf::from(decoded.trim_start_matches('/'));
    if decoded.ends_with('/') {
        file.push("index.html");
    }
    file
}

/// The links of all exported pages.
#[derive(Default)]
pub(super) struct SiteLinks {
    /// Each site path that a page links to, and the first page that links to it.
    paths: BTreeMap<String, String>,
    /// Each site path and fragment that a page links to, and the first page that links to it.
    fragments: BTreeMap<(String, String), String>,
    /// The ids of each HTML page, by its decoded output path.
    ids: HashMap<PathBuf, HashSet<String>>,
}

impl SiteLinks {
    pub(super) fn record(&mut self, page: &str, links: links::PageLinks) {
        for key in links.fragments {
            self.fragments.entry(key).or_insert_with(|| page.to_owned());
        }
        self.ids.insert(document_path(page), links.ids);
        for path in links.anchors.into_iter().chain(links.resources) {
            self.paths.entry(path).or_insert_with(|| page.to_owned());
        }
    }

    pub(super) fn validate(
        mut self,
        staging: &Path,
        config: &crate::RussetConfig,
    ) -> Vec<BrokenLink> {
        self.paths.retain(|path, _| !config.ignores(path));
        self.fragments.retain(|(path, _), _| !config.ignores(path));
        let fragments = self.broken_fragments();
        let mut missing: Vec<_> = self
            .paths
            .into_iter()
            .filter(|(path, _)| {
                let file = document_path(path);
                ensure_relative(&file).is_err() || !staging.join(file).is_file()
            })
            .map(|(path, linked_from)| BrokenLink { path, linked_from })
            .collect();
        missing.extend(fragments);
        missing
    }

    pub(super) fn from_staging(
        root: &Path,
        site: &SiteUrl,
        targets: &[ExportTarget],
    ) -> Result<Self> {
        let mut links = Self::default();
        let linker = Linker::new(site, &|_| false);
        for entry in walkdir::WalkDir::new(root).sort_by_file_name() {
            let entry = entry.map_err(|e| BuildError::Publish(e.to_string()))?;
            if entry.file_type().is_symlink() {
                return Err(BuildError::Symlink(entry.into_path()));
            }
            if !entry.file_type().is_file() || !crate::paths::is_page(entry.path()) {
                continue;
            }
            let file = entry.path();
            let relative = file
                .strip_prefix(root)
                .map_err(|e| BuildError::Publish(e.to_string()))?;
            let mut page = String::from("/");
            page.push_str(
                &relative
                    .iter()
                    .map(|part| crate::paths::encode_segment(&part.to_string_lossy()))
                    .collect::<Vec<_>>()
                    .join("/"),
            );
            if page.ends_with("/index.html") {
                page.truncate(page.len() - "index.html".len());
            }
            let html = std::fs::read_to_string(file).map_err(|e| BuildError::file(file, e))?;
            links.record(&page, linker.inspect(&page, &html)?);
        }
        for target in targets {
            let path = root.join(&target.output_path);
            if !path.is_file() {
                return Err(BuildError::MissingOutput(target.canonical_path.clone()));
            }
        }
        Ok(links)
    }

    /// Links to an HTML page of the site whose fragment is not an id of that page.
    ///
    /// `#top` needs no id: browsers go to the top of the page.
    fn broken_fragments(&self) -> Vec<BrokenLink> {
        self.fragments
            .iter()
            .filter(|((path, fragment), _)| {
                !fragment.eq_ignore_ascii_case("top")
                    && self
                        .ids
                        .get(&document_path(path))
                        .is_some_and(|ids| !ids.contains(fragment))
            })
            .map(|((path, fragment), linked_from)| BrokenLink {
                path: format!("{path}#{fragment}"),
                linked_from: linked_from.clone(),
            })
            .collect()
    }
}
