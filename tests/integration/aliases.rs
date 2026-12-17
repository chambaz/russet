use super::*;

#[tokio::test]
async fn aliases_reuse_redirects_and_only_publish_visible_entries() {
    let tmp = tempfile::tempdir().unwrap();
    write_files(
        tmp.path(),
        &[
            (
                "content/blog/guide.md",
                "---\ntitle: Guide\nslug: start\naliases: [/quick, /intro.html]\ndate: 2025-01-01\n---\n## Setup\n\n[Old bookmark](/quick/#setup)",
            ),
            (
                "content/blog/later.md",
                "+++\ntitle = 'Later'\ndraft = true\naliases = ['/private/']\n+++\n",
            ),
        ],
    );
    let app = site(tmp.path(), "https://example.com/sub", |config| {
        config
            .collection(
                MarkdownCollection::new("blog")
                    .permalink("/notes/{slug}/")
                    .feed(Feed::atom("/atom.xml")),
            )
            .search(russet::Search::new("/search.json"));
    });
    let report = build(&app).await.unwrap();
    for (url, file) in [
        ("/quick/", "_site/quick/index.html"),
        ("/intro.html", "_site/intro.html"),
    ] {
        let target = report
            .targets
            .iter()
            .find(|t| t.canonical_path == url)
            .unwrap();
        assert_eq!(target.redirect.as_deref(), Some("/sub/notes/start/"));
        assert!(target.noindex);
        assert_eq!(target.source.to_string(), "alias:blog");
        let html = read(tmp.path(), file);
        assert!(html.contains(r#"href="/sub/notes/start/""#));
        assert!(html.contains("location.search") && html.contains("location.hash"));
    }
    let sitemap = read(tmp.path(), "_site/sitemap.xml");
    assert_eq!(sitemap.matches("<loc>").count(), 1);
    assert!(sitemap.contains("https://example.com/sub/notes/start/"));
    let search: Vec<serde_json::Value> =
        serde_json::from_str(&read(tmp.path(), "_site/search.json")).unwrap();
    assert_eq!(search.len(), 1);
    assert_eq!(
        read(tmp.path(), "_site/atom.xml")
            .matches("<entry>")
            .count(),
        1
    );
    assert!(!tmp.path().join("_site/private").exists());
    BuildService
        .build(&app, &BuildOptions::default().with_drafts(true))
        .await
        .unwrap();
    assert!(read(tmp.path(), "_site-drafts/private/index.html").contains("/sub/notes/later/"));
}

#[tokio::test]
async fn aliases_cannot_replace_other_outputs() {
    for aliases in ["/blog/guide/", "/old, /OLD/", "/about", "/asset.html"] {
        let tmp = tempfile::tempdir().unwrap();
        write_files(
            tmp.path(),
            &[
                (
                    "content/blog/guide.md",
                    &format!("---\ntitle: Guide\naliases: [{aliases}]\n---\n"),
                ),
                ("public/asset.html", "existing"),
            ],
        );
        let app = site(tmp.path(), "https://example.com", |config| {
            config
                .collection(MarkdownCollection::new("blog"))
                .export_routes(true);
        });
        let error = build(&app).await.unwrap_err().to_string();
        assert!(
            error.contains("output collision") && error.contains("alias:blog"),
            "{aliases}: {error}"
        );
    }
}

#[tokio::test]
async fn invalid_aliases_name_the_source_even_in_unpublished_entries() {
    for aliases in [
        "'/old'",
        "['relative']",
        "['//host/']",
        "['/old?x']",
        "['/old#x']",
        "['/%2e%2e/']",
        "['/404.html']",
        "['/feed.xml']",
    ] {
        let tmp = tempfile::tempdir().unwrap();
        write_post(
            tmp.path(),
            "draft.md",
            &format!("title: Draft\ndraft: true\naliases: {aliases}"),
        );
        let error = build(&application(tmp.path(), &[], true))
            .await
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("draft.md") && error.contains("alias"),
            "{aliases}: {error}"
        );
    }
}
