use super::*;

/// A blog with tags, and categories at `/topics/` with their own views.
fn tagged_blog(base: &Path, per_page: usize) -> Application {
    write_files(
        base,
        &[
            (
                "resources/views/topics.html",
                "{% for term in terms %}<a href=\"{{ term.permalink }}\">{{ term.name }} ({{ term.count }})</a>{% endfor %}",
            ),
            (
                "resources/views/tagged-post.html",
                "{% for tag in page.terms.tags %}<a href=\"{{ tag.permalink }}\">{{ tag.name }}</a>{% endfor %}",
            ),
            (
                "resources/views/topic.html",
                "<h1>{{ taxonomy }}: {{ term.name }}</h1>{% for post in posts %}<a href=\"{{ post.permalink }}\">{{ post.title }}</a>{% endfor %}",
            ),
        ],
    );
    Application::configure()
        .for_testing(base)
        .with_env("APP_URL", "https://example.com")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(move |c, _| {
            c.section_mut::<RussetConfig>().collection(
                MarkdownCollection::new("blog")
                    .template("tagged-post")
                    .index("/blog/", "russet::collection")
                    .paginate(per_page)
                    .taxonomy("tags")
                    .taxonomy(
                        Taxonomy::new("categories")
                            .path("/topics/")
                            .views("topics", "topic"),
                    ),
            );
        })
        .create()
}

#[tokio::test]
async fn taxonomies_publish_a_list_of_terms_and_a_page_for_each_term() {
    let t = tempfile::tempdir().unwrap();
    write_post(
        t.path(),
        "one.md",
        "title: One\ndate: 2020-01-01\ntags: [Rust, Laravel Rust]\ncategories: [Notes]",
    );
    write_post(
        t.path(),
        "two.md",
        "title: Two\ndate: 2020-01-02\ntags: [Rust, Café]",
    );
    write_post(
        t.path(),
        "draft.md",
        "title: Draft\ndate: 2020-01-03\ndraft: true\ntags: [Secret]",
    );
    let app = tagged_blog(t.path(), 1);

    // The server serves the same pages.
    let tags = app.get("/tags/").await.assert_ok().text();
    assert!(
        tags.contains("Laravel Rust") && tags.contains("Rust"),
        "{tags}"
    );
    assert!(!tags.contains("Secret"), "{tags}");
    let rust = app.get("/tags/rust/").await.assert_ok().text();
    assert!(rust.contains("Two") && !rust.contains(">One<"), "{rust}");
    let topics = app.get("/topics/").await.assert_ok().text();
    assert!(
        topics.contains(r#"<a href="/topics/notes/">Notes (1)</a>"#),
        "{topics}"
    );
    let notes = app.get("/topics/notes/").await.assert_ok().text();
    assert!(notes.contains("<h1>categories: Notes</h1>"), "{notes}");
    app.get("/tags/secret/").await.assert_status(404);
    let one = app.get("/blog/one/").await.assert_ok().text();
    assert!(
        one.contains(
            r#"<a href="/tags/rust/">Rust</a><a href="/tags/laravel-rust/">Laravel Rust</a>"#
        ),
        "{one}"
    );
    app.get("/tags/missing/").await.assert_status(404);

    let report = BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    assert!(report.broken_links.is_empty(), "{:?}", report.broken_links);
    let pages: Vec<_> = report
        .targets
        .iter()
        .filter(|t| t.source.to_string().starts_with("taxonomy"))
        .map(|t| (t.canonical_path.as_str(), t.redirect.as_deref()))
        .collect();
    assert_eq!(
        pages,
        [
            ("/tags/", None),
            ("/tags/caf%C3%A9/", None),
            ("/tags/caf%C3%A9/page/1/", Some("/tags/caf%C3%A9/")),
            ("/tags/laravel-rust/", None),
            ("/tags/laravel-rust/page/1/", Some("/tags/laravel-rust/")),
            ("/tags/rust/", None),
            ("/tags/rust/page/1/", Some("/tags/rust/")),
            ("/tags/rust/page/2/", None),
            ("/topics/", None),
            ("/topics/notes/", None),
            ("/topics/notes/page/1/", Some("/topics/notes/")),
        ]
    );
    assert!(read(t.path(), "_site/tags/rust/page/2/index.html").contains("One"));
    assert!(read(t.path(), "_site/tags/café/index.html").contains("Two"));
    assert!(read(t.path(), "_site/sitemap.xml").contains("https://example.com/tags/rust/"));
}

#[tokio::test]
async fn preview_entries_do_not_change_term_membership_or_publish_new_terms() {
    let t = tempfile::tempdir().unwrap();
    let base = t.path();
    write_post(base, "one.md", "title: One\ntags: Rust\ncategories: Notes");
    write_post(
        base,
        "draft.md",
        "title: Draft\ndraft: true\ntags: [Rust, Secret]\ncategories: Private",
    );
    write_files(
        base,
        &[(
            "content/blog/later.md",
            "+++\ntitle='Later'\ndate=2999-01-01\ntags='Later'\n+++\n",
        )],
    );
    let app = tagged_blog(base, 1);
    let report = BuildService
        .build(&app, &BuildOptions::default().with_drafts(true))
        .await
        .unwrap();
    assert!(report.broken_links.is_empty());
    for slug in ["draft", "later"] {
        assert!(!read(base, &format!("_site-drafts/blog/{slug}/index.html")).contains("/tags/"));
    }
    assert!(read(base, "_site-drafts/topics/index.html").contains("Notes (1)"));
    assert!(read(base, "_site-drafts/tags/rust/index.html").contains("One"));
    let sitemap = read(base, "_site-drafts/sitemap.xml");
    for path in [
        "tags/secret",
        "tags/later",
        "topics/private",
        "tags/rust/page/2",
    ] {
        assert!(!base.join("_site-drafts").join(path).exists(), "{path}");
        assert!(!sitemap.contains(path), "{path}");
    }
}

#[tokio::test]
async fn non_string_taxonomy_values_fail_the_build() {
    let t = tempfile::tempdir().unwrap();
    write_post(t.path(), "one.md", "title: One\ncategories: [Notes, 42]");
    let error = BuildService
        .check(&tagged_blog(t.path(), 10), &BuildOptions::default())
        .await
        .unwrap_err();
    let message = error.to_string();
    assert!(
        message.contains("one.md") && message.contains("categories"),
        "{message}"
    );
}

#[tokio::test]
async fn two_spellings_of_one_term_fail_the_build() {
    let t = tempfile::tempdir().unwrap();
    write_post(t.path(), "one.md", "title: One\ntags: [Rust]");
    write_post(t.path(), "two.md", "title: Two\ntags: [rust]");
    let error = BuildService
        .check(&tagged_blog(t.path(), 10), &BuildOptions::default())
        .await
        .unwrap_err();
    let message = error.to_string();
    assert!(
        message.contains("\"Rust\"")
            && message.contains("\"rust\"")
            && message.contains("/tags/rust/"),
        "{message}"
    );
}

#[tokio::test]
async fn terms_that_cannot_be_file_names_fail_the_build() {
    let t = tempfile::tempdir().unwrap();
    write_post(t.path(), "one.md", "title: One\ntags: [CI/CD]");
    let error = BuildService
        .check(&tagged_blog(t.path(), 10), &BuildOptions::default())
        .await
        .unwrap_err();
    let message = error.to_string();
    assert!(
        message.contains("one.md") && message.contains("\"CI/CD\"") && message.contains("tags"),
        "{message}"
    );
}
