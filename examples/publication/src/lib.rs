use laravel::{Application, foundation::ApplicationBuilder};
use russet::{Feed, MarkdownCollection, RussetConfig, RussetServiceProvider};

/// Configures the application. `main` runs it.
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers.add(RussetServiceProvider);
        })
        .with_config(|config, _| {
            config.section_mut::<RussetConfig>().collection(
                MarkdownCollection::new("stories")
                    .index("/", "home")
                    .paginate(2)
                    .template("story")
                    .taxonomy("tags")
                    .feed(Feed::atom("/atom.xml").limit(2).home("/"))
                    .feed(Feed::rss("/rss.xml")),
            );
        })
}
