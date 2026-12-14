//! Scaffold a standalone Laravel Rust application.
use std::{env, fs, io, path::Path, process::ExitCode};

macro_rules! files {
    ($($name:literal),*) => {&[$(($name,include_str!(concat!("../../starter/",$name)))),*]};
}
fn create(root: &Path) -> io::Result<()> {
    fs::create_dir(root)?;
    let files = files!(
        "Cargo.toml.in",
        "README.md",
        "src/lib.rs",
        "src/main.rs",
        "content/posts/_index.md",
        "content/posts/hello.md",
        "data/site.toml",
        "resources/views/base.html",
        "resources/views/home.html",
        "resources/views/article.html",
        "resources/views/404.html",
        "public/site.css",
        "Dockerfile",
        "Dockerfile.node",
        "Caddyfile",
        "ignore"
    );
    for &(file, body) in files {
        let path = root.join(match file {
            "Cargo.toml.in" => "Cargo.toml",
            "ignore" => ".gitignore",
            _ => file,
        });
        fs::create_dir_all(path.parent().unwrap())?;
        if file == "Cargo.toml.in" {
            fs::write(
                path,
                body.replace("@RUSSET_VERSION@", env!("CARGO_PKG_VERSION")),
            )?;
        } else {
            fs::write(path, body)?;
        }
    }
    fs::write(
        root.join(".dockerignore"),
        concat!(include_str!("../../starter/ignore"), ".git\n"),
    )
}
fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if let [cmd, dir] = args.as_slice()
        && cmd == "new"
    {
        let path = Path::new(dir);
        return match create(path) {
            Ok(()) => {
                println!(
                    "Created {}. Run cargo run -- russet:build in that directory.",
                    path.display()
                );
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{}: {e}", path.display());
                ExitCode::FAILURE
            }
        };
    }
    eprintln!("Usage: russet new DIRECTORY");
    ExitCode::FAILURE
}

#[test]
fn never_overwrites_an_existing_site() {
    let temp = tempfile::tempdir().unwrap();
    let site = temp.path().join("notes");
    create(&site).unwrap();
    fs::write(site.join("README.md"), "user edits").unwrap();
    assert_eq!(
        create(&site).unwrap_err().kind(),
        io::ErrorKind::AlreadyExists
    );
    assert_eq!(
        fs::read_to_string(site.join("README.md")).unwrap(),
        "user edits"
    );
}
