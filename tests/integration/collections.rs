use super::*;

#[cfg(feature = "inertia")]
#[laravel::http::middleware]
async fn reject_web(_: Request, _: laravel::http::Next) -> laravel::Result<Response> {
    Err(laravel::abort(403))
}

#[cfg(feature = "inertia")]
#[tokio::test]
async fn inertia_feeds_and_dedicated_downloads_skip_web_middleware() {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join("content/blog/post");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("index.md"),
        "---\ntitle: Post\ndate: 2026-01-01\n---\n[Download](PACKING)",
    )
    .unwrap();
    fs::write(folder.join("PACKING"), "List").unwrap();
    let app = Application::configure()
        .for_testing(temp.path())
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>().inertia(true).collection(
                MarkdownCollection::new("blog")
                    .inertia("Post")
                    .feed("/rss.xml"),
            );
        })
        .with_middleware(|m, _| {
            m.web(|web| {
                web.append(reject_web);
            });
        })
        .create();
    app.get("/blog/post/").await.assert_status(403);
    app.get("/blog/post/PACKING").await.assert_ok();
    let feed = app.get("/rss.xml").await;
    feed.assert_ok();
    assert!(feed.text().contains("/blog/post/PACKING&quot;"));
}

fn blog(base: &Path, files: &[(&str, &str)]) -> Application {
    for (path, content) in files {
        let path = base.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    fs::create_dir_all(base.join("resources/views")).unwrap();
    fs::write(
        base.join("resources/views/list.html"),
        "{% for post in posts %}<a href=\"{{ post.permalink }}\">{{ post.title }}</a>{% endfor %}\
         <p>{{ pagination.page }}/{{ pagination.pages }} of {{ pagination.total }}</p>\
         {% if pagination.previous %}<a rel=\"prev\" href=\"{{ pagination.previous }}\">Newer</a>{% endif %}\
         {% if pagination.next %}<a rel=\"next\" href=\"{{ pagination.next }}\">Older</a>{% endif %}",
    )
    .unwrap();
    fs::write(
        base.join("resources/views/post.html"),
        "<link rel=\"canonical\" href=\"{{ site.url }}{{ page.permalink }}\"><h1>{{ page.title }}</h1><p>{{ page.data.author }}, {{ page.reading_time }} min</p>\
         {% for h in page.toc %}<a href=\"#{{ h.id }}\">{{ h.title }}</a>{% endfor %}{{ content }}\
         <div data-base-path=\"{{ site.base_path }}\"></div>\
         <footer>{{ \"Made with **care**\" | markdown(inline=true) }}</footer>",
    )
    .unwrap();
    Application::configure()
        .for_testing(base)
        .with_env("APP_URL", "https://example.com/site")
        .with_env("APP_NAME", "Example")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            let config = c.section_mut::<RussetConfig>();
            #[cfg(feature = "highlighting")]
            config.syntax_highlighting(russet::Highlighting::light_dark(
                "github-light",
                "github-dark",
            ));
            config.collection(
                MarkdownCollection::new("writing")
                    .front_matter::<Post>()
                    .template("post")
                    .index("/writing/", "list")
                    .paginate(2)
                    .feed(Feed::atom("/writing/atom.xml").title("Writing"))
                    .feed("/rss.xml"),
            );
        })
        .create()
}

#[derive(serde::Deserialize, serde::Serialize)]
struct Post {
    author: String,
}

fn post(day: u32) -> String {
    format!(
        "---\ntitle: Post {day}\ndate: 2020-01-{day:02}\nauthor: Adam\n---\n## Part one\n\nText.\n"
    )
}

#[tokio::test]
async fn collections_paginate_bundle_files_highlight_code_and_publish_feeds() {
    let t = tempfile::tempdir().unwrap();
    let essay = "---\ntitle: Essay\ndate: 2020-02-01\nauthor: Adam\n---\n## Setup\n\n![Chart](chart.png)\n\n```rust\nfn main() {}\n```\n";
    let app = blog(
        t.path(),
        &[
            ("content/writing/one.md", &post(1)),
            ("content/writing/two.md", &post(2)),
            ("content/writing/three.md", &post(3)),
            ("content/writing/essay/index.md", essay),
            ("content/writing/essay/chart.png", "png"),
        ],
    );
    let report = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    let paths: Vec<_> = report
        .targets
        .iter()
        .map(|t| (t.canonical_path.as_str(), t.source.to_string()))
        .collect();
    assert_eq!(
        paths,
        [
            ("/rss.xml", "feed:writing".to_owned()),
            ("/writing/", "collection:writing".to_owned()),
            ("/writing/atom.xml", "feed:writing".to_owned()),
            ("/writing/essay/", "markdown:writing".to_owned()),
            ("/writing/essay/chart.png", "file:writing".to_owned()),
            ("/writing/one/", "markdown:writing".to_owned()),
            ("/writing/page/1/", "collection:writing".to_owned()),
            ("/writing/page/2/", "collection:writing".to_owned()),
            ("/writing/three/", "markdown:writing".to_owned()),
            ("/writing/two/", "markdown:writing".to_owned()),
        ]
    );
    assert!(report.broken_links.is_empty(), "{:?}", report.broken_links);

    let first = read(t.path(), "_site/writing/index.html");
    assert!(first.contains(r#"<a href="/site/writing/essay/">Essay</a><a href="/site/writing/three/">Post 3</a><p>1/2 of 4</p>"#), "{first}");
    assert!(
        first.contains(r#"<a rel="next" href="/site/writing/page/2/">"#),
        "{first}"
    );
    let second = read(t.path(), "_site/writing/page/2/index.html");
    assert!(second.contains("Post 2") && second.contains("Post 1") && second.contains("2/2"));
    assert!(
        second.contains(r#"<a rel="prev" href="/site/writing/">"#),
        "{second}"
    );

    let essay = read(t.path(), "_site/writing/essay/index.html");
    for expected in [
        r#"<link rel="canonical" href="https://example.com/site/writing/essay/">"#,
        "<p>Adam, 1 min</p>",
        r##"<a href="#setup">Setup</a>"##,
        r#"<h2 id="setup">"#,
        r#"<img src="/site/writing/essay/chart.png" alt="Chart" />"#,
        #[cfg(feature = "highlighting")]
        "light-dark(",
        "<footer>Made with <strong>care</strong></footer>",
        r#"data-base-path="/site/""#,
    ] {
        assert!(essay.contains(expected), "{expected}\n{essay}");
    }
    assert_eq!(read(t.path(), "_site/writing/essay/chart.png"), "png");

    let atom = read(t.path(), "_site/writing/atom.xml");
    assert!(atom.contains("<title>Writing</title>"), "{atom}");
    assert!(
        atom.contains("<id>https://example.com/site/writing/essay/</id>"),
        "{atom}"
    );
    assert!(
        atom.contains("src=&quot;https://example.com/site/writing/essay/chart.png&quot;"),
        "{atom}"
    );
    let first = report
        .targets
        .iter()
        .find(|t| t.canonical_path == "/writing/page/1/")
        .unwrap();
    assert_eq!(first.redirect.as_deref(), Some("/site/writing/"));
    assert!(read(t.path(), "_site/rss.xml").contains("<title>Post 3</title>"));
    let sitemap = read(t.path(), "_site/sitemap.xml");
    assert!(sitemap.contains("/site/writing/page/2/") && !sitemap.contains("atom.xml"));
}

#[tokio::test]
async fn collection_routes_serve_the_same_content_without_a_build() {
    let t = tempfile::tempdir().unwrap();
    let app = blog(
        t.path(),
        &[
            ("content/writing/one.md", &post(1)),
            (
                "content/writing/essay/index.md",
                "---\ntitle: Essay\nauthor: A\n---\n",
            ),
            ("content/writing/essay/chart.png", "png"),
        ],
    );
    app.get("/writing/").await.assert_ok();
    app.get("/writing/page/2").await.assert_status(404);
    app.get("/writing/page/1").await.assert_status(301);
    let file = app.get("/writing/essay/chart.png").await;
    file.assert_ok().assert_header("content-type", "image/png");
    app.get("/writing/essay/missing.png")
        .await
        .assert_status(404);
    let feed = app.get("/writing/atom.xml").await;
    feed.assert_ok()
        .assert_header("content-type", "application/atom+xml; charset=utf-8");
    assert!(feed.text().contains("Post 1"));
}

#[tokio::test]
async fn a_file_that_does_not_match_the_front_matter_type_fails_the_build() {
    let t = tempfile::tempdir().unwrap();
    let app = blog(
        t.path(),
        &[("content/writing/bad.md", "---\ntitle: Bad\n---\n")],
    );
    let error = BuildService
        .check(&app, &BuildOptions::default())
        .await
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("bad.md") && error.contains("missing field `author`"),
        "{error}"
    );
}

#[tokio::test]
async fn path_collections_serve_nested_pages_and_bundle_files() {
    let t = tempfile::tempdir().unwrap();
    for (path, content) in [
        (
            "content/docs/cli/install.md",
            "---\ntitle: Install\n---\nSee [the map](/docs/guides/map/).",
        ),
        (
            "content/docs/guides/map/index.md",
            "---\ntitle: Map\n---\n![Map](map.png)",
        ),
        ("content/docs/guides/map/map.png", "png"),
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
            c.section_mut::<RussetConfig>().collection(
                MarkdownCollection::new("docs")
                    .permalink("/docs/{path}/")
                    .index("/docs/", "russet::collection"),
            );
        })
        .create();
    app.get("/docs/cli/install/").await.assert_ok();
    app.get("/docs/cli/install").await.assert_ok();
    app.get("/docs/guides/map/map.png")
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
    app.get("/docs/guides/missing/").await.assert_status(404);
    app.get("/docs/").await.assert_ok();

    let report = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    let paths: Vec<_> = report
        .targets
        .iter()
        .map(|t| t.canonical_path.as_str())
        .collect();
    assert_eq!(
        paths,
        [
            "/docs/",
            "/docs/cli/install/",
            "/docs/guides/map/",
            "/docs/guides/map/map.png"
        ]
    );
    assert!(report.broken_links.is_empty(), "{:?}", report.broken_links);
    assert!(
        read(t.path(), "_site/docs/guides/map/index.html")
            .contains(r#"src="/docs/guides/map/map.png""#)
    );
}

#[tokio::test]
async fn bundle_files_can_have_any_safe_name() {
    let t = tempfile::tempdir().unwrap();
    for (path, content) in [
        (
            "content/blog/trip/index.md",
            "---\ntitle: Trip\n---\n![Photo](My%20Photo@2x.png)",
        ),
        ("content/blog/trip/My Photo@2x.png", "png"),
    ] {
        let path = t.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    let app = application(t.path(), &[], true);
    app.get("/blog/trip/My%20Photo%402x.png").await.assert_ok();
    let report = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert_eq!(read(t.path(), "_site/blog/trip/My Photo@2x.png"), "png");
    assert!(report.broken_links.is_empty(), "{:?}", report.broken_links);
    assert!(
        report
            .targets
            .iter()
            .any(|t| t.canonical_path == "/blog/trip/My%20Photo%402x.png")
    );
}

#[tokio::test]
async fn a_root_index_publishes_the_start_of_a_path_collection() {
    let t = tempfile::tempdir().unwrap();
    for (path, content) in [
        (
            "content/docs/index.md",
            "---\ntitle: Welcome\n---\nSee [install](/docs/install/).",
        ),
        ("content/docs/install.md", "---\ntitle: Install\n---\n"),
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
                .collection(MarkdownCollection::new("docs").permalink("/docs/{path}/"));
        })
        .create();
    assert!(app.get("/docs/").await.text().contains("Welcome"));
    let report = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert!(read(t.path(), "_site/docs/index.html").contains("Welcome"));
    assert!(report.broken_links.is_empty(), "{:?}", report.broken_links);
}

#[tokio::test]
async fn the_root_entry_of_a_path_collection_publishes_its_files() {
    let t = tempfile::tempdir().unwrap();
    write_files(
        t.path(),
        &[
            (
                "content/docs/index.md",
                "---\ntitle: Welcome\n---\n![Diagram](diagram.png)",
            ),
            ("content/docs/diagram.png", "png"),
        ],
    );
    let app = docs(t.path(), false);
    app.get("/docs/diagram.png")
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
    let report = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert_eq!(read(t.path(), "_site/docs/diagram.png"), "png");
    assert!(report.broken_links.is_empty(), "{:?}", report.broken_links);
}

#[tokio::test]
async fn a_draft_root_entry_is_left_out_with_export_routes() {
    let t = tempfile::tempdir().unwrap();
    write_files(
        t.path(),
        &[
            (
                "content/docs/index.md",
                "---\ntitle: Welcome\ndraft: true\n---\n",
            ),
            ("content/docs/install.md", "---\ntitle: Install\n---\n"),
        ],
    );
    let report = BuildService
        .build(&docs(t.path(), true), &BuildOptions::default())
        .await
        .unwrap();
    let pages: Vec<_> = report
        .targets
        .iter()
        .map(|t| t.canonical_path.as_str())
        .collect();
    assert_eq!(pages, ["/docs/install/"]);
    let drafts = BuildOptions::default().with_drafts(true);
    let report = BuildService
        .check(&docs(t.path(), true), &drafts)
        .await
        .unwrap();
    assert!(report.targets.iter().any(|t| t.canonical_path == "/docs/"));
}

#[tokio::test]
async fn default_listing_links_all_pages() {
    for size in 0..=4 {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path();
        fs::create_dir_all(base.join("content/blog")).unwrap();
        for n in 0..size {
            write_post(base, &format!("post-{n}.md"), "title: Article");
        }
        let app = Application::configure()
            .for_testing(base)
            .with_providers(|p| {
                p.add(RussetServiceProvider);
            })
            .with_config(|c, _| {
                c.section_mut::<RussetConfig>().collection(
                    MarkdownCollection::new("blog")
                        .index("/blog/", "russet::collection")
                        .paginate(1),
                );
            })
            .create();
        BuildService
            .build(&app, &BuildOptions::default())
            .await
            .unwrap();
        for page in 1..=size.max(1) {
            let path = if page == 1 {
                "_site/blog/index.html".into()
            } else {
                format!("_site/blog/page/{page}/index.html")
            };
            let html = read(base, &path);
            assert_eq!(html.contains("rel=\"prev\""), page > 1);
            assert_eq!(html.contains("rel=\"next\""), page < size);
            assert_eq!(html.contains("<nav"), size > 1);
        }
    }
}

#[tokio::test]
async fn indexed_queries_preserve_order_and_distinct_membership() {
    let t = tempfile::tempdir().unwrap();
    for i in 0..60 {
        write_post(
            t.path(),
            &format!("article-{i}.md"),
            &format!(
                "title: Post {i}\ndate: 2020-01-{:02}\ntags: [common, common, tag-{}]\ndraft: {}",
                i % 28 + 1,
                i % 7,
                i % 11 == 0
            ),
        );
    }
    let app = Application::configure()
        .for_testing(t.path())
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>()
                .collection(MarkdownCollection::new("blog").taxonomy("tags"));
        })
        .create();
    app.boot().await.unwrap();
    let repo = app.resolve::<ContentRepository>().await;
    assert_eq!(repo.all().len(), 54);
    for e in repo.all() {
        assert!(std::ptr::eq(repo.find("blog", &e.slug).unwrap(), e));
    }
    for term in repo.terms("blog", "tags") {
        let expected = repo
            .all()
            .iter()
            .filter(|e| e.tags.contains(&term.name))
            .map(|e| &e.slug)
            .collect::<Vec<_>>();
        for entries in [
            repo.tagged("blog", &term.name),
            repo.term_entries("blog", "tags", &term.slug),
        ] {
            assert_eq!(
                entries.iter().map(|e| &e.slug).collect::<Vec<_>>(),
                expected
            );
        }
    }
    assert!(repo.entries("missing").is_empty());
    assert!(repo.find("missing", "article-1").is_none());
}

#[tokio::test]
async fn bundle_files_are_copied_whatever_their_size_and_hidden_content_is_skipped() {
    let t = tempfile::tempdir().unwrap();
    write_files(
        t.path(),
        &[
            (
                "content/docs/guide/index.md",
                "---\ntitle: Guide\n---\n[Video](talk.bin)\n",
            ),
            ("content/docs/.obsidian/workspace.md", "not an entry"),
        ],
    );
    let video = vec![7u8; 4096];
    fs::write(t.path().join("content/docs/guide/talk.bin"), &video).unwrap();
    let app = Application::configure()
        .for_testing(t.path())
        .with_env("APP_URL", "https://example.com")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>()
                .max_body(1024)
                .collection(MarkdownCollection::new("docs").permalink("/docs/{path}/"));
        })
        .create();
    let report = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert_eq!(report.targets.len(), 2, "{:?}", report.targets);
    assert_eq!(
        fs::read(t.path().join("_site/docs/guide/talk.bin")).unwrap(),
        video
    );
}

#[tokio::test]
async fn nested_assets_belong_to_the_nearest_bundle() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path();
    write_files(
        base,
        &[
            (
                "content/blog/post/index.md",
                "---\ntitle: Post\n---\n![A](images/a.png)",
            ),
            ("content/blog/post/images/a.png", "A"),
            (
                "content/blog/post/child/index.md",
                "---\ntitle: Later\ndraft: true\n---\n",
            ),
            ("content/blog/post/child/images/b.png", "B"),
        ],
    );
    let app = application(base, &[], true);
    BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert_eq!(read(base, "_site/blog/post/images/a.png"), "A");
    assert!(!base.join("_site/blog/post/child/images/b.png").exists());
    app.get("/blog/post/images/a.png").await.assert_status(200);
}

#[tokio::test]
async fn editorial_context_works_on_routes_entries_and_listings() {
    let root = tempfile::tempdir().unwrap();
    let base = root.path();
    write_files(
        base,
        &[
            ("data/brand.toml", "name='Ada'"),
            ("data/team/one.json", r#"{"id":1}"#),
            ("data/nav.yml", "- Work"),
            (
                "content/blog/_index.md",
                "---\ntitle: Essays\n---\n**Intro**",
            ),
            (
                "content/blog/one.md",
                "---\ntitle: One\ntags: [Rust]\n---\nHi",
            ),
            (
                "content/blog/draft.md",
                "---\ntitle: Draft\ndraft: true\n---\nHidden",
            ),
            (
                "resources/views/home.html",
                r#"{{ current.kind }} {{ data.brand.name }} {{ data.team.one.id }} {{ data.nav[0] }} {{ entries("blog",limit=1)[0].title }} {{ entry("blog","one").title }} {{ tagged("blog","Rust")|length }} {{ section("blog").title }} {{ terms("blog","tags")[0].name }}"#,
            ),
            (
                "resources/views/list.html",
                "{{ current.kind }} {{ current.title }} {{ section.content|safe }}",
            ),
            (
                "resources/views/show.html",
                "{{ current.kind }} {{ current.url }} {{ current.title }}",
            ),
        ],
    );
    let app = Application::configure()
        .for_testing(base)
        .with_env("APP_URL", "https://example.com/sub")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>().route("/").collection(
                MarkdownCollection::new("blog")
                    .template("show")
                    .index("/blog/", "list")
                    .taxonomy("tags"),
            );
        })
        .with_routing(|r, _| {
            r.routes(|r| {
                r.get("/", || async { view("home", ()) });
            });
        })
        .create();
    BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert!(read(base, "_site/index.html").contains("route Ada 1 Work One One 1 Essays Rust"));
    assert!(
        read(base, "_site/blog/index.html").contains("collection Essays <p><strong>Intro</strong>")
    );
    assert!(
        read(base, "_site/blog/one/index.html").contains("entry https://example.com/blog/one/ One")
    );
    fs::write(base.join("data/brand.json"), "{}").unwrap();
    assert!(
        BuildService
            .build(&app, &BuildOptions::default())
            .await
            .unwrap_err()
            .to_string()
            .contains("duplicate data key")
    );
}

#[cfg(feature = "highlighting")]
#[tokio::test]
async fn metadata_assets_and_class_themes_work_below_a_prefix() {
    let t = tempfile::tempdir().unwrap();
    write_files(
        t.path(),
        &[
            ("public/a.css", "abc"),
            ("public/photo.jpg", "jpg"),
            (
                "content/blog/post.md",
                "---\ntitle: Hello\ndate: 2020-01-01\n---\n```rust\nfn main(){}\n```",
            ),
            (
                "resources/views/show.html",
                r#"<head>{{ seo() }}<link rel="stylesheet" href="{{ asset_url('a.css',fingerprint=true) }}"></head>{{ seo.title }}{{ content }}"#,
            ),
        ],
    );
    let app = site(t.path(), "https://example.com/sub", |c| {
        c.seo(
            russet::Seo::new()
                .title("Site")
                .image("/photo.jpg")
                .description("A & B"),
        )
        .syntax_highlighting(russet::Highlighting::classes("github-light", "github-dark"))
        .collection(MarkdownCollection::new("blog").template("show"));
    });
    BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    let html = read(t.path(), "_site/blog/post/index.html");
    for expected in [
        "Hello - Site",
        "A &amp; B",
        "https://example.com/sub/blog/post/",
        "/sub/a.css?v=ba7816bf8f01cfea4141",
        "class=\"rs-",
        "article:published_time",
    ] {
        assert!(html.contains(expected), "{expected}: {html}");
    }
    assert!(!html.contains("style="));
    assert!(!html.contains("/sub/sub/"));
    for theme in ["light", "dark"] {
        assert!(read(t.path(), &format!("_site/giallo-{theme}.css")).contains("rs-"));
    }
}

#[tokio::test]
async fn search_uses_public_fields_and_excludes_drafts_and_opt_out() {
    let t = tempfile::tempdir().unwrap();
    write_files(
        t.path(),
        &[
            (
                "content/blog/a.md",
                "---\ntitle: A\nprivate: omit\n---\n## Topic\n\n**Good** [link](https://example.net).\n\nA micro**service** and `foo`bar.\n\nNext![arrow](https://example.net/x.png)step[^1]here.\n\n[^1]: Note",
            ),
            ("content/blog/b.md", "---\ntitle: B\nsearch: false\n---\n"),
            ("content/blog/c.md", "---\ntitle: C\ndraft: true\n---\n"),
        ],
    );
    let app = site(t.path(), "https://example.com/docs", |c| {
        c.search(russet::Search::new("/search.json").collection("blog"))
            .collection(MarkdownCollection::new("blog"));
    });
    BuildService
        .build(&app, &BuildOptions::default().with_drafts(true))
        .await
        .unwrap();
    let raw = read(t.path(), "_site-drafts/search.json");
    let docs: Vec<serde_json::Value> = serde_json::from_str(&raw).unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0]["url"], "/docs/blog/a/");
    assert_eq!(
        docs[0]["content"],
        "Topic Good link. A microservice and foobar. Next arrow step here. Note"
    );
    assert!(!raw.contains("omit"));
}

#[cfg(feature = "images")]
#[tokio::test]
async fn listing_images_use_the_supplied_bundle_and_never_substitute_public_files() {
    for (a, b, public) in [(2, 4, 6), (6, 2, 4), (4, 6, 2)] {
        let t = tempfile::tempdir().unwrap();
        let base = t.path();
        write_files(
            base,
            &[
                (
                    "resources/views/cards.html",
                    r#"{% for post in posts %}{{ resize_image(entry=post,path="media/a.png",width=8).height }};{% endfor %}{{ resize_image(path="/media/a.png",width=8).height }}"#,
                ),
                ("resources/views/article.html", "{{ page.title }}"),
            ],
        );
        for (dir, height) in [
            ("content/blog/a", a),
            ("content/blog/b", b),
            ("public", public),
        ] {
            let dir = base.join(dir);
            fs::create_dir_all(dir.join("media")).unwrap();
            image::RgbImage::new(8, height)
                .save(dir.join("media/a.png"))
                .unwrap();
        }
        write_post(base, "a/index.md", "title: A");
        write_post(base, "b/index.md", "title: B");
        let app = site(base, "https://example.com", |c| {
            c.collection(
                MarkdownCollection::new("blog")
                    .index("/blog/", "cards")
                    .template("article"),
            );
        });
        build(&app).await.unwrap();
        assert_eq!(
            read(base, "_site/blog/index.html"),
            format!("{a};{b};{public}")
        );
        fs::remove_file(base.join("content/blog/b/media/a.png")).unwrap();
        let err = build(&app).await.unwrap_err();
        assert!(err.to_string().contains("render /blog:"), "{err}");
        assert_eq!(
            read(base, "_site/blog/index.html"),
            format!("{a};{b};{public}")
        );
    }
}

#[cfg(feature = "images")]
#[tokio::test]
async fn variants_follow_source_content_and_publish_only_current_files() {
    let t = tempfile::tempdir().unwrap();
    let base = t.path();
    write_files(
        base,
        &[
            ("content/blog/post/index.md", "---\ntitle: Post\n---\n"),
            (
                "resources/views/post.html",
                r#"{% set a=resize_image(path="cover.png",width=8) %}<a href="{{ a.url }}"><img src="{{ a.url }}" width="{{ a.width }}" height="{{ a.height }}"></a>
 {% set b=resize_image(path="cover.png",width=3,height=3,mode="crop",format="jpeg",quality=92) %}<img src="{{ b.url }}">
 {% set c=resize_image(path="cover.png",width=10,height=2,format="png") %}<img src="{{ c.url }}">"#,
            ),
        ],
    );
    let cover = base.join("content/blog/post/cover.png");
    image::RgbImage::new(12, 6).save(&cover).unwrap();
    let app = site(base, "https://example.com/sub", |c| {
        c.crawl(true)
            .collection(MarkdownCollection::new("blog").template("post"));
    });
    let build = || async {
        BuildService
            .build(&app, &BuildOptions::default())
            .await
            .unwrap();
        read(base, "_site/blog/post/index.html")
    };
    let first = build().await;
    assert!(first.contains(r#"width="8" height="4""#));
    assert!(first.contains("/sub/_russet/images/"));
    let folder = base.join("_site/_russet/images");
    let paths: Vec<_> = fs::read_dir(&folder)
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect();
    assert_eq!(paths.len(), 3);
    for p in &paths {
        let size = match p.extension().unwrap().to_str().unwrap() {
            "jpeg" => (3, 3),
            "webp" => (8, 4),
            _ => (4, 2),
        };
        assert_eq!(image::image_dimensions(p).unwrap(), size);
    }
    assert_eq!(first, build().await);
    image::RgbImage::new(14, 7).save(&cover).unwrap();
    assert_ne!(first, build().await);
    assert!(paths.iter().all(|p| !p.exists()));
}

#[tokio::test]
async fn a_sibling_page_does_not_shadow_files_in_the_parent_bundle() {
    let temp = tempfile::tempdir().unwrap();
    write_files(
        temp.path(),
        &[
            ("content/docs/index.md", "---\ntitle: Docs\n---\n"),
            ("content/docs/guide.md", "---\ntitle: Guide\n---\n"),
            ("content/docs/guide/logo.png", "logo"),
            (
                "content/docs/demo.html",
                "<a href='missing.html'>Missing</a>",
            ),
        ],
    );
    let app = docs(temp.path(), false);
    assert_eq!(
        app.get("/docs/guide/logo.png").await.assert_ok().text(),
        "logo"
    );
    let report = BuildService
        .check(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert_eq!(report.broken_links.len(), 1);
    assert_eq!(report.broken_links[0].path, "/docs/missing.html");
    fs::write(
        temp.path().join("content/docs/demo.html"),
        "<img src='guide/logo.png'>",
    )
    .unwrap();
    BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert_eq!(read(temp.path(), "_site/docs/guide/logo.png"), "logo");
}

#[tokio::test]
async fn a_template_error_names_the_view_and_the_content_file() {
    for slug in ["one", "second-post", "v2"] {
        let temp = tempfile::tempdir().unwrap();
        write_post(temp.path(), &format!("{slug}.md"), "title: One");
        write_files(
            temp.path(),
            &[("resources/views/broken.html", "{{ page.title | missing }}")],
        );
        let app = site(temp.path(), "https://example.com", |c| {
            c.collection(MarkdownCollection::new("blog").template("broken"));
        });
        for error in [
            check(&app).await.unwrap_err(),
            build(&app).await.unwrap_err(),
        ] {
            let message = error.to_string();
            assert!(
                message.contains(&format!("/blog/{slug}"))
                    && message.contains(&format!("{slug}.md: template broken")),
                "{message}"
            );
            assert!(!temp.path().join("_site").exists());
        }
    }
}
