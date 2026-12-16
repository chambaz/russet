//! The sections of the documentation, and the sidebar.
use russet::{ContentEntry, ContentRepository};
use serde::{Deserialize, Serialize};

/// The front matter of a documentation page, besides the fields that Russet reads.
#[derive(Debug, Default, Deserialize, Serialize)]
pub struct DocMatter {
    /// A shorter title for the sidebar.
    pub label: Option<String>,
}

pub struct Section {
    pub label: &'static str,
    /// The page slugs, in order. `""` is the page at `/docs/`.
    pub pages: &'static [&'static str],
}

pub const SECTIONS: &[Section] = &[
    Section {
        label: "Get started",
        pages: &["", "installation", "structure", "tutorial", "how-it-works"],
    },
    Section {
        label: "Building websites",
        pages: &[
            "routes",
            "catalog",
            "collections",
            "creating-content",
            "markdown",
            "templates",
            "assets",
            "search",
            "seo",
            "links",
        ],
    },
    Section {
        label: "Inertia and React",
        pages: &["inertia", "inertia-navigation", "inertia-pages"],
    },
    Section {
        label: "Development and deployment",
        pages: &[
            "development",
            "validation",
            "formal-verification",
            "deployment",
            "hosting",
            "hybrid",
            "guides/troubleshooting",
        ],
    },
    Section {
        label: "Reference",
        pages: &["configuration", "commands", "extending"],
    },
    Section {
        label: "Examples",
        pages: &["examples"],
    },
];

/// The URL path of the page with `slug`.
pub fn href(slug: &str) -> String {
    match slug {
        "" => "/docs/".to_owned(),
        slug => format!("/docs/{slug}/"),
    }
}

fn label(entry: &ContentEntry) -> String {
    entry
        .data::<DocMatter>()
        .and_then(|matter| matter.label.clone())
        .unwrap_or_else(|| entry.title.clone())
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Link {
    pub label: String,
    pub href: String,
    pub current: bool,
}

#[derive(Debug, Serialize)]
pub struct SidebarSection {
    pub label: &'static str,
    pub links: Vec<Link>,
}

/// The sidebar, with the page `current` marked.
pub fn sidebar(content: &ContentRepository, current: &str) -> Vec<SidebarSection> {
    SECTIONS
        .iter()
        .map(|section| SidebarSection {
            label: section.label,
            links: section
                .pages
                .iter()
                .filter_map(|slug| content.find("docs", slug))
                .map(|entry| Link {
                    label: label(entry),
                    href: href(&entry.slug),
                    current: entry.slug == current,
                })
                .collect(),
        })
        .collect()
}

/// The pages in sidebar order.
pub fn ordered(content: &ContentRepository) -> Vec<&ContentEntry> {
    SECTIONS
        .iter()
        .flat_map(|section| section.pages.iter())
        .filter_map(|slug| content.find("docs", slug))
        .collect()
}

/// The previous and the next page of `current`, in sidebar order.
pub fn neighbors(content: &ContentRepository, current: &str) -> (Option<Link>, Option<Link>) {
    let pages = ordered(content);
    let Some(index) = pages.iter().position(|entry| entry.slug == current) else {
        return (None, None);
    };
    let link = |entry: &&ContentEntry| Link {
        label: label(entry),
        href: href(&entry.slug),
        current: false,
    };
    let previous = index.checked_sub(1).and_then(|i| pages.get(i)).map(link);
    (previous, pages.get(index + 1).map(link))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_page_is_in_the_sidebar_once() {
        let mut listed = BTreeSet::new();
        for section in SECTIONS {
            for page in section.pages {
                assert!(listed.insert(page.to_string()), "{page} is listed twice");
            }
        }
        fn discover(dir: &std::path::Path, files: &mut BTreeSet<String>) {
            for item in std::fs::read_dir(dir).unwrap() {
                let path = item.unwrap().path();
                if path.is_dir() {
                    discover(&path, files);
                } else if path.extension().is_some_and(|e| e == "md")
                    && !path.ends_with("_index.md")
                {
                    let relative = path.strip_prefix("content/docs").unwrap();
                    let slug = if relative.ends_with("index.md") {
                        relative.parent().unwrap().to_owned()
                    } else {
                        relative.with_extension("")
                    };
                    assert!(files.insert(slug.to_string_lossy().replace('\\', "/")));
                }
            }
        }
        let mut files = BTreeSet::new();
        discover(std::path::Path::new("content/docs"), &mut files);
        assert_eq!(listed, files);
    }
}
