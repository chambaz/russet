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

/// Tasks that only write data still must not remove planned files or add symlinks.
pub(super) fn check_outputs(root: &Path, targets: &[ExportTarget]) -> Result<()> {
    crate::publish::reject_symlinks(root)?;
    for target in targets {
        if !root.join(&target.output_path).is_file() {
            return Err(BuildError::MissingOutput(target.canonical_path.clone()));
        }
    }
    Ok(())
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
        site: &SiteUrl,
        targets: &[ExportTarget],
    ) -> Result<Vec<BrokenLink>> {
        if let Some(search) = config.get_search() {
            for path in search.staged_paths(staging, site)? {
                self.paths
                    .entry(path)
                    .or_insert_with(|| search.path.clone());
            }
        }
        self.paths.retain(|path, _| !config.ignores(path));
        self.fragments.retain(|(path, _), _| !config.ignores(path));
        let redirects = redirect_destinations(site, targets, config)?;
        let mut budget = 50_000;
        let mut missing: Vec<_> = std::mem::take(&mut self.paths)
            .into_iter()
            .filter(|(path, _)| {
                let file = document_path(path);
                ensure_relative(&file).is_err() || !staging.join(file).is_file()
            })
            .map(|(path, linked_from)| BrokenLink {
                path,
                linked_from,
                suggestion: None,
            })
            .collect();
        if !missing.is_empty() {
            suggest_pages(&mut missing, targets, config, &mut budget);
        }
        missing.extend(self.broken_fragments(&redirects, &mut budget));
        Ok(missing)
    }

    pub(super) fn from_staging(
        root: &Path,
        site: &SiteUrl,
        targets: &mut [ExportTarget],
        sitemap_written: bool,
    ) -> Result<Self> {
        let mut links = Self::default();
        let mut excluded = HashSet::new();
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
            let mut page = format!("/{}", crate::paths::encode_relative(relative));
            if page.ends_with("/index.html") {
                page.truncate(page.len() - "index.html".len());
            }
            let html = std::fs::read_to_string(file).map_err(|e| BuildError::file(file, e))?;
            let page_links = linker.inspect(&page, &html)?;
            if page_links.noindex {
                excluded.insert(relative.to_owned());
            }
            links.record(&page, page_links);
        }
        for target in targets {
            let path = root.join(&target.output_path);
            if !path.is_file() {
                return Err(BuildError::MissingOutput(target.canonical_path.clone()));
            }
            let noindex = excluded.contains(&target.output_path);
            if sitemap_written && target.noindex != noindex {
                return Err(BuildError::Publish(format!(
                    "{}: change noindex in AfterRender, before sitemap generation",
                    target.canonical_path
                )));
            }
            target.noindex = noindex;
        }
        Ok(links)
    }

    /// Links to an HTML page of the site whose fragment is not an id of that page.
    ///
    /// `#top` needs no id: browsers go to the top of the page.
    fn broken_fragments(
        &self,
        redirects: &HashMap<PathBuf, Option<PathBuf>>,
        budget: &mut usize,
    ) -> Vec<BrokenLink> {
        self.fragments
            .iter()
            .filter_map(|((path, fragment), linked_from)| {
                let file = document_path(path);
                let destination = match redirects.get(&file) {
                    Some(None) => return None,
                    Some(Some(target)) => target,
                    None => &file,
                };
                let ids = self.ids.get(destination)?;
                if fragment.eq_ignore_ascii_case("top") || ids.contains(fragment) {
                    return None;
                }
                let suggestion = crate::suggest::closest(
                    fragment,
                    ids.iter().map(|id| (id.as_str(), id)),
                    budget,
                )
                .map(|id| format!("{path}#{}", crate::paths::encode_segment(id)));
                Some(BrokenLink {
                    path: format!("{path}#{fragment}"),
                    linked_from: linked_from.clone(),
                    suggestion,
                })
            })
            .collect()
    }
}

fn page_parts(path: &str) -> Option<(&str, &str)> {
    if !path.ends_with('/') && !path.ends_with(".html") {
        return None;
    }
    path.trim_end_matches('/').rsplit_once('/')
}

fn suggest_pages(
    missing: &mut [BrokenLink],
    targets: &[ExportTarget],
    config: &crate::RussetConfig,
    budget: &mut usize,
) {
    let mut pages = HashMap::<_, Vec<_>>::new();
    for target in targets {
        let path = target.canonical_path.as_str();
        if target.redirect.is_some()
            || path == crate::export::NOT_FOUND_PAGE
            || config.ignores(path)
            || !crate::paths::is_page(&target.output_path)
        {
            continue;
        }
        if let Some((parent, name)) = page_parts(path) {
            pages
                .entry(parent)
                .or_default()
                .push((links::decode(name), path));
        }
    }
    for link in missing {
        if let Some((parent, name)) = page_parts(&link.path)
            && let Some(group) = pages.get(parent)
        {
            link.suggestion = crate::suggest::closest(
                &links::decode(name),
                group.iter().map(|(key, path)| (key.as_str(), *path)),
                budget,
            )
            .map(str::to_owned);
        }
    }
}

/// Resolve each redirect once. An external target or a redirect with its own
/// fragment stops propagation; the redirect's own link is checked separately.
fn redirect_destinations(
    site: &SiteUrl,
    targets: &[ExportTarget],
    config: &crate::RussetConfig,
) -> Result<HashMap<PathBuf, Option<PathBuf>>> {
    let linker = Linker::new(site, &|_| false);
    let mut edges = HashMap::new();
    for target in targets {
        if let Some(url) = &target.redirect {
            let link = linker
                .published_destination(&target.canonical_path, url)
                .filter(|link| !config.ignores(&link.path));
            edges.insert(&target.output_path, link);
        }
    }
    let mut resolved = HashMap::new();
    for target in targets.iter().filter(|t| t.redirect.is_some()) {
        let mut file = target.output_path.clone();
        let mut chain = Vec::new();
        let mut seen = HashSet::new();
        let mut destination = loop {
            if let Some(done) = resolved.get(&file) {
                break Option::<PathBuf>::clone(done);
            }
            if !seen.insert(file.clone()) {
                return Err(BuildError::RedirectCycle(target.canonical_path.clone()));
            }
            match edges.get(&file) {
                None => break Some(file),
                Some(None) => {
                    resolved.insert(file, None);
                    break None;
                }
                Some(Some(link)) => {
                    chain.push((file, link.fragment.is_some()));
                    file = document_path(&link.path);
                }
            }
        };
        for (file, overrides_fragment) in chain.into_iter().rev() {
            if overrides_fragment {
                destination = None;
            }
            resolved.insert(file, destination.clone());
        }
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ExportSource, RussetConfig};

    #[test]
    fn redirect_chains_follow_aliases_and_stop_at_fragment_overrides() {
        for mount in ["", "/a", "/a/b"] {
            let site = SiteUrl::parse(&format!("https://example.org{mount}")).unwrap();
            for n in 1..=8 {
                for stop in 0..=n {
                    let mut chain = Vec::new();
                    for i in 0..n {
                        let mut page =
                            ExportTarget::new(&format!("/{i}"), ExportSource::Route).unwrap();
                        let alias = if i % 2 == 0 { "index.html" } else { "" };
                        let hash = if i == stop { "#own" } else { "" };
                        page.redirect = Some(format!("{mount}/{}/{alias}?q=1{hash}", i + 1));
                        chain.push(page);
                    }
                    let config = RussetConfig::default();
                    let destination = document_path(&format!("/{n}/"));
                    for _ in 0..2 {
                        let resolved = redirect_destinations(&site, &chain, &config).unwrap();
                        for i in 0..n {
                            let inherits = stop == n || i > stop;
                            assert_eq!(
                                resolved[&document_path(&format!("/{i}/"))].as_ref(),
                                inherits.then_some(&destination)
                            );
                        }
                        chain.reverse();
                    }
                    chain.last_mut().unwrap().redirect = Some(format!("{mount}/0/index.html"));
                    assert!(matches!(
                        redirect_destinations(&site, &chain, &config),
                        Err(BuildError::RedirectCycle(_))
                    ));
                }
            }
        }
    }
}
