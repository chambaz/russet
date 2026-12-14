"""Run the tutorial against the unpacked crate produced by cargo package."""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import tomllib

root = Path(__file__).resolve().parents[1]
target = Path(os.environ.get("CARGO_TARGET_DIR", root / "target")).resolve()
version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
package = target / "package" / f"russet-{version}"
docs = root / "site/content/docs"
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

[dependencies]
russet = {{ path = {json.dumps(str(package))} }}
laravel-rust = {{ version = "=0.3.0", default-features = false, features = ["minijinja"] }}
async-trait = "0.1"
''')
    tutorial = (docs / "tutorial.md").read_text()
    for path, body in re.findall(r'^```\w+ title="([^"]+)"\n(.*?)^```', tutorial, re.M | re.S):
        file = app / path
        assert file.resolve().is_relative_to(app)
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(body)
    posts = app / "content/blog"
    for i in (2, 3):
        (posts / f"post-{i}.md").write_text(f"---\ntitle: Post {i}\ndate: 2025-01-0{i}\n---\nBody\n")

    def build():
        subprocess.run(["cargo", "run", "--", "russet:build"], cwd=app, env=env, check=True)
        for path in ["projects/russet", "blog/page/2", "tags/rust", "blog/first"]:
            assert (app / "_site" / path / "index.html").exists(), path

    build()
    source = app / "src/main.rs"
    provider = (docs / "routes.md").read_text().split("```rust\nuse laravel::Application;\n")[1].split("```")[0]
    source.write_text(re.sub(r'\.routes_from\(.*\)', '.route_provider(Projects)', source.read_text()) + provider)
    (app / "projects.txt").write_text("rust\nlaravel\nrusset\n")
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
