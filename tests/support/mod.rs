use laravel::Application;
use russet::{BuildOptions, BuildService, RussetConfig, RussetServiceProvider};
use std::{fs, path::Path};

pub(super) fn read(base: &Path, path: &str) -> String {
    fs::read_to_string(base.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

pub(super) fn write_post(base: &Path, name: &str, front_matter: &str) {
    let path = base.join("content/blog").join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("---\n{front_matter}\n---\nBody\n")).unwrap();
}

/// Writes `files` below `base`, with their directories.
pub(super) fn write_files(base: &Path, files: &[(&str, &str)]) {
    for (path, content) in files {
        let path = base.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
}

pub(super) fn app_builder(
    base: &Path,
    configure: impl FnOnce(&mut RussetConfig) + 'static,
) -> laravel::foundation::ApplicationBuilder {
    Application::configure()
        .for_testing(base)
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(move |c, _| configure(c.section_mut()))
}

pub(super) async fn build(app: &Application) -> russet::Result<russet::BuildReport> {
    BuildService.build(app, &BuildOptions::default()).await
}
