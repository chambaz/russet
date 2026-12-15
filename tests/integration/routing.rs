use super::*;

#[tokio::test]
async fn unacceptable_responses_fail_with_context() {
    let t = tempfile::tempdir().unwrap();
    for (path, expected) in [
        ("/missing", "404"),
        ("/failure", "500"),
        ("/json", "text/html"),
    ] {
        let app = application(t.path(), &[path], false);
        let error = BuildService
            .build(&app, &BuildOptions::default())
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains(path) && error.contains(expected), "{error}");
        assert!(!t.path().join("_site").exists());
    }
}

#[tokio::test]
async fn limits_apply_to_route_body_and_time() {
    let t = tempfile::tempdir().unwrap();
    let app = Application::configure()
        .for_testing(t.path())
        .with_env("APP_URL", "https://example.com")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            let c = c.section_mut::<RussetConfig>();
            c.route("/slow");
            c.timeout(std::time::Duration::from_millis(5));
        })
        .with_routing(|r, _| {
            r.routes(|r| {
                r.get("/slow", || async {
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    Html::raw("Slow")
                });
            });
        })
        .create();
    assert!(
        BuildService
            .build(&app, &BuildOptions::default())
            .await
            .unwrap_err()
            .to_string()
            .contains("timeout")
    );
    let app = Application::configure()
        .for_testing(t.path())
        .with_env("APP_URL", "https://example.com")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            let c = c.section_mut::<RussetConfig>();
            c.route("/large");
            c.max_body(4);
        })
        .with_routing(|r, _| {
            r.routes(|r| {
                r.get("/large", || async { Html::raw("larger than four bytes") });
            });
        })
        .create();
    assert!(
        BuildService
            .build(&app, &BuildOptions::default())
            .await
            .unwrap_err()
            .to_string()
            .contains("response body")
    );
}

#[tokio::test]
async fn files_redirects_and_the_not_found_page_are_exported() {
    let t = tempfile::tempdir().unwrap();
    let app = site(t.path(), "https://example.com", |c| {
        c.fail_on_broken_links(false)
            .route("/robots.txt")
            .route("/feed.json")
            .route("/old")
            .route("/404.html");
    });
    let report = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert_eq!(read(t.path(), "_site/robots.txt"), "User-agent: *");
    assert_eq!(read(t.path(), "_site/feed.json"), r#"["a","b"]"#);
    assert!(t.path().join("_site/404.html").is_file());
    let redirect = read(t.path(), "_site/old/index.html");
    assert!(
        redirect.contains(r#"content="0; url=/about/""#),
        "{redirect}"
    );
    let old = report
        .targets
        .iter()
        .find(|t| t.canonical_path == "/old/")
        .unwrap();
    assert_eq!(old.redirect.as_deref(), Some("/about/"));
    let sitemap = read(t.path(), "_site/sitemap.xml");
    assert!(!sitemap.contains("<loc>"), "no HTML pages: {sitemap}");
    assert!(read(t.path(), "_site/.russet-manifest.json").contains(r#""redirect""#));
}

#[tokio::test]
async fn export_routes_publishes_every_route_without_parameters() {
    let t = tempfile::tempdir().unwrap();
    let app = site(t.path(), "https://example.com", |c| {
        c.export_routes(true).route("/about");
    });
    let report = BuildService
        .check(&app, &BuildOptions::default())
        .await
        .unwrap();
    let pages: Vec<_> = report
        .targets
        .iter()
        .map(|t| (t.canonical_path.as_str(), t.source.to_string()))
        .collect();
    assert_eq!(
        pages,
        [
            ("/", "registered".to_owned()),
            ("/about/", "route".to_owned()),
            ("/feed.json", "registered".to_owned()),
            ("/lonely/", "registered".to_owned()),
            ("/old/", "registered".to_owned()),
            ("/robots.txt", "registered".to_owned()),
            ("/team/", "registered".to_owned()),
        ]
    );
    let old = report
        .targets
        .iter()
        .find(|t| t.canonical_path == "/old/")
        .unwrap();
    assert_eq!(old.redirect.as_deref(), Some("/about/"));
}

#[tokio::test]
async fn export_routes_does_not_repeat_collection_pages() {
    let t = tempfile::tempdir().unwrap();
    write_post(t.path(), "one.md", "title: One");
    let app = Application::configure()
        .for_testing(t.path())
        .with_env("APP_URL", "https://example.com")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>()
                .export_routes(true)
                .collection(
                    MarkdownCollection::new("blog")
                        .index("/blog/", "russet::collection")
                        .feed("/blog/rss.xml"),
                );
        })
        .create();
    let report = BuildService
        .check(&app, &BuildOptions::default())
        .await
        .unwrap();
    let pages: Vec<_> = report
        .targets
        .iter()
        .map(|t| t.canonical_path.as_str())
        .collect();
    assert_eq!(pages, ["/blog/", "/blog/one/", "/blog/rss.xml"]);
}

#[tokio::test]
async fn export_routes_publishes_reserved_characters_and_fails_on_an_unsafe_route() {
    let t = tempfile::tempdir().unwrap();
    let with_route = |path: &'static str| {
        Application::configure()
            .for_testing(t.path())
            .with_env("APP_URL", "https://example.com")
            .with_providers(|p| {
                p.add(RussetServiceProvider);
            })
            .with_config(|c, _| {
                c.section_mut::<RussetConfig>().export_routes(true);
            })
            .with_routing(move |r, _| {
                r.routes(move |r| {
                    r.get(path, || async { Html::raw("<h1>Profile</h1>") });
                });
            })
            .create()
    };
    let app = with_route("/@adam");
    let report = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert!(
        report.targets.iter().any(|t| t.canonical_path == "/@adam/"),
        "{:?}",
        report.targets
    );
    assert!(read(t.path(), "_site/@adam/index.html").contains("Profile"));

    // A route that the build cannot publish fails the check, and names the route.
    let app = with_route("/a\"b");
    let error = BuildService
        .check(&app, &BuildOptions::default())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("/a\"b"), "{error}");
}

#[tokio::test]
async fn export_routes_keeps_an_application_route_at_the_root_of_a_path_collection() {
    let t = tempfile::tempdir().unwrap();
    write_files(
        t.path(),
        &[("content/docs/install.md", "---\ntitle: Install\n---\n")],
    );
    let app = Application::configure()
        .for_testing(t.path())
        .with_env("APP_URL", "https://example.com")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>()
                .export_routes(true)
                .collection(MarkdownCollection::new("docs").permalink("/docs/{path}/"));
        })
        .with_routing(|r, _| {
            r.routes(|r| {
                r.permanent_redirect("/docs/", "/docs/install/");
            });
        })
        .create();
    let report = BuildService
        .check(&app, &BuildOptions::default())
        .await
        .unwrap();
    let docs = report
        .targets
        .iter()
        .find(|t| t.canonical_path == "/docs/")
        .expect("the redirect at /docs/ is exported");
    assert_eq!(docs.redirect.as_deref(), Some("/docs/install/"));
}

#[tokio::test]
async fn an_application_handler_cannot_impersonate_a_markdown_entry() {
    for automatic in [true, false] {
        let t = tempfile::tempdir().unwrap();
        write_post(t.path(), "hello.md", "title: Article");
        let app = Application::configure()
            .for_testing(t.path())
            .with_providers(|p| {
                p.add(RussetServiceProvider);
            })
            .with_config(move |c, _| {
                c.section_mut::<RussetConfig>()
                    .export_routes(automatic)
                    .collection(MarkdownCollection::new("blog"));
            })
            .with_routing(|r, _| {
                r.routes(|r| {
                    r.get("/blog/hello", || async { Html::raw("Other page") });
                });
            })
            .create();
        let options = BuildOptions::default();
        for error in [
            BuildService.check(&app, &options).await,
            BuildService.build(&app, &options).await,
        ] {
            let message = error.unwrap_err().to_string();
            assert!(
                message.contains("/blog/hello") && message.contains("hello.md"),
                "{message}"
            );
        }
        assert!(!t.path().join("_site").exists());
    }
}

#[tokio::test]
async fn overlaps_handlers_and_keeps_request_views_isolated() {
    let t = tempfile::tempdir().unwrap();
    write_files(
        t.path(),
        &[("resources/views/path.html", "{{ current.path }}")],
    );
    let barrier = std::sync::Arc::new(tokio::sync::Barrier::new(2));
    let app = Application::configure()
        .for_testing(t.path())
        .with_env("APP_URL", "https://example.com")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>()
                .render_concurrency(2)
                .timeout(std::time::Duration::from_secs(3))
                .route("/b")
                .route("/a");
        })
        .with_routing(move |r, _| {
            r.routes(move |r| {
                r.get("/{slug}", move || {
                    let gate = barrier.clone();
                    async move {
                        gate.wait().await;
                        view("path", ())
                    }
                });
            });
        })
        .create();
    let result = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert_eq!(result.targets[0].canonical_path, "/a/");
    for name in ["a", "b"] {
        assert_eq!(
            read(t.path(), &format!("_site/{name}/index.html")).trim_end_matches('/'),
            format!("/{name}")
        );
    }
}

#[tokio::test]
async fn an_invalid_configuration_stops_the_application_at_boot() {
    let temp = tempfile::tempdir().unwrap();
    for path in ["no-leading-slash", "/a//b", "/a%2Fb", "/NUL.txt"] {
        let app = site(temp.path(), "https://example.com", move |config| {
            config.route(path);
        });
        let error = app.boot().await.unwrap_err().to_string();
        assert!(error.contains(path), "{error}");
    }
    for url in [
        "example.org",
        "https://example.org?q=x",
        "https://example.org/#fragment",
    ] {
        let app = site(temp.path(), url, |_| {});
        assert!(
            app.boot()
                .await
                .unwrap_err()
                .to_string()
                .contains("APP_URL")
        );
    }
}
