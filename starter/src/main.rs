use laravel::{Application, prelude::*};
use russet::{Feed, MarkdownCollection, RussetConfig, RussetServiceProvider};

fn main() -> std::process::ExitCode {
    Application::configure()
        .with_providers(|providers| {
            providers.add(RussetServiceProvider);
        })
        .with_config(|config, _| {
            config
                .section_mut::<RussetConfig>()
                .route("/404.html")
                .collection(
                    MarkdownCollection::new("posts")
                        .index("/", "home")
                        .template("article")
                        .feed(
                            Feed::atom("/atom.xml")
                                .title("Field notes")
                                .author("Field notes"),
                        ),
                );
        })
        .with_routing(|routing, _| {
            routing.routes(|route| {
                route.get("/404.html", || async { view("404", ()).with_status(404) });
            });
        })
        .run()
}
