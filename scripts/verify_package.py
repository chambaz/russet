"""Run the tutorial against the unpacked crate produced by cargo package."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

from verify_tutorials import add_provider, copy_files

root = Path(__file__).resolve().parents[1]
target = Path(os.environ.get("CARGO_TARGET_DIR", root / "target")).resolve()
version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
package = target / "package" / f"russet-{version}"
assert (package / "resources/views/post.html").exists()
assert not (package / "site").exists()
with tempfile.TemporaryDirectory() as tmp:
    app = Path(tmp)
    env = dict(os.environ, APP_URL="https://example.com/demo", CARGO_TARGET_DIR=str(target))
    shutil.copy(root / "examples/personal-site/.env.example", app / ".env")
    shutil.copy(root / "Cargo.lock", app / "Cargo.lock")
    (app / "Cargo.toml").write_text(f'''[package]
name = "portfolio"
version = "0.1.0"
edition = "2024"

[lib]
name = "app"

[dependencies]
russet = {{ path = {json.dumps(str(package))} }}
laravel-rust = {{ version = "=0.3.0", default-features = false, features = ["minijinja"] }}
async-trait = "0.1"
''')
    copy_files(app, "tutorial")
    shutil.copy(package / "starter/src/main.rs", app / "src/main.rs")
    posts = app / "content/blog"

    def build():
        subprocess.run(["cargo", "run", "--", "russet:build"], cwd=app, env=env, check=True)
        for path in ["projects/russet", "blog/page/2", "tags/rust", "blog/first"]:
            assert (app / "_site" / path / "index.html").exists(), path

    build()
    source = app / "src/lib.rs"
    add_provider(app)
    build()

    for action in ("check", "build"):
        flags = ["--seo"] if action == "check" else []
        report = json.loads(subprocess.check_output(
            ["cargo", "run", "--", f"russet:{action}", "--json", *flags], cwd=app, env=env,
        ))
        assert report["targets"] > 0 and not report["broken_links"]
        assert report["timings_ms"]["total"] >= report["timings_ms"]["validation"] >= 0
    timings = subprocess.check_output(["cargo", "run", "--", "russet:check", "--timings"],
                                      cwd=app, env=env, text=True)
    assert "validation" in timings and "tasks" in timings and "total" in timings

    # The generated application also exercises CLI exit codes and rollback.
    previous = (app / "_site/blog/first/index.html").read_bytes()
    with (posts / "first.md").open("a") as article:
        article.write("\n[Missing heading](?mode=print#missing)\n")
    for action, code in [("check", 1), ("list", 0), ("build", 1)]:
        result = subprocess.run(["cargo", "run", "--", f"russet:{action}"], cwd=app,
                                env=env, capture_output=True, text=True)
        output = result.stdout + result.stderr
        assert result.returncode == code and "missing heading" in output, output
    assert (app / "_site/blog/first/index.html").read_bytes() == previous
    source.write_text(source.read_text().replace('.route("/")', '.route("/").fail_on_broken_links(false)'))
    build()
    assert (app / "_site/blog/first/index.html").read_bytes() != previous

    # Exercise the CLI and library from the archive before publishing.
    starter = app / "notes"
    subprocess.run(["cargo", "run", "--locked", "--manifest-path", package / "Cargo.toml",
                    "--bin", "russet", "--", "new", starter], env=env, check=True)
    manifest = starter / "Cargo.toml"
    dependency = tomllib.loads(manifest.read_text())["dependencies"]["russet"]
    assert dependency["version"] == f"={version}"
    with manifest.open("a") as file:
        file.write(f'\n[patch.crates-io]\nrusset = {{ path = {json.dumps(str(package))} }}\n')
    shutil.copy(root / "Cargo.lock", starter / "Cargo.lock")
    subprocess.run(["cargo", "run", "--", "russet:build"], cwd=starter, env=env, check=True)
    output = starter / "_site"
    assert 'href="/demo/posts/hello/"' in (output / "index.html").read_text()
    assert '<title>Field notes</title>' in (output / "atom.xml").read_text()

    def notes(*args):
        return subprocess.run(["cargo", "run", "--locked", "--", *args], cwd=starter,
                              env=env, check=True, capture_output=True, text=True)

    assert "--bundle" in notes("russet:make", "--help").stdout
    made = notes("russet:make", "posts", "Second light")
    assert "/demo/posts/second-light/" in made.stdout
    draft = starter / "content/posts/second-light.md"
    notes("russet:build", "--drafts")
    entry = "posts/second-light/index.html"
    assert (starter / "_site-drafts" / entry).exists()
    notes("russet:build")
    assert not (output / entry).exists()
    draft.write_text(draft.read_text().replace("draft: true", "draft: false"))
    notes("russet:build")
    assert "Second light" in (output / entry).read_text()
