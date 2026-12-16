use super::*;

#[tokio::test]
async fn seo_audit_checks_only_indexable_final_pages_and_does_not_fail_publication() {
    let temp = tempfile::tempdir().unwrap();
    let app = Application::configure()
        .for_testing(temp.path())
        .with_env("APP_URL", "https://example.com/nyc")
        .with_providers(|p| { p.add(RussetServiceProvider); })
        .with_config(|c, _| { c.section_mut::<RussetConfig>().export_routes(true); })
        .with_routing(|r, _| {
            r.routes(|r| {
                r.get("/", || async { Html::raw(r#"<title>A &amp; B</title><link rel="canonical" href="/"><meta name="description" content="Home">"#) });
                r.get("/copy", || async { Html::raw(r#"<title> A   &#38; B </title><link rel="canonical" href="https://example.com/">"#) });
                r.get("/empty", || async { Html::raw("<title> </title><svg><title>Logo</title></svg>") });
                r.get("/private", || async { Html::raw("<meta name=robots content=noindex>") });
                r.permanent_redirect("/old", "/");
            });
        }).create();
    let options = BuildOptions::default();
    assert!(
        BuildService
            .check(&app, &options)
            .await
            .unwrap()
            .seo_warnings
            .is_empty()
    );
    let report = BuildService
        .build(&app, &options.with_seo_audit(true))
        .await
        .unwrap();
    assert_eq!(
        report.seo_warnings,
        [
            "/copy/: missing description",
            "/copy/: duplicate title (also on /)",
            "/copy/: duplicate canonical URL (also on /)",
            "/empty/: missing description",
            "/empty/: missing title",
            "/empty/: missing canonical URL",
        ]
    );
}

#[tokio::test]
async fn inert_template_ids_and_metadata_do_not_affect_links_sitemap_or_seo() {
    let temp = tempfile::tempdir().unwrap();
    let app = Application::configure()
        .for_testing(temp.path())
        .with_env("APP_URL", "https://example.com")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>()
                .export_routes(true)
                .fail_on_broken_links(false);
        })
        .with_routing(|r, _| {
            r.routes(|r| {
                r.get("/", || async {
                    Html::raw(concat!(
                        r#"<title>Home</title>"#,
                        r#"<meta name="description" content="Real home">"#,
                        r#"<link rel="canonical" href="/">"#,
                        r##"<a href="#ghost">Ghost</a>"##,
                        r##"<a href="#legacy">Legacy</a>"##,
                        r##"<a href="#tmpl">Template</a>"##,
                        r#"<template id="tmpl">"#,
                        r#"<title>Inert</title>"#,
                        r#"<div id="ghost"></div>"#,
                        r#"<a name="legacy"></a>"#,
                        r#"<link rel="canonical" href="/inert-meta/">"#,
                        r#"</template>"#,
                    ))
                });
                r.get("/inert-meta", || async {
                    Html::raw(concat!(
                        r#"<svg><link rel="canonical" href="/"><foreignObject><meta name="description" content="SVG description"></foreignObject></svg>"#,
                        r#"<template>"#,
                        r#"<title>Inert only</title>"#,
                        r#"<meta name="robots" content="noindex">"#,
                        r#"<meta name="description" content="Inert description">"#,
                        r#"<link rel="canonical" href="/inert-meta/">"#,
                        r#"</template>"#,
                    ))
                });
            });
        })
        .create();
    let report = BuildService
        .build(&app, &BuildOptions::default().with_seo_audit(true))
        .await
        .unwrap();
    let broken: Vec<_> = report
        .broken_links
        .iter()
        .map(|link| link.path.as_str())
        .collect();
    assert_eq!(broken, ["/#ghost", "/#legacy"]);
    let sitemap = read(temp.path(), "_site/sitemap.xml");
    assert!(sitemap.contains("https://example.com/inert-meta/"));
    assert_eq!(
        report.seo_warnings,
        [
            "/inert-meta/: missing description",
            "/inert-meta/: missing title",
            "/inert-meta/: missing canonical URL",
        ]
    );
}

#[tokio::test]
async fn template_local_fragments_do_not_block_publication() {
    let temp = tempfile::tempdir().unwrap();
    let app = app_builder(temp.path(), |c| {
        c.route("/");
    })
    .with_routing(|r, _| {
        r.routes(|r| {
            r.get("/", || async {
                Html::raw(r##"<template><a href="#panel">Open</a><div id="panel">Content</div></template>"##)
            });
        });
    })
    .create();
    build(&app).await.unwrap();
    assert!(read(temp.path(), "_site/index.html").contains(r##"href="#panel""##));
}

struct SearchRoutes(&'static str);

#[async_trait::async_trait]
impl russet::SearchProvider for SearchRoutes {
    async fn documents(&self) -> laravel::Result<Vec<russet::SearchDocument>> {
        let repo = laravel::resolve::<ContentRepository>().await?;
        let mut doc = russet::SearchDocument::new(
            "routes",
            self.0,
            repo.data()["sky"]["name"].as_str().unwrap(),
        );
        doc.tags.push("star".into());
        Ok(vec![doc])
    }
}

struct DataOnly(bool);

#[async_trait::async_trait]
impl russet::BuildTask for DataOnly {
    fn name(&self) -> &str {
        "data-only"
    }
    fn stage(&self) -> russet::BuildStage {
        russet::BuildStage::AfterRender
    }
    fn modifies_html(&self) -> bool {
        false
    }
    async fn run(&self, ctx: &russet::BuildContext<'_>) -> russet::Result<()> {
        let repo = laravel::resolve::<ContentRepository>().await?;
        assert_eq!(repo.entries("blog").len(), 1);
        if self.0 {
            fs::remove_file(ctx.staging.join("feed.json"))?;
        }
        Ok(())
    }
}

#[tokio::test]
async fn data_tasks_keep_link_checks_draft_snapshot_and_missing_output_checks() {
    let tmp = tempfile::tempdir().unwrap();
    write_post(tmp.path(), "preview.md", "title: Preview\ndraft: true");
    let app = site(tmp.path(), "https://example.com", |c| {
        c.collection(MarkdownCollection::new("blog"))
            .route("/lonely")
            .build_task(DataOnly(false));
    });
    let options = BuildOptions::default().with_drafts(true);
    let report = BuildService.check(&app, &options).await.unwrap();
    assert!(report.broken_links.iter().any(|l| l.path == "/nowhere/"));
    let app = site(tmp.path(), "https://example.com", |c| {
        c.collection(MarkdownCollection::new("blog"))
            .route("/feed.json")
            .build_task(DataOnly(true));
    });
    assert!(
        matches!(BuildService.check(&app, &options).await, Err(BuildError::MissingOutput(path)) if path == "/feed.json")
    );
}

#[tokio::test]
async fn search_appends_route_documents_in_order_on_server_and_export() {
    let t = tempfile::tempdir().unwrap();
    write_post(t.path(), "a.md", "title: A");
    write_files(t.path(), &[("data/sky.toml", "name = 'Sirius'")]);
    let app = site(t.path(), "https://example.com/field", |c| {
        c.collection(MarkdownCollection::new("blog"))
            .search(
                russet::Search::new("/index.json")
                    .collection("blog")
                    .provider(SearchRoutes("/team"))
                    .provider(SearchRoutes("/feed.json")),
            )
            .route("/team")
            .route("/feed.json");
    });
    let live = app.get("/index.json").await.assert_ok().text();
    let docs: Vec<serde_json::Value> = serde_json::from_str(&live).unwrap();
    assert_eq!(docs.len(), 3);
    assert_eq!(docs[0]["url"], "/field/blog/a/");
    assert_eq!(docs[1]["url"], "/field/team/");
    assert_eq!(docs[1]["tags"][0], "star");
    assert_eq!(docs[2]["url"], "/field/feed.json");
    assert_eq!(docs[2]["title"], "Sirius");
    BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert_eq!(read(t.path(), "_site/index.json"), live);
}

#[tokio::test]
async fn search_checks_final_files_without_crawling_provider_urls() {
    let temp = tempfile::tempdir().unwrap();
    write_files(temp.path(), &[("data/sky.toml", "name = 'Sirius'")]);
    let app = site(temp.path(), "https://example.com/field", |c| {
        c.crawl(true).ignore_link("/external").search(
            russet::Search::new("/index.json")
                .provider(SearchRoutes("/team"))
                .provider(SearchRoutes("/external")),
        );
    });
    let report = BuildService
        .check(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert_eq!(report.broken_links.len(), 1);
    assert_eq!(report.broken_links[0].path, "/team/");
    assert_eq!(report.broken_links[0].linked_from, "/index.json");
    assert!(matches!(
        BuildService.build(&app, &BuildOptions::default()).await,
        Err(BuildError::BrokenLinks(_))
    ));
    assert!(!temp.path().join("_site").exists());
}

#[tokio::test]
async fn unique_search_urls_compare_published_paths() {
    let temp = tempfile::tempdir().unwrap();
    write_files(temp.path(), &[("data/sky.toml", "name = 'Sirius'")]);
    let app = site(temp.path(), "https://example.com/field", |c| {
        c.route("/team").search(
            russet::Search::new("/index.json")
                .unique_urls(true)
                .provider(SearchRoutes("/team"))
                .provider(SearchRoutes("/team/")),
        );
    });
    let error = BuildService
        .check(&app, &BuildOptions::default())
        .await
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("duplicate search URL: /field/team/"),
        "{error}"
    );
}

#[tokio::test]
async fn invalid_search_paths_stop_publication() {
    let t = tempfile::tempdir().unwrap();
    write_files(t.path(), &[("data/sky.toml", "name = 'Sirius'")]);
    for path in [
        "//external",
        "/../team",
        "/%2e%2e/team",
        "/team#name",
        "/team?name",
    ] {
        let app = site(t.path(), "https://example.com", move |c| {
            c.search(russet::Search::new("/index.json").provider(SearchRoutes(path)));
        });
        let error = build(&app).await.unwrap_err();
        assert!(error.to_string().contains("/index.json"), "{error}");
        assert!(!t.path().join("_site").exists());
    }
}

#[laravel::http::middleware]
async fn verify_export_request(
    request: Request,
    next: laravel::http::Next,
) -> laravel::Result<Response> {
    if request.header("accept") != Some("text/html") || request.header("cookie").is_some() {
        return Err(laravel::abort(403));
    }
    Ok(next.run(request).await)
}

struct Projects;
#[async_trait::async_trait]
impl russet::RouteProvider for Projects {
    async fn paths(&self, _: &Application) -> russet::Result<Vec<String>> {
        Ok(vec!["/projects/rust".into()])
    }
}
struct AdditionalFile;
#[async_trait::async_trait]
impl russet::BuildTask for AdditionalFile {
    fn name(&self) -> &str {
        "additional-file"
    }
    fn stage(&self) -> russet::BuildStage {
        russet::BuildStage::BeforePublish
    }
    fn modifies_html(&self) -> bool {
        false
    }
    async fn run(&self, context: &russet::BuildContext<'_>) -> russet::Result<()> {
        let greeting = laravel::resolve::<Greeting>().await?;
        assert_eq!(greeting.0, "Injected");
        assert!(context.base.join("Cargo.toml").exists() || context.base.is_dir());
        let name = if context.publishing {
            "extra.txt"
        } else {
            "checked.txt"
        };
        fs::write(context.staging.join(name), "extra")?;
        Ok(())
    }
}
struct Greeting(&'static str);
#[tokio::test]
async fn native_middleware_injection_and_extensions() {
    let t = tempfile::tempdir().unwrap();
    let app = Application::configure()
        .for_testing(t.path())
        .with_env("APP_URL", "https://example.com/docs/")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>()
                .route_provider(Projects)
                .build_task(AdditionalFile);
        })
        .with_services(|s| {
            s.instance(Greeting("Injected"));
        })
        .with_middleware(|m, _| {
            m.append(verify_export_request);
        })
        .with_routing(|r, _| {
            r.routes(|r| {
                r.get(
                    "/projects/{slug}",
                    |Params(slug): Params<String>, greeting: Inject<Greeting>| async move {
                        Html::raw(format!(
                            "<p style='background:url(/extra.txt)'>{} {slug}</p>",
                            greeting.0
                        ))
                    },
                );
            });
        })
        .create();
    let report = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert_eq!(report.targets.len(), 1);
    assert!(
        fs::read_to_string(t.path().join("_site/projects/rust/index.html"))
            .unwrap()
            .contains("Injected rust")
    );
    assert!(t.path().join("_site/extra.txt").exists());
    assert!(
        fs::read_to_string(t.path().join("_site/sitemap.xml"))
            .unwrap()
            .contains("https://example.com/docs/projects/rust/")
    );
}

struct Exclude;
#[async_trait::async_trait]
impl russet::BuildTask for Exclude {
    fn name(&self) -> &str {
        "exclude"
    }
    fn stage(&self) -> russet::BuildStage {
        russet::BuildStage::AfterRender
    }
    async fn run(&self, context: &russet::BuildContext<'_>) -> russet::Result<()> {
        fs::write(
            context.staging.join("lonely/index.html"),
            "<meta name='robots' content='noindex'>",
        )?;
        Ok(())
    }
}

#[tokio::test]
async fn sitemap_and_manifest_use_the_edited_html() {
    let tmp = tempfile::tempdir().unwrap();
    let app = site(tmp.path(), "https://example.org", |c| {
        c.route("/lonely").build_task(Exclude);
    });
    let report = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert!(report.targets[0].noindex);
    assert!(!read(tmp.path(), "_site/sitemap.xml").contains("lonely"));
    assert!(read(tmp.path(), "_site/.russet-manifest.json").contains("\"noindex\": true"));
}

struct ChangeHtml(russet::BuildStage);
#[async_trait::async_trait]
impl russet::BuildTask for ChangeHtml {
    fn name(&self) -> &str {
        "edit-html"
    }
    fn stage(&self) -> russet::BuildStage {
        self.0
    }
    async fn run(&self, context: &russet::BuildContext<'_>) -> russet::Result<()> {
        fs::write(
            context.staging.join("index.html"),
            r#"<a href="/guide/extra.html#new">Updated</a>"#,
        )?;
        fs::write(
            context.staging.join("extra.html"),
            r#"<h2 id="new">New</h2><a href="/guide/#gone">Removed</a><img src="/guide/missing.png">"#,
        )?;
        Ok(())
    }
}

#[tokio::test]
async fn validation_uses_final_html_after_tasks() {
    for stage in [
        russet::BuildStage::AfterRender,
        russet::BuildStage::BeforePublish,
    ] {
        let temp = tempfile::tempdir().unwrap();
        let app = Application::configure()
            .for_testing(temp.path())
            .with_env("APP_URL", "https://example.com/guide")
            .with_providers(|p| {
                p.add(RussetServiceProvider);
            })
            .with_config(move |c, _| {
                c.section_mut::<RussetConfig>()
                    .route("/")
                    .build_task(ChangeHtml(stage));
            })
            .with_routing(|r, _| {
                r.routes(|r| {
                    r.get("/", || async {
                        Html::raw(r#"<h1 id="gone">Old</h1><a href="/old">old link</a>"#)
                    });
                });
            })
            .create();
        let options = BuildOptions::default();
        let report = BuildService.check(&app, &options).await.unwrap();
        assert_eq!(
            report
                .broken_links
                .iter()
                .map(|l| (&*l.linked_from, &*l.path))
                .collect::<Vec<_>>(),
            [("/extra.html", "/missing.png"), ("/extra.html", "/#gone")]
        );
        assert!(matches!(
            BuildService.build(&app, &options).await,
            Err(BuildError::BrokenLinks(_))
        ));
        assert!(!temp.path().join("_site").exists());
    }
}
