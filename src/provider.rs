//! The service provider: configuration defaults, services, views and collection routes.
use crate::{BuildService, RussetConfig, content::Markdown, dev};
use laravel::{
    config::{Config, Env},
    container::{Container, Registrar},
    foundation::ServiceProvider,
    view::minijinja::value::Kwargs,
};
use std::sync::Arc;

mod assets;
mod context;
#[cfg(feature = "images")]
mod images;
mod seo;
pub use seo::Seo;
pub(crate) mod handlers;
mod routes;
mod snapshot;
mod templates;
use routes::register_collection;
use snapshot::{LiveContent, SNAPSHOT};
pub(crate) use snapshot::{in_build, with_snapshot};
use templates::markdown_filter;

/// Registers Russet in an application.
///
/// ```no_run
/// use laravel::Application;
/// use russet::RussetServiceProvider;
/// Application::configure().with_providers(|providers| {
///     providers.add(RussetServiceProvider);
/// });
/// ```
pub struct RussetServiceProvider;

impl ServiceProvider for RussetServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let mut site = RussetConfig::default();
        site.serve_drafts(env.get("RUSSET_DRAFTS").unwrap_or(false));
        config.set(site);
    }

    fn register(&self, app: &mut Registrar) {
        app.discover(env!("CARGO_CRATE_NAME"));
        app.views()
            .namespace("russet", laravel::embed!("resources/views"));
        let config = app.config().section::<RussetConfig>();
        let highlighting = config.highlighting.clone();
        let smart_punctuation = config.smart_punctuation;
        let search = config.search.clone();
        let collections = config.collections.clone();
        let base = app.config().app.base_path.clone();
        app.views().minijinja(move |environment| {
            context::register(environment);
            #[cfg(feature = "images")]
            environment.add_function("resize_image", images::resize);
            let highlighting = highlighting.clone();
            environment.add_filter("markdown", move |text: &str, options: Kwargs| {
                let markdown = Markdown {
                    raw_html: false,
                    smart_punctuation,
                    highlighting: highlighting.as_ref(),
                };
                markdown_filter(text, &options, markdown)
            });
        });
        app.instance(BuildService);
        // The framework builds an error response from the error alone, so a failed collection
        // view is copied to the response for the build to read.
        app.errors().respond(|mut response, error, _| {
            if let Some(failure) = error.downcast_ref::<handlers::ViewFailure>() {
                response.extensions_mut().insert(failure.clone());
            }
            response
        });
        app.middleware().append(context::layout);
        let debug = app.config().app.debug;
        if debug {
            app.instance(dev::Versions::default());
            app.middleware().append(dev::live_reload);
        }

        let live = Arc::new(LiveContent::default());
        app.instance_as(live.clone());
        app.bind(move |app| {
            let live = Arc::clone(&live);
            async move {
                if let Some(snapshot) = context::snapshot() {
                    return Ok(snapshot);
                }
                let config = app.config();
                let site = config.section::<RussetConfig>();
                let result = if config.app.debug {
                    let base = config.app.base_path.clone();
                    let site = site.clone();
                    tokio::task::spawn_blocking(move || live.get(&base, &site, true)).await?
                } else {
                    live.get(&config.app.base_path, site, false)
                };
                Ok(context::remember(result?))
            }
        });

        #[cfg(feature = "highlighting")]
        let classes = app
            .config()
            .section::<RussetConfig>()
            .highlighting
            .clone()
            .filter(|h| h.classes);
        app.routing().routes(move |route| {
            #[cfg(feature = "images")]
            route.get("/_russet/images/{file}", images::serve);
            if let Some(index) = search {
                let path = index.path.clone();
                route.get(
                    &path,
                    move |repo: laravel::container::Inject<crate::ContentRepository>| {
                        let index = index.clone();
                        async move {
                            let site = crate::site::SiteUrl::parse(&laravel::config().app.url)?;
                            Ok::<_, laravel::Error>(axum::Json(
                                index.documents(&repo, &site).await?,
                            ))
                        }
                    },
                );
            }
            #[cfg(feature = "highlighting")]
            if let Some(h) = classes
                && let Ok((light, dark)) = h.styles()
            {
                for (path, css) in [("/giallo-light.css", light), ("/giallo-dark.css", dark)] {
                    route.get(path, move || {
                        let css = css.clone();
                        async move { ([(axum::http::header::CONTENT_TYPE, "text/css")], css) }
                    });
                }
            }

            if debug {
                route.get(dev::VERSION_PATH, dev::poll);
            }
        });
        for collection in collections {
            let has_root = collection.has_root(&base);
            let collection = Arc::new(collection);
            #[cfg(feature = "inertia")]
            if collection.uses_inertia() {
                let pages = Arc::clone(&collection);
                app.routing()
                    .web(move |route| register_collection(route, pages, has_root));
                app.routing()
                    .routes(move |route| routes::register_resources(route, collection));
                continue;
            }
            app.routing().routes(move |route| {
                register_collection(route, Arc::clone(&collection), has_root);
                routes::register_resources(route, collection);
            });
        }
    }

    /// Stops the application if the configuration or `APP_URL` is not valid.
    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        app.config().section::<RussetConfig>().validate()?;
        crate::site::SiteUrl::parse(&app.config().app.url)?;
        Ok(())
    }
}
