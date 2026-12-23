use laravel::{Application, foundation::ApplicationBuilder, prelude::*, view::View};
use russet::{Feed, MarkdownCollection, RussetConfig, RussetServiceProvider, Taxonomy};

/// Configures the application. `main` runs it.
pub fn configure() -> ApplicationBuilder {
    let app = Application::configure()
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(|c, _env| {
            let blog = MarkdownCollection::new("blog")
                .paginate(2)
                .feed("/rss.xml")
                .feed(Feed::atom("/atom.xml"));
            #[cfg(feature = "inertia")]
            let blog = blog
                .inertia("Post")
                .index_inertia("/blog/", "Blog")
                .taxonomy(Taxonomy::new("tags").inertia_views("Tags", "Tag"));
            #[cfg(not(feature = "inertia"))]
            let blog = blog
                .template("post")
                .index("/blog/", "blog")
                .taxonomy(Taxonomy::new("tags").views("tags", "tag"));
            let site = c.section_mut::<RussetConfig>();
            #[cfg(feature = "inertia")]
            site.inertia(true)
                .render_concurrency(_env.get("RENDER_CONCURRENCY").unwrap_or(8));
            #[cfg(feature = "inertia")]
            if _env.get::<String>("VITE_HYBRID_BASE").is_some() {
                site.ignore_link("/account");
            }
            site.route("/")
                .route("/about")
                .route("/404.html")
                .routes_from("/projects/{slug}", ["rust", "laravel", "russet"])
                .collection(blog);
        })
        .with_routing(|r, _| {
            r.routes(|route| {
                route.get("/404.html", not_found);
                route.fallback(not_found);
            });
            let pages = |route: &mut laravel::routing::Router| {
                route.get("/", home);
                route.get("/about", about);
                route.get("/projects/{slug}", project);
            };
            #[cfg(feature = "inertia")]
            r.web(pages);
            #[cfg(not(feature = "inertia"))]
            r.routes(pages);
        });
    #[cfg(feature = "inertia")]
    let app = app
        .with_head(|head, _| {
            head.defaults(laravel::head::Head::new().title_template("%s"));
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(laravel::inertia::middleware(HandleInertia));
            });
        });
    app
}

#[cfg(feature = "inertia")]
struct HandleInertia;

#[cfg(feature = "inertia")]
impl laravel::inertia::Middleware for HandleInertia {
    fn configure(&self, config: laravel::inertia::Config) -> laravel::inertia::Config {
        russet::inertia::configure(config)
    }

    fn root_view(
        &self,
        page: &laravel::inertia::RootPage<'_>,
    ) -> laravel::Result<laravel::view::Html> {
        russet::inertia::capture(page)?;
        let assets = russet::inertia::vite(["resources/js/app.tsx"])?;
        page.view("app").with_html("assets", assets).render()
    }
}

async fn home() -> impl laravel::http::IntoResponse {
    #[cfg(feature = "inertia")]
    {
        title("Russet", "/");
        laravel::inertia::render("Home", laravel::inertia::props! {})
    }
    #[cfg(not(feature = "inertia"))]
    view("home", ())
}
async fn about() -> impl laravel::http::IntoResponse {
    #[cfg(feature = "inertia")]
    {
        title("About", "/about/");
        laravel::inertia::render("About", laravel::inertia::props! {})
    }
    #[cfg(not(feature = "inertia"))]
    view("about", ())
}
async fn project(Params(slug): Params<String>) -> impl laravel::http::IntoResponse {
    #[cfg(feature = "inertia")]
    {
        title(&format!("Project · {slug}"), &format!("/projects/{slug}/"));
        laravel::inertia::render("Project", laravel::inertia::props! {slug => slug})
    }
    #[cfg(not(feature = "inertia"))]
    view("project", data! {slug})
}

async fn not_found() -> View {
    view("404", ()).with_status(404)
}

#[cfg(feature = "inertia")]
fn title(title: &str, path: &str) {
    let root = laravel::config().app.url.trim_end_matches('/').to_owned();
    laravel::head::merge(
        laravel::head::Head::new()
            .title(title)
            .canonical_url(format!("{root}{path}")),
    );
}
