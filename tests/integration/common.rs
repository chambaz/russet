use super::*;

pub(super) fn application(base: &Path, routes: &[&str], blog: bool) -> Application {
    let routes = routes.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    Application::configure()
        .for_testing(base)
        .with_env("APP_URL", "https://example.com")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(move |c, _| {
            let c = c.section_mut::<RussetConfig>();
            for route in routes {
                c.route(route);
            }
            if blog {
                c.collection(
                    MarkdownCollection::new("blog")
                        .index("/blog/", "russet::collection")
                        .feed("/rss.xml"),
                );
            }
        })
        .with_routing(|r, _| {
            r.routes(|r| {
                r.get("/", || async { Html::raw("<h1>Home</h1>") });
                r.get("/about", || async { Html::raw("<h1>About</h1>") });
                r.get("/json", || async { Json("no") });
                r.get("/count", |repo: Inject<ContentRepository>| async move {
                    Html::raw(format!("<p>Entries: {}</p>", repo.entries("blog").len()))
                });
                r.get("/redirect", || async { Redirect::to("/about") });
                r.get("/failure", || async { laravel::abort(500) });
            });
        })
        .create()
}

pub(super) fn site(
    base: &Path,
    url: &str,
    configure: impl FnOnce(&mut RussetConfig) + 'static,
) -> Application {
    Application::configure()
        .for_testing(base)
        .with_env("APP_URL", url)
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(move |c, _| configure(c.section_mut::<RussetConfig>()))
        .with_routing(|r, _| {
            r.routes(|r| {
                r.get("/", || async {
                    Html::raw(
                        r#"<link rel="stylesheet" href="/css/site.css"><a href="/about">About</a> <a href="/old">Old</a> <a href="https://laravel.com/docs">External</a> <a href="/files/guide.pdf">Guide</a>"#,
                    )
                });
                r.get("/about", || async {
                    Html::raw(r##"<h2 id="intro">Intro</h2><a href="/">Home</a> <a href="../team">Team</a> <a href="/about?tab=2#top">Tab</a> <a href="#intro">Intro</a> <a href="/about#missing">Missing</a>"##)
                });
                r.get("/team", || async { Html::raw("<h1>Team</h1>") });
                r.get("/lonely", || async { Html::raw(r#"<a href="/nowhere">Nowhere</a>"#) });
                r.permanent_redirect("/old", "/about");
                r.get("/robots.txt", || async { "User-agent: *" });
                r.get("/feed.json", || async { Json(vec!["a", "b"]) });
            });
        })
        .create()
}

pub(super) fn read(base: &Path, path: &str) -> String {
    fs::read_to_string(base.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

pub(super) fn write_post(base: &Path, name: &str, front_matter: &str) {
    let path = base.join("content/blog").join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("---\n{front_matter}\n---\nBody\n")).unwrap();
}

/// Writes `files` below `base`, with their directories.
pub(super) fn write_files(base: &Path, files: &[(&str, &str)]) {
    for (path, content) in files {
        let path = base.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
}

/// An application with one `{path}` collection at `/docs/`.
pub(super) fn docs(base: &Path, export_routes: bool) -> Application {
    Application::configure()
        .for_testing(base)
        .with_env("APP_URL", "https://example.com")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(move |c, _| {
            c.section_mut::<RussetConfig>()
                .export_routes(export_routes)
                .collection(MarkdownCollection::new("docs").permalink("/docs/{path}/"));
        })
        .create()
}

pub(super) fn app_builder(
    base: &Path,
    configure: impl FnOnce(&mut RussetConfig) + 'static,
) -> laravel::foundation::ApplicationBuilder {
    Application::configure()
        .for_testing(base)
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(move |c, _| configure(c.section_mut()))
}

pub(super) async fn build(app: &Application) -> russet::Result<russet::BuildReport> {
    BuildService.build(app, &BuildOptions::default()).await
}

pub(super) async fn check(app: &Application) -> russet::Result<russet::BuildReport> {
    BuildService.check(app, &BuildOptions::default()).await
}
