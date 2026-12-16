//! Scaffold a standalone Laravel Rust application.
use std::{env, fs, io, path::Path, process::ExitCode};

macro_rules! files {
    ($prefix:literal, $($name:literal),+ $(,)?) => {
        &[$(($name, include_str!(concat!("../../starter/", $prefix, $name)))),+]
    };
}

const COMMON: &[(&str, &str)] = files!(
    "",
    "src/main.rs",
    "content/posts/hello.md",
    "data/site.toml",
    "resources/views/base.html",
    "resources/views/article.html",
    "resources/views/404.html",
    "public/site.css",
    "Caddyfile",
);
const DEFAULT: &[(&str, &str)] = files!(
    "",
    "Cargo.toml.in",
    "README.md",
    "src/lib.rs",
    "content/posts/_index.md",
    "resources/views/home.html",
    "Dockerfile",
    "Dockerfile.node",
);
const INERTIA: &[(&str, &str)] = files!(
    "inertia/",
    "Cargo.toml.in",
    "README.md",
    "src/lib.rs",
    "resources/views/app.html",
    "resources/js/app.tsx",
    "package.json",
    "vite.config.js",
    "Dockerfile",
);

fn create(root: &Path, inertia: bool) -> io::Result<()> {
    fs::create_dir(root)?;
    let starter = if inertia { INERTIA } else { DEFAULT };
    for &(file, body) in COMMON.iter().chain(starter) {
        let path = root.join(file.strip_suffix(".in").unwrap_or(file));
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
    let mut ignore = include_str!("../../starter/ignore").to_owned();
    if inertia {
        ignore.push_str("public/build/\npublic/hot\nbootstrap/ssr/\n");
    }
    fs::write(root.join(".gitignore"), &ignore)?;
    fs::write(root.join(".dockerignore"), ignore + ".git\n")
}

const USAGE: &str = "Usage: russet new DIRECTORY [--inertia]\n\n  --inertia  Include React, Inertia and Vite (requires Node 24 for builds)";

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let help = matches!(
        args.last().and_then(|arg| arg.to_str()),
        Some("-h" | "--help")
    );
    if help && (args.len() == 1 || (args.len() == 2 && args[0] == "new")) {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let (dir, inertia) = match args.as_slice() {
        [cmd, dir] if cmd == "new" => (dir, false),
        [cmd, dir, flag] | [cmd, flag, dir] if cmd == "new" && flag == "--inertia" => (dir, true),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    if dir.as_encoded_bytes().starts_with(b"-") {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    }
    let path = Path::new(dir);
    if let Err(error) = create(path, inertia) {
        eprintln!("{}: {error}", path.display());
        return ExitCode::FAILURE;
    }
    let steps = if inertia {
        "cargo generate-lockfile\nnpm install\nnpm run export"
    } else {
        "cargo run -- russet:build"
    };
    println!(
        "Created {}. Run in that directory:\n{steps}",
        path.display()
    );
    ExitCode::SUCCESS
}

#[test]
fn never_overwrites_an_existing_site() {
    let temp = tempfile::tempdir().unwrap();
    let site = temp.path().join("notes");
    create(&site, false).unwrap();
    fs::write(site.join("README.md"), "user edits").unwrap();
    assert_eq!(
        create(&site, true).unwrap_err().kind(),
        io::ErrorKind::AlreadyExists
    );
    assert_eq!(
        fs::read_to_string(site.join("README.md")).unwrap(),
        "user edits"
    );
}
