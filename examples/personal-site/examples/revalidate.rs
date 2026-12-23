//! Only the featured project changes. Other project pages are independent.
use laravel::inertia;
use russet::RussetConfig;

fn main() -> std::process::ExitCode {
    app::configure()
        .with_config(|config, _| {
            config
                .section_mut::<RussetConfig>()
                .route("/featured")
                .revalidation(
                    "portfolio-v1",
                    ["/featured/", "/projects/rust/", "/projects/laravel/"],
                );
        })
        .with_routing(|routing, _| {
            routing.web(|router| {
                router.get("/featured", || async {
                    let slug = std::env::var("FEATURED").unwrap_or_else(|_| "rust".into());
                    inertia::render("Project", inertia::props! {slug => slug})
                });
            });
        })
        .run()
}
