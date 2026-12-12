use super::*;

#[tokio::test]
async fn hybrid_build_and_rollback() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path();
    fs::create_dir_all(base.join("content/blog")).unwrap();
    fs::create_dir_all(base.join("public/css")).unwrap();
    fs::write(base.join("public/css/site.css"), "body{}").unwrap();
    fs::write(
        base.join("content/blog/hello.md"),
        "+++\ntitle = \"Hello & goodbye\"\ndate = 2020-01-01\n+++\n# Markdown\n",
    )
    .unwrap();
    fs::write(
        base.join("content/blog/draft.md"),
        "---\ntitle: Draft\ndraft: true\n---\nSecret",
    )
    .unwrap();
    let app = application(base, &["/", "/about"], true);
    let report = app
        .scope(async || BuildService.build(&app, &BuildOptions::default()).await)
        .await
        .unwrap();
    let pages: Vec<_> = report
        .targets
        .iter()
        .map(|t| t.canonical_path.as_str())
        .collect();
    assert_eq!(
        pages,
        ["/", "/about/", "/blog/", "/blog/hello/", "/rss.xml"]
    );
    let root = base.join("_site");
    assert!(
        fs::read_to_string(root.join("index.html"))
            .unwrap()
            .contains("Home")
    );
    assert!(
        fs::read_to_string(root.join("blog/hello/index.html"))
            .unwrap()
            .contains(r#"<h1 id="markdown">Markdown</h1>"#)
    );
    assert!(!root.join("blog/draft").exists());
    assert!(root.join("css/site.css").exists());
    assert!(
        fs::read_to_string(root.join("rss.xml"))
            .unwrap()
            .contains("Hello &amp; goodbye")
    );
    assert!(
        fs::read_to_string(root.join("sitemap.xml"))
            .unwrap()
            .contains("https://example.com/blog/hello/")
    );
    let draft_app = application(base, &["/count"], true);
    // Initialize the dynamic repository before exporting drafts; the build must still use
    // its own snapshot for dependency-injected custom handlers.
    let dynamic = draft_app.resolve::<ContentRepository>().await;
    assert_eq!(dynamic.entries("blog").len(), 1);
    BuildService
        .build(&draft_app, &BuildOptions::default().with_drafts(true))
        .await
        .unwrap();
    assert!(base.join("_site-drafts/blog/draft/index.html").exists());
    assert!(
        fs::read_to_string(base.join("_site-drafts/count/index.html"))
            .unwrap()
            .contains("Entries: 2")
    );
    assert!(
        !fs::read_to_string(base.join("_site-drafts/sitemap.xml"))
            .unwrap()
            .contains("/draft/")
    );
    assert!(!root.join("blog/draft").exists());
    let broken = application(base, &["/json"], false);
    assert!(
        broken
            .scope(async || BuildService.build(&broken, &BuildOptions::default()).await)
            .await
            .is_err()
    );
    assert!(root.join("about/index.html").exists());
    let rebuild = application(base, &["/"], false);
    rebuild
        .scope(async || BuildService.build(&rebuild, &BuildOptions::default()).await)
        .await
        .unwrap();
    assert!(!root.join("about").exists());
}
#[tokio::test]
async fn collisions_and_unmanaged_output_are_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path();
    let app = application(base, &["/about", "/about/"], false);
    assert!(
        BuildService
            .check(&app, &BuildOptions::default())
            .await
            .is_err()
    );
    fs::create_dir(base.join("_site")).unwrap();
    fs::write(base.join("_site/keep.txt"), "keep").unwrap();
    let app = application(base, &["/"], false);
    assert!(
        BuildService
            .build(&app, &BuildOptions::default())
            .await
            .is_err()
    );
    assert!(base.join("_site/keep.txt").exists());
}

#[tokio::test]
async fn locked_output_and_asset_conflicts_are_rejected() {
    let t = tempfile::tempdir().unwrap();
    let app = Application::configure()
        .for_testing(t.path())
        .with_env("APP_URL", "https://example.com")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>().route("/slow");
        })
        .with_routing(|r, _| {
            r.routes(|r| {
                r.get("/slow", || async {
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                    Html::raw("Slow")
                });
            });
        })
        .create();
    // Two builds for the same output at the same time: one waits for nothing and fails.
    let options = BuildOptions::default();
    let (first, second) = tokio::join!(
        BuildService.build(&app, &options),
        BuildService.build(&app, &options),
    );
    let errors: Vec<String> = [first, second]
        .into_iter()
        .filter_map(|result| result.err().map(|e| e.to_string()))
        .collect();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("another build"), "{errors:?}");
    let leftovers: Vec<_> = fs::read_dir(t.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(".russet"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
    let app = application(t.path(), &["/"], false);
    fs::create_dir(t.path().join("public")).unwrap();
    fs::write(t.path().join("public/index.html"), "collision").unwrap();
    assert!(
        BuildService
            .check(&app, &BuildOptions::default())
            .await
            .unwrap_err()
            .to_string()
            .contains("collision")
    );
    // The failed check leaves the output of the earlier build.
    assert!(t.path().join("_site/slow/index.html").exists());
    assert!(!t.path().join("_site/index.html").exists());
}

#[cfg(unix)]
#[tokio::test]
async fn symlinked_assets_are_rejected() {
    use std::os::unix::fs::symlink;
    let t = tempfile::tempdir().unwrap();
    fs::create_dir(t.path().join("public")).unwrap();
    fs::write(t.path().join("private.txt"), "private").unwrap();
    symlink(
        t.path().join("private.txt"),
        t.path().join("public/leak.txt"),
    )
    .unwrap();
    let app = application(t.path(), &["/"], false);
    assert!(
        BuildService
            .check(&app, &BuildOptions::default())
            .await
            .unwrap_err()
            .to_string()
            .contains("symlink")
    );
}

#[tokio::test]
async fn a_build_can_fail_on_broken_links_without_changing_the_output() {
    let t = tempfile::tempdir().unwrap();
    let app = site(t.path(), "https://example.com", |c| {
        c.route("/team");
    });
    BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    let app = site(t.path(), "https://example.com", |c| {
        c.route("/about");
    });
    let error = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap_err();
    assert!(
        matches!(&error, BuildError::BrokenLinks(links) if links.iter().any(|l| l.path == "/about/#missing")),
        "{error}"
    );
    assert!(t.path().join("_site/team/index.html").exists());
    assert!(!t.path().join("_site/about").exists());
}
