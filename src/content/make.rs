//! Create one Markdown source file without rendering the application.
use super::{front_matter, source_slug};
use crate::{
    BuildError, MarkdownCollection, Result, RussetConfig,
    paths::{ensure_no_symlink, ensure_relative, output_path, slug_hint, valid_slug},
    site::SiteUrl,
};
use jiff::{ZonedDateTime, civil::Date};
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
    /// Front matter format (default: the collection stub's format or yaml).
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
            console.line("Set the draft field to false when the entry is ready.");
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
                } else if let Some(name) = crate::suggest::closest(
                    &self.collection,
                    names.iter().map(|&n| (n, n)),
                    &mut names.len(),
                ) {
                    format!(
                        "Did you mean {name:?}? Available collections: {}",
                        names.join(", ")
                    )
                } else {
                    format!("Available collections: {}", names.join(", "))
                };
                BuildError::InvalidArgument(format!(
                    "unknown collection {:?}. {help}",
                    self.collection
                ))
            })?;
        let title = self.title.trim();
        if title.is_empty() || self.title.chars().any(char::is_control) {
            return Err(BuildError::InvalidArgument(
                "expected a nonempty, single-line title".into(),
            ));
        }
        let path = self.destination(collection, title)?;
        ensure_relative(&path)?;
        ensure_no_symlink(base, &path)?;
        let slug = source_slug(&collection.directory, &path, collection);
        let (url, output) = output_path(&collection.entry_path(&slug))?;
        let dest = base.join(&path);
        let parent = dest.parent().expect("entry has a file name");
        let (source, aliases) = self.source(base, collection, &path, title, &slug)?;
        let mut proposed = crate::plan::OutputPaths::default();
        proposed.insert(&output, &url)?;
        for alias in aliases {
            proposed.insert(&output_path(&alias)?.1, format!("alias {alias}"))?;
        }
        // Different folders and flat/bundle pairs can share a URL. Keep the
        // collection locked from the conflict scan through installation.
        let root = base.canonicalize()?.join(&collection.directory);
        let lock = crate::publish::lock_file(&root)?;
        lock.lock().map_err(|e| BuildError::file(&root, e))?;
        if self.bundle && parent.try_exists()? && fs::read_dir(parent)?.next().is_some() {
            return Err(BuildError::content(&path, "bundle directory is not empty"));
        }
        check_conflicts(base, collection, &path, &proposed)?;
        fs::create_dir_all(parent).map_err(|e| BuildError::file(&path, e))?;
        // Never expose a partial entry to discovery or replace a competing writer.
        let builder = &mut tempfile::Builder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // Match ordinary source files while respecting the user's umask.
            builder.permissions(fs::Permissions::from_mode(0o666));
        }
        let mut file = builder.tempfile_in(parent)?;
        file.write_all(source.as_bytes())?;
        file.persist_noclobber(&dest)
            .map_err(|e| BuildError::file(&path, e.error))?;
        Ok((path, url))
    }

    fn source(
        &self,
        base: &Path,
        collection: &MarkdownCollection,
        path: &Path,
        title: &str,
        slug: &str,
    ) -> Result<(String, Vec<String>)> {
        let date = ZonedDateTime::now().date();
        let draft = !self.publish;
        let stub = Path::new("resources/stubs/russet").join(format!("{}.md", collection.name));
        ensure_relative(&stub)?;
        ensure_no_symlink(base, &stub)?;
        let custom = base.join(&stub);
        let (template, origin) = match fs::read_to_string(&custom) {
            Ok(template) => (template, stub.as_path()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let template = if self.format.as_deref() == Some("toml") {
                    "+++\ntitle = {{ title }}\ndate = {{ date }}\ndraft = {{ draft }}\n+++\n\n"
                } else {
                    "---\ntitle: {{ title }}\ndate: {{ date }}\ndraft: {{ draft }}\n---\n\n"
                };
                (template.to_owned(), path)
            }
            Err(e) => return Err(BuildError::file(stub, e)),
        };
        let source = fill(&template, self.format.as_deref(), title, date, draft)
            .map_err(|e| BuildError::content(origin, e))?;
        let matter =
            front_matter::parse_generated(&source).map_err(|e| BuildError::content(origin, e))?;
        if matter.title != title
            || matter.date != Some(date)
            || matter.draft != draft
            || matter.slug.as_ref().is_some_and(|s| s != slug)
        {
            return Err(BuildError::content(
                origin,
                "stub must preserve the title, date, draft flag and slug",
            ));
        }
        #[cfg(feature = "inertia")]
        super::validate_template(collection, matter.template.as_deref(), origin)?;
        for taxonomy in &collection.taxonomies {
            let names = super::entry_terms(&taxonomy.name, &matter.tags, &matter.data)
                .map_err(|e| BuildError::content(origin, e))?;
            taxonomy
                .links(&names)
                .map_err(|e| BuildError::content(origin, e))?;
        }
        (collection.data_type.parse)(matter.data).map_err(|e| {
            BuildError::content(
                origin,
                format!("{e}. Check the fields in {}", stub.display()),
            )
        })?;
        Ok((source, matter.aliases))
    }

    fn destination(&self, collection: &MarkdownCollection, title: &str) -> Result<PathBuf> {
        let mut path = collection.directory.clone();
        if let Some(dir) = &self.path {
            for segment in dir.split('/') {
                validate_segment(segment, "--path")?;
                path.push(segment);
            }
        }
        let slug = if let Some(slug) = &self.slug {
            validate_segment(slug, "--slug")?;
            slug.clone()
        } else {
            let derived = title.slug();
            if !valid_slug(&derived) {
                return Err(BuildError::InvalidArgument(
                    "Cannot derive a portable slug from this title. Use --slug with lowercase ASCII letters, numbers or hyphens.".into()
                ));
            }
            derived
        };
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
                return Err(BuildError::InvalidArgument(
                    "index.md is reserved. Use --bundle or another --slug".into(),
                ));
            }
        }
        Ok(path)
    }
}

// Only replace complete top-level values. Don't interpret Markdown examples
// or expand anything in the supplied title.
fn fill(
    template: &str,
    format: Option<&str>,
    title: &str,
    date: Date,
    draft: bool,
) -> std::result::Result<String, String> {
    let mut lines = template
        .trim_start_matches('\u{feff}')
        .split_inclusive('\n');
    let opening = lines.next().unwrap_or_default();
    let fence = opening.trim();
    let (kind, separator) = match fence {
        "---" => ("yaml", ':'),
        "+++" => ("toml", '='),
        _ => return Err("expected --- or +++ front matter".into()),
    };
    if format.is_some_and(|f| f != kind) {
        return Err(format!("stub uses {kind} front matter; omit --format"));
    }
    let mut output = opening.to_owned();
    let mut fields = [
        (
            "title",
            Some(serde_json::to_string(title).map_err(|e| e.to_string())?),
        ),
        ("date", Some(date.to_string())),
        ("draft", Some(draft.to_string())),
    ];
    while let Some(line) = lines.next() {
        if line.trim() == fence {
            if let Some((key, _)) = fields.iter().find(|(_, value)| value.is_some()) {
                return Err(format!("missing placeholder for {key}"));
            }
            output.push_str(line);
            output.extend(lines);
            return Ok(output);
        }
        let (key, value) = line.split_once(separator).unwrap_or_default();
        if let Some((name, slot)) = fields.iter_mut().find(|(name, _)| *name == key.trim_end()) {
            let token = format!("{{{{ {name} }}}}");
            let Some(replacement) = slot.take().filter(|_| value.trim() == token) else {
                return Err(format!(
                    "expected {token} exactly once as the value of {name}"
                ));
            };
            output.push_str(&line.replacen(&token, &replacement, 1));
        } else if line.contains("{{") {
            return Err(format!(
                "unsupported placeholder: {}. Only these top-level fields take placeholders: {}",
                line.trim(),
                fields.map(|(name, _)| name).join(", ")
            ));
        } else {
            output.push_str(line);
        }
    }
    Err("unclosed front matter".into())
}

fn validate_segment(value: &str, flag: &str) -> Result<()> {
    if !valid_slug(value) || value.slug() != value {
        return Err(BuildError::InvalidArgument(format!(
            "invalid {flag} segment {value:?}. {}",
            slug_hint(value)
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
    proposed: &crate::plan::OutputPaths,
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
        let owner = other.strip_prefix(base).unwrap_or(other).display();
        if let Some(origin) = proposed.conflicting_origin(&existing) {
            return Err(BuildError::content(
                path,
                format!(
                    "{origin} conflicts with slug {slug:?} in {owner}. Choose another slug or change the alias"
                ),
            ));
        }
        for alias in matter.aliases {
            if let Some(origin) = proposed.conflicting_origin(&output_path(&alias)?.1) {
                return Err(BuildError::content(
                    path,
                    format!("{origin} conflicts with alias {alias:?} in {owner}"),
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ContentRepository;
    use clap::Parser;

    #[test]
    fn typed_stubs_preserve_the_body_and_do_not_expand_titles() {
        #[derive(serde::Serialize, serde::Deserialize)]
        struct Recipe {
            servings: u32,
        }
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path();
        let c = MarkdownCollection::new("recipes").front_matter::<Recipe>();
        let stub = base.join("resources/stubs/russet/recipes.md");
        fs::create_dir_all(stub.parent().unwrap()).unwrap();
        let title = "A: \"B\" #1 {{ draft }}";
        let args = [title, "--slug", "bread", "--publish"];
        assert!(
            make(base, &c, &args)
                .unwrap_err()
                .to_string()
                .contains("recipes.md")
        );
        let template = "---\ntitle: {{ title }}\ndate: {{ date }}\ndraft: {{ draft }}\nservings: 4\n---\n## {{ title }}\n";
        for bad in [
            template.replace("4", "many"),
            template.replace("{{ draft }}", "true"),
            template.replace("{{ title }}", "{{ author }}"),
            template.replace("servings: 4", "servings: 4\nslug: other"),
            template.replace("servings: 4", "servings: 4\ndraft: false"),
        ] {
            fs::write(&stub, bad).unwrap();
            assert!(make(base, &c, &args).is_err());
        }
        fs::write(
            &stub,
            template.replace("servings: 4", "author: {{ author }}"),
        )
        .unwrap();
        let error = make(base, &c, &args).unwrap_err().to_string();
        assert!(error.contains("title, date, draft"), "{error}");
        fs::write(&stub, template).unwrap();
        assert!(make(base, &c, &["Bread", "--format", "toml"]).is_err());
        assert!(!base.join("content").exists());
        make(base, &c, &args).unwrap();
        let repo = ContentRepository::discover(base, RussetConfig::default().collection(c), false)
            .unwrap();
        let post = repo.find("recipes", "bread").unwrap();
        assert_eq!(post.title, title);
        assert_eq!(post.markdown, "## {{ title }}\n");
        assert_eq!(post.data.get::<Recipe>().unwrap().servings, 4);
    }

    #[test]
    fn toml_stubs_require_a_top_level_draft_in_both_modes() {
        let temp = tempfile::tempdir().unwrap();
        let c = MarkdownCollection::new("posts");
        let stub = temp.path().join("resources/stubs/russet/posts.md");
        fs::create_dir_all(stub.parent().unwrap()).unwrap();
        let nested =
            "+++\ntitle = {{ title }}\ndate = {{ date }}\n[metadata]\ndraft = {{ draft }}\n+++\n";
        fs::write(&stub, nested).unwrap();
        for args in [&["Draft"][..], &["Live", "--publish"]] {
            let error = make(temp.path(), &c, args).unwrap_err();
            assert!(error.to_string().contains("top-level boolean draft"));
        }
        assert!(!temp.path().join("content").exists());
        fs::write(stub, nested.replace("[metadata]\n", "")).unwrap();
        make(temp.path(), &c, &["Live", "--publish"]).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn permissions_match_a_regular_source_file() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let (path, _) = make(temp.path(), &MarkdownCollection::new("posts"), &["New"]).unwrap();
        let path = temp.path().join(path);
        let other = path.with_file_name("manual.md");
        fs::write(&other, "").unwrap();
        let mode = |p| fs::metadata(p).unwrap().permissions().mode();
        assert_eq!(mode(path), mode(other));
    }

    #[test]
    fn concurrent_creators_cannot_claim_the_same_url() {
        for (left, right) in [
            (&["Race"][..], &["Race"][..]),
            (&["Race", "--path", "a"], &["Race", "--path", "b"]),
            (&["Race"], &["Race", "--bundle"]),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let c = MarkdownCollection::new("posts");
            let start = std::sync::Barrier::new(2);
            let create = |args: &[&str]| {
                start.wait();
                make(temp.path(), &c, args)
            };
            std::thread::scope(|scope| {
                let other = scope.spawn(|| create(left));
                let result = create(right);
                let other = other.join().unwrap();
                assert_ne!(result.is_ok(), other.is_ok(), "{result:?} {other:?}");
            });
            let repo = ContentRepository::discover(
                temp.path(),
                RussetConfig::default().collection(c),
                true,
            )
            .unwrap();
            assert_eq!(repo.entries("posts").len(), 1);
        }
    }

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
        for (slug, hint) in [
            ("Not_Canonical", r#"Try "not-canonical""#),
            ("!!!", "Use lowercase ASCII letters, numbers or hyphens"),
        ] {
            let error = make(temp.path(), &c, &["Hello", "--slug", slug]).unwrap_err();
            assert!(error.to_string().contains(hint), "{error}");
        }
        assert!(!temp.path().join("content").exists());
    }

    #[test]
    fn aliases_reserve_paths_before_writing_a_new_entry() {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path();
        let c = MarkdownCollection::new("posts");
        let (path, _) = make(base, &c, &["First"]).unwrap();
        fs::write(
            base.join(path),
            "---\ntitle: First\ndraft: true\naliases: [/posts/OLD/, /posts/%61rchive/]\n---\n",
        )
        .unwrap();
        for title in ["Old", "Archive"] {
            let error = make(base, &c, &[title, "--publish"])
                .unwrap_err()
                .to_string();
            assert!(
                error.contains("first.md") && error.contains("alias"),
                "{error}"
            );
        }
        assert_eq!(fs::read_dir(base.join("content/posts")).unwrap().count(), 1);
    }

    #[test]
    fn stub_aliases_cannot_replace_existing_or_new_outputs() {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path();
        let c = MarkdownCollection::new("posts");
        make(base, &c, &["First"]).unwrap();
        let stub = base.join("resources/stubs/russet/posts.md");
        fs::create_dir_all(stub.parent().unwrap()).unwrap();
        for aliases in ["/posts/first/", "/posts/new/", "/old/, /old/index.html"] {
            fs::write(&stub, format!("---\ntitle: {{{{ title }}}}\ndate: {{{{ date }}}}\ndraft: {{{{ draft }}}}\naliases: [{aliases}]\n---\n")).unwrap();
            assert!(make(base, &c, &["New"]).is_err(), "{aliases}");
            assert!(!base.join("content/posts/new.md").exists());
        }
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
