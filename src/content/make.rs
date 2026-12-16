//! Create one Markdown source file without rendering the application.
use super::{front_matter, source_slug};
use crate::{
    BuildError, MarkdownCollection, Result, RussetConfig,
    paths::{ensure_no_symlink, ensure_relative, output_path, valid_slug},
    site::SiteUrl,
};
use jiff::ZonedDateTime;
use laravel::{
    Application,
    console::{Console, clap},
    str::Str,
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

/// Create a Markdown entry in a registered collection.
#[derive(clap::Parser)]
#[command(name = "russet:make")]
pub(crate) struct Make {
    /// Registered Markdown collection, e.g. posts.
    collection: String,
    /// Entry title. Quote titles with spaces.
    title: String,
    /// Override the slug derived from the title.
    #[arg(long)]
    slug: Option<String>,
    /// Directory below the collection root, e.g. guides/linux.
    #[arg(long)]
    path: Option<String>,
    /// Create a directory with an index.md file.
    #[arg(long)]
    bundle: bool,
    /// Clear the draft flag. Does not run a build.
    #[arg(long)]
    publish: bool,
    /// Front matter format (default: yaml).
    #[arg(long, value_parser = ["yaml", "toml"])]
    format: Option<String>,
}

#[laravel::console::command]
impl Make {
    async fn handle(self, app: &Application, console: &mut Console) -> laravel::Result<()> {
        let site = SiteUrl::parse(&app.config().app.url)?;
        let (path, url) = self.create(&app.config().app.base_path, app.config().section())?;
        let status = if self.publish { "" } else { " (draft)" };
        console.success(format!("Created {}{status}", path.display()));
        console.line(format!("Preview: {}{url}", site.prefix()));
        if !self.publish {
            console.line("Set draft: false when the post is ready.");
        }
        Ok(())
    }
}

impl Make {
    fn create(&self, base: &Path, config: &RussetConfig) -> Result<(PathBuf, String)> {
        config.validate()?;
        let collection = config
            .collections
            .iter()
            .find(|c| c.name == self.collection)
            .ok_or_else(|| {
                let names: Vec<_> = config.collections.iter().map(|c| c.name.as_str()).collect();
                let help = if names.is_empty() {
                    "Register a MarkdownCollection with RussetConfig::collection first.".into()
                } else {
                    format!("Available collections: {}", names.join(", "))
                };
                BuildError::config(format!("unknown collection {:?}. {help}", self.collection))
            })?;
        let title = self.title.trim();
        if title.is_empty() || self.title.chars().any(char::is_control) {
            return Err(BuildError::config("expected a nonempty, single-line title"));
        }
        let path = self.destination(collection, title)?;
        ensure_relative(&path)?;
        ensure_no_symlink(base, &path)?;
        let slug = source_slug(&collection.directory, &path, collection);
        let (url, output) = output_path(&collection.entry_path(&slug))?;
        let dest = base.join(&path);
        let parent = dest.parent().expect("entry has a file name");
        if self.bundle && parent.try_exists()? && fs::read_dir(parent)?.next().is_some() {
            return Err(BuildError::content(&path, "bundle directory is not empty"));
        }
        check_conflicts(base, collection, &path, &output)?;
        let date = ZonedDateTime::now().date();
        let draft = !self.publish;
        let quoted = serde_json::to_string(title).expect("strings serialize as JSON");
        let source = if self.format.as_deref() == Some("toml") {
            format!("+++\ntitle = {quoted}\ndate = {date}\ndraft = {draft}\n+++\n\n")
        } else {
            format!("---\ntitle: {quoted}\ndate: {date}\ndraft: {draft}\n---\n\n")
        };
        let (matter, _) =
            front_matter::parse(&source).map_err(|e| BuildError::content(&path, e))?;
        (collection.data_type.parse)(matter.data).map_err(|e| BuildError::content(&path, e))?;
        fs::create_dir_all(parent).map_err(|e| BuildError::file(&path, e))?;
        // Never expose a partial entry to discovery or replace a competing writer.
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(source.as_bytes())?;
        file.persist_noclobber(&dest)
            .map_err(|e| BuildError::file(&path, e.error))?;
        Ok((path, url))
    }

    fn destination(&self, collection: &MarkdownCollection, title: &str) -> Result<PathBuf> {
        let mut path = collection.directory.clone();
        if let Some(dir) = &self.path {
            for segment in dir.split('/') {
                validate_segment(segment, "--path")?;
                path.push(segment);
            }
        }
        let slug = self.slug.clone().unwrap_or_else(|| title.slug());
        validate_segment(&slug, "--slug")?;
        path.push(slug);
        if self.bundle {
            if !collection.has_entry_directories() {
                return Err(BuildError::config(
                    "bundles require a permalink ending in {slug}/ or {path}/",
                ));
            }
            path.push("index.md");
        } else {
            path.set_extension("md");
            if path.ends_with("index.md") {
                return Err(BuildError::config(
                    "index.md is reserved. Use --bundle or another --slug",
                ));
            }
        }
        Ok(path)
    }
}

fn validate_segment(value: &str, flag: &str) -> Result<()> {
    let normalized = value.slug();
    if !valid_slug(value) || normalized != value {
        let help = if valid_slug(&normalized) {
            format!("Try {normalized:?}")
        } else {
            format!("Use {flag} with lowercase ASCII letters, numbers or hyphens")
        };
        return Err(BuildError::config(format!(
            "invalid {flag} segment {value:?}. {help}"
        )));
    }
    Ok(())
}

// Read only front matter in this collection. Drafts and scheduled entries reserve
// their URLs too, even if today's production snapshot would leave them out.
fn check_conflicts(
    base: &Path,
    collection: &MarkdownCollection,
    path: &Path,
    output: &Path,
) -> Result<()> {
    let root = base.join(&collection.directory);
    if !root.try_exists()? {
        return Ok(());
    }
    for file in WalkDir::new(&root)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !e.file_name().to_string_lossy().starts_with('.'))
    {
        let file = file.map_err(|e| BuildError::content(&root, e))?;
        if file.file_type().is_symlink() {
            return Err(BuildError::Symlink(file.into_path()));
        }
        let other = file.path();
        if !file.file_type().is_file()
            || other.extension().is_none_or(|ext| ext != "md")
            || file.file_name() == "_index.md"
        {
            continue;
        }
        let text = fs::read_to_string(other).map_err(|e| BuildError::file(other, e))?;
        let (matter, _) = front_matter::parse(&text).map_err(|e| BuildError::content(other, e))?;
        let slug = matter
            .slug
            .unwrap_or_else(|| source_slug(&root, other, collection));
        let (_, existing) = output_path(&collection.entry_path(&slug))?;
        if existing
            .as_os_str()
            .eq_ignore_ascii_case(output.as_os_str())
            || existing.starts_with(output)
            || output.starts_with(&existing)
        {
            return Err(BuildError::content(
                path,
                format!(
                    "slug {slug:?} already belongs to {}. Choose another title or pass --slug",
                    other.strip_prefix(base).unwrap_or(other).display()
                ),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ContentRepository;
    use clap::Parser;

    fn make(base: &Path, c: &MarkdownCollection, args: &[&str]) -> Result<(PathBuf, String)> {
        Make::parse_from(["make", &c.name].into_iter().chain(args.iter().copied()))
            .create(base, RussetConfig::default().collection(c.clone()))
    }

    #[test]
    fn path_bundle_and_flat_entry_round_trip_through_discovery() {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path();
        let docs = MarkdownCollection::new("docs")
            .directory("my docs")
            .permalink("/guide/{path}/");
        let title = "Café: \"yes\" #1";
        let (path, url) = make(
            base,
            &docs,
            &[
                title, "--slug", "cafe", "--bundle", "--path", "one/two", "--format", "toml",
            ],
        )
        .unwrap();
        assert_eq!(path, Path::new("my docs/one/two/cafe/index.md"));
        assert_eq!(url, "/guide/one/two/cafe/");
        make(base, &docs, &["true", "--publish"]).unwrap();
        let mut config = RussetConfig::default();
        config.collection(docs);
        let preview = ContentRepository::discover(base, &config, true).unwrap();
        assert_eq!(preview.find("docs", "one/two/cafe").unwrap().title, title);
        let live = ContentRepository::discover(base, &config, false).unwrap();
        assert_eq!(live.entries("docs").len(), 1);
        assert_eq!(live.find("docs", "true").unwrap().title, "true");
    }

    #[test]
    fn invalid_destinations_do_not_create_directories() {
        let temp = tempfile::tempdir().unwrap();
        let c = MarkdownCollection::new("posts");
        for path in [
            "/tmp", ".", "..", "a//b", ".git", "con", "abc\\def", "C:/x", "a/",
        ] {
            assert!(
                make(temp.path(), &c, &["Hello", "--path", path]).is_err(),
                "{path}"
            );
        }
        for title in ["", "x\ny", "Index", "!!!", "NUL"] {
            assert!(make(temp.path(), &c, &[title]).is_err(), "{title}");
        }
        assert!(!temp.path().join("content").exists());
    }

    #[test]
    fn slug_conflicts_include_other_folders_and_explicit_draft_slugs() {
        let temp = tempfile::tempdir().unwrap();
        let c = MarkdownCollection::new("posts");
        let base = temp.path();
        let (path, _) = make(base, &c, &["First", "--path", "old"]).unwrap();
        assert!(make(base, &c, &["First", "--bundle"]).is_err());
        let source = "---\ntitle: Old\nslug: Next\ndraft: true\n---\n";
        fs::write(base.join(&path), source).unwrap();
        assert!(make(base, &c, &["Next"]).is_err());
        assert!(make(base, &c, &["First", "--path", "old"]).is_err());
        assert_eq!(fs::read_to_string(base.join(path)).unwrap(), source);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_parents() {
        let base = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), base.path().join("content")).unwrap();
        assert!(make(base.path(), &MarkdownCollection::new("posts"), &["Hello"]).is_err());
        assert!(!outside.path().join("posts").exists());
    }
}
