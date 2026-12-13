use laravel::Application;
use russet::{Highlighting, MarkdownCollection, RussetConfig, RussetServiceProvider, Search};

fn main() -> std::process::ExitCode {
    Application::configure()
        .with_providers(|providers| {
            providers.add(RussetServiceProvider);
        })
        .with_config(|config, _| {
            config
                .section_mut::<RussetConfig>()
                .syntax_highlighting(Highlighting::classes("github-light", "github-dark"))
                .search(Search::new("/search.json").collection("docs"))
                .collection(
                    MarkdownCollection::new("docs")
                        .permalink("/docs/{path}/")
                        .template("doc")
                        .index("/", "home"),
                );
        })
        .run()
}
