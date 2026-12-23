use super::*;

fn catalog(base: &Path, release: &'static str, url: &str) -> Application {
    Application::configure()
        .for_testing(base)
        .with_env("APP_URL", url)
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(move |c, _| {
            c.section_mut::<RussetConfig>()
                .route("/")
                .route("/offer")
                .route("/other")
                .revalidation(release, ["/offer/", "/other/"]);
        })
        .with_routing(|r, _| {
            r.routes(|r| {
                r.get("/", || async { Html::raw(format!("Current: {}", offer())) });
                r.get("/offer", || async {
                    let text = offer();
                    if text.contains("replace") {
                        let base = &laravel::config().app.base_path;
                        fs::rename(base.join("_site"), base.join("old")).unwrap();
                        fs::create_dir(base.join("_site")).unwrap();
                        fs::write(base.join("_site/keep"), "unrelated").unwrap();
                        if text.contains("managed") {
                            fs::copy(
                                base.join("old/.russet-manifest.json"),
                                base.join("_site/.russet-manifest.json"),
                            )
                            .unwrap();
                        }
                    }
                    if text == "interrupt" {
                        // Exit without unwinding in the crash test's child process.
                        std::process::exit(42);
                    }
                    if text == "slow" {
                        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                    }
                    Html::raw(text)
                });
                r.get("/other", || async {
                    let base = &laravel::config().app.base_path;
                    // A second render of this independent route must be observable.
                    fs::File::create_new(base.join("rendered")).unwrap();
                    Html::raw(r#"<a href="/offer/#price">See offer</a>"#)
                });
            });
        })
        .create()
}

fn offer() -> String {
    fs::read_to_string(laravel::config().app.base_path.join("offer")).unwrap()
}

const URL: &str = "https://example.org/store/";

#[tokio::test]
async fn replaced_output_is_never_discarded_even_with_an_identical_manifest() {
    for mode in ["replace", "replace managed"] {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path();
        let app = published(base).await;
        fs::write(base.join("offer"), format!(r#"<p id="price">{mode}</p>"#)).unwrap();
        let error = BuildService.revalidate(&app, "/offer/").await.unwrap_err();
        assert!(
            matches!(
                error,
                BuildError::UnmanagedOutput(_) | BuildError::Publish(_)
            ),
            "{error}"
        );
        assert!(base.join("old").exists(), "{error}");
        assert_eq!(
            fs::read_to_string(base.join("_site/keep")).unwrap(),
            "unrelated"
        );
    }
}

#[cfg(feature = "images")]
#[tokio::test]
async fn reused_pages_keep_both_visible_and_lazy_image_variants() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path();
    write_files(
        base,
        &[(
            "resources/views/gallery.html",
            r#"<img src="{{ resize_image(path="/photo.png",width=8,format="jpeg").url }}"><img data-src="{{ resize_image(path="/photo.png",width=3).url }}">"#,
        )],
    );
    fs::create_dir_all(base.join("public")).unwrap();
    image::RgbImage::new(16, 16)
        .save(base.join("public/photo.png"))
        .unwrap();
    let app = Application::configure()
        .for_testing(base)
        .with_env("APP_URL", URL)
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>()
                .render_concurrency(4)
                .route("/gallery")
                .route("/cards")
                .route("/offer")
                .revalidation("v1", ["/gallery/", "/cards/", "/offer/"]);
        })
        .with_routing(|r, _| {
            r.routes(|r| {
                r.get("/gallery", || async { view("gallery", ()) });
                r.get("/cards", |repo: Inject<ContentRepository>| async move {
                    laravel::task::spawn_blocking(move || {
                        let shared = repo.jpeg_thumbnail("/photo.png", 8).unwrap();
                        let small = repo.jpeg_thumbnail("/photo.png", 4).unwrap();
                        Html::raw(format!(
                            r#"<img data-src="{shared}"><img data-src="{small}">"#
                        ))
                    })
                    .await
                    .unwrap()
                });
                r.get("/offer", || async { Html::raw("Offer") });
            });
        })
        .create();
    BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    let files: Vec<_> = fs::read_dir(base.join("_site/_russet/images"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(files.len(), 3);
    fs::remove_dir_all(base.join("target/russet-images")).unwrap();
    for path in ["/offer/", "/cards/", "/gallery/"] {
        let report = BuildService.revalidate(&app, path).await.unwrap();
        assert!(report.retained_output.is_none());
        assert!(files.iter().all(|p| p.is_file()));
    }
    fs::write(&files[0], "corrupt").unwrap();
    assert!(BuildService.revalidate(&app, "/offer/").await.is_err());
}

#[tokio::test]
async fn process_exit_during_render_preserves_the_site_and_releases_the_lock() {
    const CHILD: &str = "RUSSET_INTERRUPTED_REFRESH_TEST";
    if let Some(dir) = std::env::var_os(CHILD) {
        let app = catalog(Path::new(&dir), "v1", URL);
        BuildService.revalidate(&app, "/offer/").await.unwrap();
        panic!("expected the process to exit in the offer handler");
    }
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path();
    let app = published(base).await;
    let manifest = base.join("_site/.russet-manifest.json");
    let before = fs::read(&manifest).unwrap();
    fs::write(base.join("offer"), "interrupt").unwrap();
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "revalidation::process_exit_during_render_preserves_the_site_and_releases_the_lock",
        ])
        .env(CHILD, base)
        .status()
        .unwrap();
    assert_eq!(child.code(), Some(42));
    assert_eq!(fs::read(&manifest).unwrap(), before);
    assert!(
        fs::read_to_string(base.join("_site/offer/index.html"))
            .unwrap()
            .contains("One")
    );
    fs::write(base.join("offer"), r#"<p id="price">Recovered</p>"#).unwrap();
    BuildService.revalidate(&app, "/offer/").await.unwrap();
}

async fn published(base: &Path) -> Application {
    fs::write(base.join("offer"), r#"<p id="price">One</p>"#).unwrap();
    let app = catalog(base, "v1", URL);
    BuildService
        .build(&app, &BuildOptions::default())
        .await
        .unwrap();
    app
}

#[tokio::test]
async fn refresh_reuses_only_independent_routes_and_checks_incoming_links() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path();
    let app = published(base).await;
    let root = base.join("_site");
    let read = |file: &str| fs::read_to_string(root.join(file)).unwrap();
    let manifest = read(".russet-manifest.json");
    let other = read("other/index.html");
    fs::write(base.join("offer"), "Missing heading").unwrap();
    let impact = BuildService.impact(&app, "/offer/").await.unwrap();
    assert_eq!(impact.rebuild, ["/", "/offer/"]);
    assert_eq!(impact.reuse, ["/other/"]);
    assert_eq!(read(".russet-manifest.json"), manifest);
    assert!(matches!(BuildService.revalidate(&app, "/offer/").await,
        Err(BuildError::BrokenLinks(links)) if links[0].linked_from == "/other/"));
    assert_eq!(read(".russet-manifest.json"), manifest);
    assert!(read("offer/index.html").contains("One"));
    fs::write(
        base.join("offer"),
        r#"<meta name="robots" content="noindex"><h1 id="price">Two</h1>"#,
    )
    .unwrap();
    let report = BuildService.revalidate(&app, "/offer/").await.unwrap();
    assert_eq!(report.targets.len(), 3);
    assert!(read("offer/index.html").contains("Two"));
    assert!(read("index.html").contains("Two"));
    assert_eq!(read("other/index.html"), other);
    assert!(!read("sitemap.xml").contains("/store/offer/"));
    assert_ne!(read(".russet-manifest.json"), manifest);
}

#[tokio::test]
async fn refresh_requires_the_same_release_mount_assets_and_intact_reusable_bytes() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path();
    let app = catalog(base, "v1", URL);
    assert!(BuildService.revalidate(&app, "/offer/").await.is_err());
    let app = published(base).await;
    for path in [
        "/",
        "/offer",
        "/store/offer/",
        "/offer/?q",
        "/%2f",
        "/../offer/",
    ] {
        assert!(BuildService.revalidate(&app, path).await.is_err(), "{path}");
    }
    for app in [
        catalog(base, "v2", URL),
        catalog(base, "v1", "https://example.org/"),
    ] {
        assert!(BuildService.revalidate(&app, "/offer/").await.is_err());
    }
    fs::create_dir_all(base.join("public")).unwrap();
    let asset = base.join("public/main.js");
    fs::write(&asset, "new").unwrap();
    assert!(
        BuildService
            .revalidate(&app, "/offer/")
            .await
            .unwrap_err()
            .to_string()
            .contains("assets")
    );
    fs::remove_file(asset).unwrap();
    let other = base.join("_site/other/index.html");
    fs::write(&other, "Unexpected edit").unwrap();
    assert!(
        BuildService
            .revalidate(&app, "/offer/")
            .await
            .unwrap_err()
            .to_string()
            .contains("/other/")
    );
    fs::remove_file(&other).unwrap();
    std::os::unix::fs::symlink(base.join("offer"), &other).unwrap();
    assert!(matches!(
        BuildService.revalidate(&app, "/offer/").await,
        Err(BuildError::Symlink(_))
    ));
}

#[tokio::test]
async fn interrupted_refresh_holds_the_build_lock_and_leaves_the_previous_site_visible() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path();
    let app = published(base).await;
    fs::write(base.join("offer"), "slow").unwrap();
    {
        let mut pending = std::pin::pin!(BuildService.revalidate(&app, "/offer/"));
        tokio::select! {
            biased;
            result = &mut pending => panic!("unexpected result: {result:?}"),
            _ = tokio::task::yield_now() => {}
        }
        assert!(matches!(
            BuildService.revalidate(&app, "/other/").await,
            Err(BuildError::Locked(_))
        ));
        assert!(matches!(
            BuildService.build(&app, &BuildOptions::default()).await,
            Err(BuildError::Locked(_))
        ));
    }
    assert!(
        fs::read_to_string(base.join("_site/offer/index.html"))
            .unwrap()
            .contains("One")
    );
    fs::write(base.join("offer"), r#"<p id="price">Three</p>"#).unwrap();
    BuildService.revalidate(&app, "/offer/").await.unwrap();
    assert!(
        fs::read_to_string(base.join("_site/offer/index.html"))
            .unwrap()
            .contains("Three")
    );
}
