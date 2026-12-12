use laravel::{Application, prelude::*, view::View};
use russet::{Feed, MarkdownCollection, RussetConfig, RussetServiceProvider, Taxonomy};
fn main() -> std::process::ExitCode {
    Application::configure()
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _| {
            c.section_mut::<RussetConfig>()
                .route("/")
                .route("/about")
                .route("/404.html")
                .routes_from("/projects/{slug}", ["rust", "laravel", "russet"])
                .collection(
                    MarkdownCollection::new("blog")
                        .template("post")
                        .index("/blog/", "blog")
                        .paginate(2)
                        .taxonomy(Taxonomy::new("tags").views("tags", "tag"))
                        .feed("/rss.xml")
                        .feed(Feed::atom("/atom.xml")),
                );
        })
        .with_routing(|r, _| {
            r.routes(|route| {
                route.get("/", home);
                route.get("/404.html", not_found);
                route.fallback(not_found);
                route.get("/about", about);
                route.get("/projects/{slug}", project);
            });
        })
        .run()
}
async fn home() -> View {
    view("home", ())
}
async fn about() -> View {
    view("about", ())
}
async fn project(Params(slug): Params<String>) -> View {
    view("project", data! {slug})
}

async fn not_found() -> View {
    view("404", ()).with_status(404)
}
