//! Resolve relative Markdown links against the discovered snapshot, never the filesystem.
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(super) struct Sources(HashMap<PathBuf, Option<String>>);

impl Sources {
    pub(super) fn insert(&mut self, path: &Path, permalink: &str) {
        // A file published by two collections has no unambiguous destination.
        self.0
            .entry(path.to_owned())
            .and_modify(|url| *url = None)
            .or_insert_with(|| Some(permalink.to_owned()));
    }

    pub(super) fn resolve(&self, source: &Path, url: &str) -> Option<String> {
        let (path, suffix) = url.split_at(url.find(['?', '#']).unwrap_or(url.len()));
        if !path.ends_with(".md") || path.starts_with('/') || path.contains(':') {
            return None;
        }
        let mut target = source.parent()?.to_owned();
        for segment in path.split('/') {
            match segment {
                "." => continue,
                ".." => {
                    if !target.pop() {
                        return None;
                    }
                }
                _ => {
                    let name = percent_encoding::percent_decode_str(segment)
                        .decode_utf8()
                        .ok()?;
                    if matches!(&*name, "" | "." | "..") || name.contains(['/', '\\', ':']) {
                        return None;
                    }
                    target.push(&*name);
                }
            }
        }
        let permalink = self.0.get(&target)?.as_ref()?;
        Some(format!("{permalink}{suffix}"))
    }
}
