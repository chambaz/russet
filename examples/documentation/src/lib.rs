use laravel::{Application, foundation::ApplicationBuilder};
use russet::{Highlighting, MarkdownCollection, RussetConfig, RussetServiceProvider, Search};

/// Configures the application. `main` runs it.
pub fn configure() -> ApplicationBuilder {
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
}
