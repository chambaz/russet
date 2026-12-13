use super::*;

fn dev_site(base: &Path, env: &[(&str, &str)]) -> Application {
    let mut builder = Application::configure()
        .for_testing(base)
        .with_env("APP_URL", "https://example.com")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>()
                .collection(MarkdownCollection::new("blog").index("/blog/", "russet::collection"));
        });
    for (key, value) in env {
        builder = builder.with_env(*key, *value);
    }
    builder.create()
}

#[tokio::test]
async fn in_debug_mode_the_server_reloads_content_and_pages() {
    let t = tempfile::tempdir().unwrap();
    write_post(t.path(), "one.md", "title: First");
    let app = dev_site(t.path(), &[("APP_DEBUG", "true")]);

    let page = app.get("/blog/").await;
    page.assert_ok();
    assert!(page.text().contains("First") && page.text().contains("/_russet/version"));
    let version = app.get("/_russet/version").await.text();
    assert_eq!(app.get("/_russet/version").await.text(), version);

    write_post(t.path(), "one.md", "title: Changed");
    write_post(t.path(), "two.md", "title: Second");
    let page = app.get("/blog/").await.text();
    assert!(
        page.contains("Changed") && page.contains("Second"),
        "{page}"
    );
    assert_ne!(app.get("/_russet/version").await.text(), version);

    write_post(t.path(), "bad.md", "date: 2020-01-01");
    app.get("/blog/").await.assert_status(500);
    fs::remove_file(t.path().join("content/blog/bad.md")).unwrap();
    app.get("/blog/").await.assert_ok();

    BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    let built = read(t.path(), "_site/blog/index.html");
    assert!(
        !built.contains("/_russet/version"),
        "a build has no live reload: {built}"
    );
}

#[tokio::test]
async fn outside_debug_mode_the_content_is_read_once() {
    let t = tempfile::tempdir().unwrap();
    write_post(t.path(), "one.md", "title: First");
    let app = dev_site(t.path(), &[("APP_DEBUG", "false")]);
    let page = app.get("/blog/").await.text();
    assert!(
        page.contains("First") && !page.contains("/_russet/version"),
        "{page}"
    );
    app.get("/_russet/version").await.assert_status(404);
    write_post(t.path(), "one.md", "title: Changed");
    assert!(app.get("/blog/").await.text().contains("First"));
}

#[tokio::test]
async fn unrelated_routes_do_not_depend_on_valid_site_content() {
    let t = tempfile::tempdir().unwrap();
    write_files(
        t.path(),
        &[
            ("content/blog/one.md", "invalid post"),
            ("data/site.toml", "title = 'Notes'"),
            ("resources/views/plain.html", "Plain {{ current.path }}"),
            (
                "resources/views/posts.html",
                "{{ data.site.title }} {{ entries('blog')|length }}",
            ),
        ],
    );
    let app = Application::configure()
        .for_testing(t.path())
        .with_env("APP_DEBUG", "true")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>()
                .collection(MarkdownCollection::new("blog"));
        })
        .with_routing(|r, _| {
            r.routes(|r| {
                r.get("/health", || async { "OK" });
                r.get("/plain", || async { view("plain", ()) });
                r.get("/posts", || async { view("posts", ()) });
            });
        })
        .create();
    for invalid in ["content/blog/one.md", "data/site.toml"] {
        write_files(t.path(), &[(invalid, "invalid")]);
        app.get("/health").await.assert_ok();
        assert!(
            app.get("/plain")
                .await
                .assert_ok()
                .text()
                .contains("Plain /plain")
        );
        app.get("/posts").await.assert_status(500);
        assert!(
            BuildService
                .check(&app, &BuildOptions::default())
                .await
                .is_err()
        );
        write_post(t.path(), "one.md", "title: One");
    }
    write_files(t.path(), &[("data/site.toml", "title = 'Updated'")]);
    assert!(
        app.get("/posts")
            .await
            .assert_ok()
            .text()
            .contains("Updated 1")
    );
}

#[tokio::test]
async fn russet_drafts_shows_drafts_in_the_server_only() {
    let t = tempfile::tempdir().unwrap();
    write_post(t.path(), "draft.md", "title: Draft\ndraft: true");
    let hidden = dev_site(t.path(), &[]);
    hidden.get("/blog/draft/").await.assert_status(404);
    let shown = dev_site(t.path(), &[("RUSSET_DRAFTS", "true")]);
    shown.get("/blog/draft/").await.assert_ok();
    let report = BuildService
        .build(&shown, &BuildOptions::default())
        .await
        .unwrap();
    assert!(
        report
            .targets
            .iter()
            .all(|t| t.canonical_path != "/blog/draft/")
    );
}
