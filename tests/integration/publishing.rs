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
    let options = BuildOptions::default();
    let good = site(t.path(), "https://example.com", |c| {
        c.route("/team");
    });
    let output = BuildService.build(&good, &options).await.unwrap().output;
    let snapshot =
        || ["team/index.html", "sitemap.xml", ".russet-manifest.json"].map(|p| read(&output, p));
    let original = snapshot();
    for mount in ["", "/about", "/sub/site"] {
        for (route, missing) in [
            ("/about", "/about/#missing"),
            ("/lonely", "/nowhere/"),
            ("/", "/files/guide.pdf"),
        ] {
            let url = format!("https://example.com{mount}");
            let app = site(t.path(), &url, move |c| {
                c.route(route);
            });
            let checked = BuildService.check(&app, &options).await.unwrap();
            assert!(
                checked.broken_links.iter().any(|l| l.path == missing),
                "{route}"
            );
            assert_eq!(snapshot(), original);
            let error = BuildService.build(&app, &options).await.unwrap_err();
            assert!(
                matches!(error, BuildError::BrokenLinks(ref links) if links == &checked.broken_links),
                "{error}"
            );
            assert_eq!(snapshot(), original);
            assert!(
                !output
                    .join(route.trim_start_matches('/'))
                    .join("index.html")
                    .exists()
            );
        }
    }
}

#[tokio::test]
async fn public_indexes_are_independent_of_preview_and_parallelism() {
    for (prefix, tags) in [
        ("", "Rust"),
        ("/docs", "[Rust]"),
        ("/v2/docs", "[Rust, Rust]"),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let home = format!(
            "\u{feff}---\ntitle: Home\ntags: {tags}\ndate: 2020-01-01T00:30:00+02:00\n---\n## Here\n[Read](Makefile) [Terms](/LICENSE) [Local](?q=1#here)"
        );
        write_files(
            root,
            &[
                ("content/docs/index.md", &home),
                ("content/docs/Makefile", "build"),
                ("content/docs/.hidden/broken.md", "invalid"),
                (
                    "content/docs/child/index.md",
                    "---\ntitle: Child\ndraft: true\ntags: Secret\ndate: 2020-01-02\n---\nDraft",
                ),
                ("content/docs/child/Makefile", "private"),
                (
                    "content/docs/later.md",
                    "---\ntitle: Future\ndate: 2999-01-01\ntags: Secret\n---\n",
                ),
                ("public/LICENSE", "terms"),
            ],
        );
        let origin = format!("https://example.org{prefix}");
        let mut snapshots = Vec::new();
        for (drafts, workers) in [(false, 1), (true, 4), (false, 4)] {
            let app = app_builder(root, move |c| {
                c.export_routes(true)
                    .render_concurrency(workers)
                    .search(russet::Search::new("/search.json").unique_urls(true))
                    .collection(
                        MarkdownCollection::new("docs")
                            .permalink("/docs/{path}/")
                            .index("/archive/", "russet::collection")
                            .paginate(1)
                            .taxonomy("tags")
                            .feed("/rss.xml")
                            .feed(Feed::atom("/atom.xml").title("Updates")),
                    );
            })
            .with_env("APP_URL", &origin)
            .with_env("APP_NAME", "Archive")
            .create();
            let report = BuildService
                .build(&app, &BuildOptions::default().with_drafts(drafts))
                .await
                .unwrap();
            let out = &report.output;
            assert!(report.broken_links.is_empty());
            assert_eq!(read(out, "docs/Makefile"), "build");
            for path in [
                "docs/child/Makefile",
                "docs/child/index.html",
                "docs/later/index.html",
                "archive/page/3/index.html",
            ] {
                assert_eq!(out.join(path).exists(), drafts, "{path}");
            }
            assert!(!out.join("tags/secret").exists());
            let html = read(out, "docs/index.html");
            assert!(html.contains(&format!("href=\"{prefix}/docs/Makefile\"")));
            let atom = read(out, "atom.xml");
            assert!(atom.contains(&format!("<id>{origin}/atom.xml</id>")));
            assert!(atom.contains("<author><name>Archive</name></author>"));
            assert!(atom.contains("2020-01-01T00:00:00Z"));
            for path in ["docs/Makefile", "LICENSE"] {
                assert!(atom.contains(&format!("{origin}/{path}&quot;")), "{atom}");
            }
            let search = read(out, "search.json");
            let docs: Vec<serde_json::Value> = serde_json::from_str(&search).unwrap();
            assert_eq!(docs.len(), 1);
            assert_eq!(docs[0]["url"], format!("{prefix}/docs/"));
            let sitemap = read(out, "sitemap.xml");
            assert!(!sitemap.contains("/page/") && !sitemap.contains("/child/"));
            snapshots.push((
                sitemap,
                search,
                atom,
                read(out, "rss.xml"),
                read(out, "tags/rust/index.html"),
            ));
        }
        assert!(
            snapshots.windows(2).all(|pair| pair[0] == pair[1]),
            "{prefix}"
        );
    }
}

#[tokio::test]
async fn a_late_render_error_keeps_the_previous_site_and_releases_the_lock() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path();
    for n in 0..70 {
        write_post(base, &format!("post-{n}.md"), &format!("title: Post {n}"));
    }
    let good = application(base, &[], true);
    let published = build(&good).await.unwrap();
    let manifest = read(&published.output, ".russet-manifest.json");
    write_post(base, "post-1.md", "title: Replacement");
    // The failing route sorts after all blog entries, while writes may still be in flight.
    let bad = app_builder(base, |c| {
        c.render_concurrency(4)
            .route("/json")
            .collection(MarkdownCollection::new("blog"));
    })
    .with_env("APP_URL", "https://example.com")
    .with_routing(|r, _| {
        r.routes(|r| {
            r.get("/json", || async { Json("no") });
        });
    })
    .create();
    assert!(matches!(build(&bad).await,
        Err(BuildError::Render {path, ..}) if path == "/json"));
    assert_eq!(read(&published.output, ".russet-manifest.json"), manifest);
    assert!(read(&published.output, "blog/post-1/index.html").contains("Post 1"));
    assert!(!fs::read_dir(base).unwrap().any(|e| {
        e.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".russet-staging-")
    }));
    build(&good).await.unwrap();
    assert!(read(&published.output, "blog/post-1/index.html").contains("Replacement"));
}

#[tokio::test]
async fn write_failures_precede_later_render_errors_and_stop_serial_handlers() {
    for (workers, targets) in [(1, 64), (4, 63), (4, 64)] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_owned();
        let app = app_builder(temp.path(), move |c| {
            c.render_concurrency(workers)
                .route("/")
                .route("/a")
                .routes_from("/posts/{slug}", (0..targets - 2).map(|i| i.to_string()));
        })
        .with_routing(move |r, _| {
            let later = root.join("later");
            r.routes(move |r| {
                r.get("/", move || async move {
                    // Force a create_new failure after planning, without a build task
                    // (tasks always select synchronous writes).
                    let stage = fs::read_dir(root)
                        .unwrap()
                        .flatten()
                        .find(|e| {
                            e.file_name()
                                .to_string_lossy()
                                .starts_with(".russet-staging-")
                        })
                        .unwrap()
                        .path();
                    fs::write(stage.join("index.html"), "occupied").unwrap();
                    Html::raw("home")
                });
                r.get("/a", move || async move {
                    fs::write(later, "ran").unwrap();
                    Json("invalid HTML response")
                });
                r.get("/posts/{slug}", || async { Html::raw("unused") });
            });
        })
        .create();
        let error = build(&app).await.unwrap_err();
        assert!(
            matches!(&error, BuildError::File { path, .. } if path == Path::new("index.html")),
            "{error}"
        );
        if workers == 1 {
            assert!(!temp.path().join("later").exists());
        }
        assert!(!temp.path().join("_site").exists());
    }
}
