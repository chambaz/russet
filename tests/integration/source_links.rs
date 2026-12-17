use super::*;

#[tokio::test]
async fn email_autolinks_are_not_source_links_even_when_a_filename_matches() {
    let tmp = tempfile::tempdir().unwrap();
    write_files(
        tmp.path(),
        &[
            (
                "content/blog/start.md",
                "---\ntitle: Start\n---\n<team@example.md> [Team](team@example.md)",
            ),
            (
                "content/blog/team@example.md",
                "---\ntitle: Team\nslug: team\n---\n",
            ),
        ],
    );
    build(&application(tmp.path(), &[], true)).await.unwrap();
    let html = read(tmp.path(), "_site/blog/start/index.html");
    assert!(html.contains(r#"href="mailto:team@example.md""#), "{html}");
    assert!(html.contains(r#"href="/blog/team/""#), "{html}");
}

#[tokio::test]
async fn source_links_follow_permalinks_before_mount_and_feed_rewriting() {
    let tmp = tempfile::tempdir().unwrap();
    write_files(
        tmp.path(),
        &[
            (
                "content/blog/from/index.md",
                "---\ntitle: From\ndate: 2025-01-01\n---\n## [Read][doc]\n\n[doc]: ../../docs/My%20Guide.md?mode=all#start\n\n[Bundle](./index.md) [Elsewhere](https://example.net/test.md) `./index.md`",
            ),
            (
                "content/docs/My Guide.md",
                "---\ntitle: Guide\nslug: install\n---\n## Start\n\n[Back](../blog/from/index.md)",
            ),
            (
                "content/blog/_index.md",
                "---\ntitle: Blog\n---\n[From](from/index.md)",
            ),
            ("resources/views/list.html", "{{ section.content | safe }}"),
        ],
    );
    let app = site(tmp.path(), "https://example.com/sub", |config| {
        config
            .collection(
                MarkdownCollection::new("blog")
                    .index("/blog/", "list")
                    .feed(Feed::atom("/feed.xml")),
            )
            .collection(MarkdownCollection::new("docs").permalink("/manual/{slug}/"));
    });
    build(&app).await.unwrap();
    let from = read(tmp.path(), "_site/blog/from/index.html");
    assert!(
        from.contains(r#"href="/sub/manual/install/?mode=all#start""#),
        "{from}"
    );
    assert!(from.contains(r#"href="/sub/blog/from/""#));
    assert!(from.contains("https://example.net/test.md"));
    assert!(from.contains("<code>./index.md</code>"));
    for file in ["_site/manual/install/index.html", "_site/blog/index.html"] {
        assert!(read(tmp.path(), file).contains(r#"href="/sub/blog/from/""#));
    }
    assert!(
        read(tmp.path(), "_site/feed.xml")
            .contains("https://example.com/sub/manual/install/?mode=all#start")
    );
}

#[tokio::test]
async fn only_visible_sources_resolve_and_fragments_are_checked() {
    let tmp = tempfile::tempdir().unwrap();
    write_files(
        tmp.path(),
        &[
            (
                "content/docs/start.md",
                "---\ntitle: Start\n---\n[Draft](hidden.md) [Section](page.md#absent) [Download](sample.md)",
            ),
            (
                "content/docs/hidden.md",
                "---\ntitle: Hidden\ndraft: true\nslug: secret\n---\n",
            ),
            ("content/docs/page.md", "---\ntitle: Page\n---\n"),
            ("public/docs/start/sample.md", "Download"),
        ],
    );
    let app = site(tmp.path(), "https://example.com", |config| {
        config
            .collection(MarkdownCollection::new("docs"))
            .fail_on_broken_links(false);
    });
    let report = build(&app).await.unwrap();
    assert_eq!(report.broken_links.len(), 2);
    assert!(
        report
            .broken_links
            .iter()
            .any(|link| link.path == "/docs/page/#absent")
    );
    let html = read(tmp.path(), "_site/docs/start/index.html");
    assert!(!html.contains("secret"));
    assert!(html.contains("/docs/start/sample.md"));
    let report = BuildService
        .build(&app, &BuildOptions::default().with_drafts(true))
        .await
        .unwrap();
    assert_eq!(report.broken_links.len(), 1);
    assert!(read(tmp.path(), "_site-drafts/docs/start/index.html").contains("/docs/secret/"));
}
