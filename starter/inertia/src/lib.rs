use laravel::{
    Application,
    foundation::ApplicationBuilder,
    inertia::{self, props},
};
use russet::{Feed, MarkdownCollection, RussetConfig, RussetServiceProvider};

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers.add(RussetServiceProvider);
        })
        .with_config(|config, _| {
            config.section_mut::<RussetConfig>()
                .inertia(true)
                .route("/")
                .route("/moon")
                .route("/404.html")
                .collection(MarkdownCollection::new("posts")
                    .template("article")
                    .feed(Feed::atom("/atom.xml").title("Field notes").author("Field notes")));
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(PublicPages));
            });
        })
        .with_routing(|routing, _| {
            routing.routes(|routes| {
                routes.get("/404.html", || async { laravel::view("404", ()).with_status(404) });
            });
            routing.web(|web| {
                web.get("/", || async {
                    article("/", "Night sky", "Look for the Moon just before sunset. Turn on large text, then follow the link below.", "/moon/", "Moon")
                });
                web.get("/moon", || async {
                    article("/moon/", "Moon", "Look along the line between light and shadow. That is where the craters stand out.", "/", "Night sky")
                });
            });
        })
}

fn article(current: &str, title: &str, description: &str, path: &str, next: &str) -> inertia::Page {
    let root = laravel::config().app.url.trim_end_matches('/').to_owned();
    laravel::head::merge(
        laravel::head::Head::new()
            .title(title.to_owned())
            .description(description.to_owned())
            .canonical_url(format!("{root}{current}")),
    );
    inertia::render(
        "Article",
        props! {
            title => title.to_owned(),
            description => description.to_owned(),
            path => path.to_owned(),
            next => next.to_owned()
        },
    )
}

struct PublicPages;

impl inertia::Middleware for PublicPages {
    fn configure(&self, config: inertia::Config) -> inertia::Config {
        russet::inertia::configure(config)
    }

    fn root_view(&self, page: &inertia::RootPage<'_>) -> laravel::Result<laravel::view::Html> {
        russet::inertia::capture(page)?;
        let assets = russet::inertia::vite(["resources/js/app.tsx"])?;
        page.view("app").with_html("assets", assets).render()
    }
}
