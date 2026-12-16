use super::*;

#[tokio::test]
async fn production_suggestions_do_not_reveal_unpublished_entries() {
    let temp = tempfile::tempdir().unwrap();
    write_files(
        temp.path(),
        &[
            (
                "content/blog/public.md",
                "---\ntitle: Public\n---\n[Read](/blog/secrett/)",
            ),
            (
                "content/blog/secret.md",
                "---\ntitle: Secret\ndraft: true\n---\n",
            ),
        ],
    );
    let app = app_builder(temp.path(), |c| {
        c.collection(MarkdownCollection::new("blog"));
    })
    .create();
    for drafts in [false, true] {
        let report = BuildService
            .check(&app, &BuildOptions::default().with_drafts(drafts))
            .await
            .unwrap();
        let typo = report
            .broken_links
            .iter()
            .find(|l| l.path == "/blog/secrett/")
            .unwrap();
        assert_eq!(
            typo.suggestion.as_deref(),
            drafts.then_some("/blog/secret/")
        );
    }
}

#[tokio::test]
async fn suggestions_use_published_siblings_and_resolved_fragment_ids() {
    let temp = tempfile::tempdir().unwrap();
    let app = app_builder(temp.path(), |c| {
        c.export_routes(true).ignore_link("/docs/ignored/");
    })
    .with_env("APP_URL", "https://example.com/subsite")
    .with_routing(|r, _| {
        r.routes(|r| {
            r.get("/", || async {
                Html::raw(
                    r##"<a href="/docs/instalation">typo</a>
                <a href="/docs/installation#quickstart">fragment</a>
                <a href="/old#quickstart">alias</a>
                <a href="/old#top">top</a>
                <a href="/docs/ignore">ignored candidate</a>
                <a href="/docs/ignored">ignored</a>
                <a href="/docs/installation.png">image</a>
                <a href="/docs/cart">tie</a>
                <a href="/docs/installation#unknown">distant</a>
                <a href="https://example.org/docs/instalation/">external</a>"##,
                )
            });
            r.get("/docs/installation", || async {
                Html::raw("<h1 id=\"quick-start\">Start</h1>")
            });
            r.get("/docs/card", || async { Html::raw("Card") });
            r.get("/docs/cast", || async { Html::raw("Cast") });
            r.get("/other/instalation", || async { Html::raw("Other") });
            r.permanent_redirect("/old", "/docs/installation");
        });
    })
    .create();
    let report = check(&app).await.unwrap();
    let links: std::collections::BTreeMap<_, _> = report
        .broken_links
        .iter()
        .map(|l| (l.path.as_str(), l.suggestion.as_deref()))
        .collect();
    assert_eq!(links.len(), 7, "{links:?}");
    assert_eq!(links["/docs/instalation/"], Some("/docs/installation/"));
    assert_eq!(
        links["/docs/installation/#quickstart"],
        Some("/docs/installation/#quick-start")
    );
    assert_eq!(links["/old/#quickstart"], Some("/old/#quick-start"));
    assert_eq!(links.values().flatten().count(), 3);
}

#[tokio::test]
async fn preview_only_listing_pages_are_not_indexed_even_without_the_seo_helper() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    write_post(base, "a.md", "title: A");
    write_post(base, "draft.md", "title: Preview\ndraft: true");
    write_files(
        base,
        &[
            (
                "resources/views/listing.html",
                "{% if pagination.page == 2 %}{{ seo(noindex=false) }}{% else %}{{ seo() }}{% endif %}",
            ),
            (
                "resources/views/entry.html",
                "{% set page = none %}{{ seo() }}",
            ),
        ],
    );
    let app = site(base, "https://example.com/prefix", |c| {
        c.collection(
            MarkdownCollection::new("blog")
                .index("/blog/", "listing")
                .paginate(1)
                .template("entry"),
        );
    });
    let options = BuildOptions::default().with_drafts(true);
    BuildService.build(&app, &options).await.unwrap();
    assert!(read(base, "_site-drafts/blog/index.html").contains("canonical"));
    assert!(read(base, "_site-drafts/blog/page/2/index.html").contains("noindex"));
    assert!(read(base, "_site-drafts/blog/draft/index.html").contains("noindex"));
    let plain = site(base, "https://example.com/prefix", |c| {
        c.collection(
            MarkdownCollection::new("blog")
                .index("/blog/", "russet::collection")
                .paginate(1),
        );
    });
    BuildService.build(&plain, &options).await.unwrap();
    let xml = read(base, "_site-drafts/sitemap.xml");
    assert!(xml.contains("/prefix/blog/"));
    assert!(
        !xml.contains("/page/2/") && !xml.contains("/draft/"),
        "{xml}"
    );
}

#[tokio::test]
async fn shared_layouts_can_select_a_collection_and_identify_paginated_titles() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    for name in ["one.md", "two.md"] {
        write_post(base, name, "title: Note\ntags: [Field]");
    }
    write_files(
        base,
        &[
            (
                "resources/views/shared.html",
                r#"{% if current.collection == "blog" %}blog:{{ current.page_number }}{% endif %}{{ seo() }}{{ seo.title }}"#,
            ),
            (
                "resources/views/hidden.html",
                r#"{{ seo(title="Unavailable",noindex=true) }}"#,
            ),
            ("resources/views/error.html", "{{ seo(noindex=false) }}"),
        ],
    );
    let app = Application::configure()
        .for_testing(base)
        .with_env("APP_URL", "https://example.com")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>()
                .seo(russet::Seo::new().title("Atlas").title_separator(" · "))
                .export_routes(true)
                .collection(
                    MarkdownCollection::new("blog")
                        .index("/blog/", "shared")
                        .paginate(1)
                        .taxonomy(Taxonomy::new("tags").views("shared", "shared")),
                );
        })
        .with_routing(|r, _| {
            r.routes(|r| {
                r.get("/", || async { view("shared", ()) });
                r.get("/hidden", || async { view("hidden", ()) });
                r.get("/404.html", || async { view("error", ()).with_status(404) });
                r.fallback(|| async { view("hidden", ()).with_status(404) });
            });
        })
        .create();
    let fallback = app.get("/missing").await.assert_status(404).text();
    assert!(fallback.contains("noindex") && !fallback.contains("canonical"));
    BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert!(!read(base, "_site/index.html").contains("blog:"));
    assert!(read(base, "_site/blog/index.html").contains("blog:1<title>blog · Atlas</title>"));
    for (path, title) in [("blog", "blog"), ("tags/field", "Field")] {
        let html = read(base, &format!("_site/{path}/page/2/index.html"));
        let expected = format!("{title} · Page 2 · Atlas");
        assert!(
            html.contains(&format!("blog:2<title>{expected}</title>")),
            "{html}"
        );
        assert!(html.trim_end().ends_with(&expected));
    }
    assert!(read(base, "_site/404.html").contains("noindex"));
    assert!(!read(base, "_site/sitemap.xml").contains("/hidden/"));
}

#[tokio::test]
async fn application_urls_are_prefixed_once_and_fragments_follow_redirects() {
    let tmp = tempfile::tempdir().unwrap();
    write_files(
        tmp.path(),
        &[
            ("public/a&b.png", "image"),
            (
                "resources/views/start.html",
                r#"{{ seo() }}
            <a href="https://example.com/docs/old#a&amp;b">Go</a>
            <img src="/a&amp;b.png">"#,
            ),
        ],
    );
    let app = Application::configure()
        .for_testing(tmp.path())
        .with_env("APP_URL", "https://example.com/docs")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>().export_routes(true);
        })
        .with_routing(|r, _| {
            r.routes(|r| {
                r.get("/start", || async { view("start", ()) });
                r.permanent_redirect("/docs/old", "/middle");
                r.permanent_redirect("/middle", "/new");
                r.get("/new", || async {
                    Html::raw("<h1 id='a&#38;b'>Title</h1>")
                });
            });
        })
        .create();
    BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    let html = read(tmp.path(), "_site/start/index.html");
    assert!(html.contains("https://example.com/docs/start/"));
    assert!(html.contains("https://example.com/docs/docs/old/#a&amp;b"));
    assert!(html.contains("/docs/a&amp;b.png"));
}

#[tokio::test]
async fn redirects_cannot_cycle_through_index_aliases() {
    let tmp = tempfile::tempdir().unwrap();
    let app = Application::configure()
        .for_testing(tmp.path())
        .with_env("APP_URL", "https://example.com/sub")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>().route("/a").route("/b");
        })
        .with_routing(|r, _| {
            r.routes(|r| {
                r.permanent_redirect("/a", "/b");
                r.permanent_redirect("/b", "/a/index.html");
            });
        })
        .create();
    assert!(matches!(
        BuildService.check(&app, &BuildOptions::default()).await,
        Err(BuildError::RedirectCycle(_))
    ));
}

#[tokio::test]
async fn links_are_rewritten_for_the_prefix_and_broken_links_are_reported() {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir_all(t.path().join("public/css")).unwrap();
    fs::write(t.path().join("public/css/site.css"), "body{}").unwrap();
    let app = site(t.path(), "https://example.com/docs", |c| {
        c.route("/").route("/about").fail_on_broken_links(false);
    });
    let report = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    let home = read(t.path(), "_site/index.html");
    for expected in [
        r#"href="/docs/css/site.css""#,
        r#"href="/docs/about/""#,
        r#"href="https://laravel.com/docs""#,
    ] {
        assert!(home.contains(expected), "{expected}: {home}");
    }
    let about = read(t.path(), "_site/about/index.html");
    for expected in [
        r#"href="/docs/""#,
        r#"href="/docs/team/""#,
        r#"href="/docs/about/?tab=2#top""#,
    ] {
        assert!(about.contains(expected), "{expected}: {about}");
    }
    let broken: Vec<_> = report
        .broken_links
        .iter()
        .map(|link| (link.path.as_str(), link.linked_from.as_str()))
        .collect();
    assert_eq!(
        broken,
        [
            ("/files/guide.pdf", "/"),
            ("/old/", "/"),
            ("/team/", "/about/"),
            ("/about/#missing", "/about/"),
        ]
    );
}

#[tokio::test]
async fn a_crawl_exports_linked_pages_and_fails_on_a_broken_link() {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir_all(t.path().join("public/files")).unwrap();
    fs::write(t.path().join("public/files/guide.pdf"), "pdf").unwrap();
    fs::create_dir_all(t.path().join("public/css")).unwrap();
    fs::write(t.path().join("public/css/site.css"), "body{}").unwrap();
    let app = site(t.path(), "https://example.com", |c| {
        c.route("/").crawl(true);
    });
    let report = BuildService
        .check(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert!(!t.path().join("_site").exists(), "a check does not publish");
    let pages: Vec<_> = report
        .targets
        .iter()
        .map(|t| (t.canonical_path.as_str(), t.source.to_string()))
        .collect();
    assert_eq!(
        pages,
        [
            ("/", "route".to_owned()),
            ("/about/", "crawled".to_owned()),
            ("/old/", "crawled".to_owned()),
            ("/team/", "crawled".to_owned()),
        ]
    );
    let broken: Vec<_> = report
        .broken_links
        .iter()
        .map(|l| l.path.as_str())
        .collect();
    assert_eq!(broken, ["/about/#missing"], "only the missing heading");

    let app = site(t.path(), "https://example.com", |c| {
        c.route("/lonely").crawl(true);
    });
    let error = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("/nowhere (linked from /lonely/)") && error.contains("404"),
        "{error}"
    );
    assert!(!t.path().join("_site").exists());
}

#[tokio::test]
async fn links_to_files_relative_redirects_and_base_urls_resolve_like_a_browser() {
    let t = tempfile::tempdir().unwrap();
    for (path, content) in [
        ("public/LICENSE", "MIT"),
        ("public/manual/diagram.svg", "<svg/>"),
        ("public/files/My Photo.png", "png"),
    ] {
        let path = t.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    let app = Application::configure()
        .for_testing(t.path())
        .with_env("APP_URL", "https://example.com")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>()
                .route("/")
                .route("/about")
                .route("/section/old").fail_on_broken_links(false);
        })
        .with_routing(|r, _| {
            r.routes(|r| {
                r.get("/", || async {
                    Html::raw(r#"<a href="/LICENSE">License</a> <img src="/files/My%20Photo.png"> <img src="/files/Missing%20Photo.png">"#)
                });
                r.get("/about", || async {
                    Html::raw(r#"<head><base href="/manual/"></head><img src="diagram.svg">"#)
                });
                r.get("/section/old", || async {
                    ([(laravel::http::header::LOCATION, "new")], laravel::http::StatusCode::FOUND)
                });
            });
        })
        .create();
    let report = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    let home = read(t.path(), "_site/index.html");
    assert!(home.contains(r#"<a href="/LICENSE">"#), "{home}");
    let broken: Vec<_> = report
        .broken_links
        .iter()
        .map(|l| l.path.as_str())
        .collect();
    // The redirect target is not exported, so the report includes it.
    assert_eq!(broken, ["/files/Missing%20Photo.png", "/section/new/"]);
    assert!(
        read(t.path(), "_site/about/index.html").contains(r#"<img src="/manual/diagram.svg">"#)
    );
    let old = report
        .targets
        .iter()
        .find(|t| t.request_path == "/section/old")
        .unwrap();
    assert_eq!(old.redirect.as_deref(), Some("/section/new/"));
}

#[tokio::test]
async fn check_aliases_feeds_and_responsive_images() {
    let t = tempfile::tempdir().unwrap();
    let base = t.path();
    write_files(
        base,
        &[(
            "content/blog/article.md",
            "---\ntitle: Article\ndate: 2020-01-01\n---\n## Intro\n[Section](#intro) [Query](?mode=print#missing) [Alias](/blog/article/index.html#absent) [Good](/blog/article/index.html#intro) [Encoded](/blog/%61rticle/#intro)\n\n<img srcset=\"data:image/png;base64,AAAA 1x, /missing.png 2x\">",
        )],
    );
    let app = Application::configure()
        .for_testing(base)
        .with_env("APP_URL", "https://example.com/guide")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>()
                .fail_on_broken_links(false)
                .collection(
                    MarkdownCollection::new("blog")
                        .raw_html(true)
                        .feed("/rss.xml")
                        .feed(Feed::atom("/atom.xml")),
                );
        })
        .create();
    let report = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    let links = report
        .broken_links
        .iter()
        .map(|link| link.path.as_str())
        .collect::<Vec<_>>();
    assert_eq!(links.len(), 3, "{links:?}");
    for suffix in ["#missing", "#absent", "/missing.png"] {
        assert!(links.iter().any(|x| x.ends_with(suffix)));
    }
    assert!(
        read(base, "_site/blog/article/index.html")
            .contains("data:image/png;base64,AAAA 1x, /guide/missing.png 2x")
    );
    for feed in ["rss", "atom"] {
        let xml = read(base, &format!("_site/{feed}.xml"));
        for suffix in ["#intro", "?mode=print#missing"] {
            assert!(
                xml.contains(&format!("https://example.com/guide/blog/article/{suffix}")),
                "{xml}"
            );
        }
    }
}

#[tokio::test]
async fn crawl_limits_only_count_new_urls() {
    for pages in [1, 2, 10] {
        for depth in [1, 2, 10] {
            let expected = match (pages, depth) {
                (_, 1) => Some("max_crawl_depth"),
                (1, _) => Some("max_crawl_pages"),
                _ => None,
            };
            let t = tempfile::tempdir().unwrap();
            let app = app_builder(t.path(), move |c| {
                c.route("/")
                    .crawl(true)
                    .max_crawl_pages(pages)
                    .max_crawl_depth(depth);
            })
            .with_routing(|r, _| {
                r.routes(|r| {
                    r.get("/", || async {
                        Html::raw(r#"<a href="/a">A</a><a href="/a/">Again</a>"#)
                    });
                    r.get("/a", || async {
                        Html::raw(r#"<a href="/">Home</a><a href="/b">B</a>"#)
                    });
                    r.get("/b", || async { Html::raw(r#"<a href="/a">Back</a>"#) });
                });
            })
            .create();
            let result = build(&app).await;
            if let Some(name) = expected {
                let e = result.unwrap_err().to_string();
                assert!(
                    e.contains(name) && e.contains("/a/") && e.contains("/b/"),
                    "{e}"
                );
                assert!(!t.path().join("_site").exists());
            } else {
                assert_eq!(result.unwrap().targets.len(), 3);
            }
        }
    }
}

#[tokio::test]
async fn hybrid_exemptions_are_scoped_and_skip_crawling() {
    let root = tempfile::tempdir().unwrap();
    let app = site(root.path(), "https://example.com/docs", |c| {
        c.route("/")
            .crawl(true)
            .ignore_link("/old")
            .ignore_link("/files/guide.pdf")
            .ignore_link_prefix("/about/")
            .ignore_link("/css/site.css");
    });
    let report = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert!(report.broken_links.is_empty());
    assert_eq!(report.targets.len(), 1);
    assert!(read(root.path(), "_site/index.html").contains("/docs/about/"));
}
