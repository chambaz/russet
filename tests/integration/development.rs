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
    assert!(page.text().contains("First") && page.text().contains("/_static/version"));
    let version = app.get("/_static/version").await.text();
    assert_eq!(app.get("/_static/version").await.text(), version);

    write_post(t.path(), "one.md", "title: Changed");
    write_post(t.path(), "two.md", "title: Second");
    let page = app.get("/blog/").await.text();
    assert!(
        page.contains("Changed") && page.contains("Second"),
        "{page}"
    );
    assert_ne!(app.get("/_static/version").await.text(), version);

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
        !built.contains("_static"),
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
        page.contains("First") && !page.contains("_static"),
        "{page}"
    );
    app.get("/_static/version").await.assert_status(404);
    write_post(t.path(), "one.md", "title: Changed");
    assert!(app.get("/blog/").await.text().contains("First"));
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
