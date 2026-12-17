use super::*;

#[tokio::test]
async fn source_paths_and_permalinks_are_distinct_from_slugs() {
    let tmp = tempfile::tempdir().unwrap();
    write_files(
        tmp.path(),
        &[
            ("articles/index.md", "---\ntitle: Home\n---\n"),
            (
                "articles/guides/Setup.md",
                "---\ntitle: Install\nslug: install\n---\n",
            ),
            (
                "articles/guides/Setup/index.md",
                "---\ntitle: Bundle\nslug: bundle\n---\n",
            ),
            ("articles/tour/index.md", "---\ntitle: Tour\n---\n"),
            (
                "articles/hidden.md",
                "---\ntitle: Draft\ndraft: true\n---\n",
            ),
            ("content/news/one.md", "---\ntitle: News\n---\n"),
        ],
    );
    let app = site(tmp.path(), "https://example.com/sub", |config| {
        config
            .collection(
                MarkdownCollection::new("docs")
                    .directory("articles")
                    .permalink("/manual/{path}/"),
            )
            .collection(MarkdownCollection::new("news"));
    });
    app.boot().await.unwrap();
    let repo = app.resolve::<ContentRepository>().await;
    for (path, slug) in [
        ("", ""),
        ("index.md", ""),
        ("guides/Setup.md", "install"),
        ("guides/Setup/index.md", "bundle"),
        ("tour", "tour"),
    ] {
        let entry = repo.by_path("docs", path).unwrap();
        assert_eq!(entry.slug, slug);
        assert!(std::ptr::eq(
            entry,
            repo.by_permalink(&entry.permalink).unwrap()
        ));
    }
    for path in [
        "guides/Setup",
        "install",
        "hidden.md",
        "../content/news/one.md",
    ] {
        assert!(repo.by_path("docs", path).is_none(), "{path}");
    }
    assert!(repo.by_permalink("/sub/manual/install/").is_none());
    assert!(repo.by_permalink("/manual/hidden/").is_none());
    let news = repo.by_path("news", "one").unwrap();
    assert!(repo.previous(news).is_none() && repo.next(news).is_none());
}

#[tokio::test]
async fn navigation_uses_visible_collection_order_and_shallow_links() {
    let tmp = tempfile::tempdir().unwrap();
    write_files(
        tmp.path(),
        &[
            (
                "content/blog/a.md",
                "---\ntitle: A\ndate: 2025-01-01\n---\n",
            ),
            (
                "content/blog/b.md",
                "---\ntitle: B\ndate: 2025-01-01\ndraft: true\n---\n",
            ),
            (
                "content/blog/c.md",
                "---\ntitle: C\ndate: 2025-01-01\n---\n",
            ),
            (
                "content/blog/end.md",
                "---\ntitle: End\nprivate: secret\n---\n",
            ),
            (
                "content/news/item.md",
                "---\ntitle: News\ndate: 2024-01-01\n---\n",
            ),
            (
                "resources/views/article.html",
                r#"{% if page.previous %}<a href="{{ page.previous.permalink }}">{{ page.previous.title }}</a>{% endif %}{{ page.title }}{% if page.next %}<a href="{{ page.next.permalink }}">{{ page.next.slug }}</a>{{ page.next.data | default("none") }}{% endif %}"#,
            ),
        ],
    );
    let app = site(tmp.path(), "https://example.com/sub", |config| {
        config
            .collection(MarkdownCollection::new("blog").template("article"))
            .collection(MarkdownCollection::new("news"));
    });
    build(&app).await.unwrap();
    let article =
        |dir: &str, slug: &str| read(tmp.path(), &format!("{dir}/blog/{slug}/index.html"));
    assert_eq!(
        article("_site", "a"),
        r#"A<a href="/sub/blog/c/">c</a>none"#
    );
    assert_eq!(
        article("_site", "c"),
        r#"<a href="/sub/blog/a/">A</a>C<a href="/sub/blog/end/">end</a>none"#
    );
    assert_eq!(
        article("_site", "end"),
        r#"<a href="/sub/blog/c/">C</a>End"#
    );
    BuildService
        .build(&app, &BuildOptions::default().with_drafts(true))
        .await
        .unwrap();
    assert_eq!(
        article("_site-drafts", "c"),
        r#"<a href="/sub/blog/b/">B</a>C<a href="/sub/blog/end/">end</a>none"#
    );
}
