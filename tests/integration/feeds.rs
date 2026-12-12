use super::*;

#[tokio::test]
async fn files_without_an_extension_stay_files_in_bundles_crawls_and_feeds() {
    let t = tempfile::tempdir().unwrap();
    write_files(
        t.path(),
        &[
            ("public/LICENSE", "MIT"),
            (
                "content/blog/tools/index.md",
                "+++\ntitle = \"Tools\"\ndate = 2020-01-01\n+++\nSee [the Makefile](Makefile) and [the license](/LICENSE).",
            ),
            ("content/blog/tools/Makefile", "all:"),
        ],
    );
    let app = Application::configure()
        .for_testing(t.path())
        .with_env("APP_URL", "https://example.com")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>().crawl(true).collection(
                MarkdownCollection::new("blog")
                    .index("/blog/", "russet::collection")
                    .feed("/rss.xml"),
            );
        })
        .create();
    let report = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert!(report.broken_links.is_empty(), "{:?}", report.broken_links);
    assert_eq!(read(t.path(), "_site/blog/tools/Makefile"), "all:");
    assert_eq!(read(t.path(), "_site/LICENSE"), "MIT");
    let page = read(t.path(), "_site/blog/tools/index.html");
    assert!(page.contains(r#"href="/blog/tools/Makefile""#), "{page}");
    assert!(page.contains(r#"href="/LICENSE""#), "{page}");
    let feed = read(t.path(), "_site/rss.xml");
    assert!(feed.contains("https://example.com/LICENSE&quot;"), "{feed}");
    assert!(
        feed.contains("https://example.com/blog/tools/Makefile&quot;"),
        "{feed}"
    );
}

#[tokio::test]
async fn an_atom_feed_names_the_site_as_its_author() {
    let t = tempfile::tempdir().unwrap();
    write_post(t.path(), "one.md", "title: One\ndate: 2020-01-01");
    let app = Application::configure()
        .for_testing(t.path())
        .with_env("APP_URL", "https://example.com")
        .with_env("APP_NAME", "Adam")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>().collection(
                MarkdownCollection::new("blog")
                    .feed(Feed::atom("/blog/atom.xml").title("Adam - Writing"))
                    .feed(Feed::atom("/team.xml").author("The team")),
            );
        })
        .create();
    let blog = app.get("/blog/atom.xml").await.text();
    assert!(blog.contains("<title>Adam - Writing</title>"), "{blog}");
    assert!(
        blog.contains("<author><name>Adam</name></author>"),
        "{blog}"
    );
    let team = app.get("/team.xml").await.text();
    assert!(
        team.contains("<author><name>The team</name></author>"),
        "{team}"
    );
}
