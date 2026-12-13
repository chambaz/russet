use laravel::Application;
use russet::{Feed, MarkdownCollection, RussetConfig, RussetServiceProvider};

fn main() -> std::process::ExitCode {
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
        .run()
}
