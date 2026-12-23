//! Static reading page with a private, session-backed reading list.
use laravel::{http::IntoResponse, prelude::*};
use russet::{RussetConfig, fragments::LOADER};

fn main() -> std::process::ExitCode {
    app::configure()
        .with_config(|config, _| {
            config
                .section_mut::<RussetConfig>()
                .route("/reading")
                .route("/fragments.js")
                .route("/reading.js");
        })
        .with_routing(|routing, _| {
            routing.routes(|router| {
                router.get("/reading", || async { view("reading", ()) });
                router.get("/fragments.js", || async {
                    LOADER.with_header("content-type", "text/javascript")
                });
                router.get("/reading.js", || async {
                    include_str!("reading.js").with_header("content-type", "text/javascript")
                });
            });
            routing.web(|router| {
                router.get("/account/list", reading_list);
                router.get("/account/save", || async { view("save", ()) });
                router.post("/account/save", |session: Session| async move {
                    session.put("saved", "Field notes");
                    Redirect::to(format!(
                        "{}/reading/",
                        laravel::config().app.url.trim_end_matches('/')
                    ))
                });
            });
        })
        .run()
}

async fn reading_list(session: Session) -> impl IntoResponse {
    let Some(title) = session.get::<String>("saved") else {
        return "No reading list"
            .with_status(401)
            .with_header("cache-control", "private, no-store");
    };
    view("list", data! {title})
        .with_header("x-russet-fragment", "1")
        .with_header("cache-control", "private, no-store")
        .into_response()
}
