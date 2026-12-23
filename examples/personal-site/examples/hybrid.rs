//! Session-only reader profile for the hybrid browser test.
use laravel::{http::IntoResponse, inertia, prelude::*};

fn main() -> std::process::ExitCode {
    let base = std::env::var("VITE_HYBRID_BASE").expect("set VITE_HYBRID_BASE");
    app::configure()
        .with_routing(move |routing, _| {
            routing.web(move |router| {
                router.prefix(&base).group(|routes| {
                    routes.get("/account", account);
                    routes.get("/account/start", start);
                    routes.post("/account/start", store);
                    routes.post("/account/logout", logout);
                });
            });
        })
        .run()
}

fn redirect(path: &str) -> Redirect {
    Redirect::to(format!(
        "{}{path}",
        laravel::config().app.url.trim_end_matches('/')
    ))
}

async fn account(session: Session) -> impl IntoResponse {
    let Some(reader) = session.get::<String>("reader") else {
        return redirect("/account/start").into_response();
    };
    inertia::render("Account", inertia::props! { reader => reader })
        .encrypt_history(true)
        .with_header("cache-control", "private, no-store")
        .into_response()
}

async fn start() -> impl IntoResponse {
    inertia::render("Start", inertia::props! {})
}

async fn logout(session: Session) -> laravel::Result<inertia::HttpResponse> {
    session.invalidate()?;
    inertia::location(format!(
        "{}/",
        laravel::config().app.url.trim_end_matches('/')
    ))
}

#[laravel::input]
struct Profile {
    name: String,
}

async fn store(session: Session, request: Request) -> laravel::Result<Redirect> {
    let profile: Profile = request.parse()?;
    session.put("reader", profile.name);
    Ok(redirect("/account"))
}
