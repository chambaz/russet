"""Build the published tutorials from the files a reader copies."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread
import json
import os
import re
import subprocess
import tarfile
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "site/content/docs"


def run(folder, *args):
    subprocess.run(args, cwd=folder, check=True)


def snippets(page):
    text = (DOCS / f"{page}.md").read_text()
    return dict(re.findall(r'^```\w+ title="([^"]+)"\n(.*?)^```$', text, re.M | re.S))


def copy_files(folder, page):
    for filename, body in snippets(page).items():
        path = folder / filename
        assert path.resolve().is_relative_to(folder)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(body)


def create(parent, name, page, candidate):
    # The generated reader already has all its files. Other tutorials replace
    # files in the plain starter with snippets copied from the documentation.
    flags = ["--inertia"] if page is None else []
    if candidate:
        crate, tarball = candidate
        run(crate, "cargo", "run", "--locked", "--no-default-features",
            "--bin", "russet", "--", "new", parent / name, *flags)
    else:
        run(parent, "russet", "new", name, *flags)
    folder = parent / name
    if page is not None:
        copy_files(folder, page)
    else:
        if candidate:
            version = tomllib.loads((crate / "Cargo.toml").read_text())["package"]["version"]
        else:
            tutorial = json.loads(snippets("inertia")["package.json"])
            version = tutorial["dependencies"]["russet-inertia"]
        cargo = tomllib.loads((folder / "Cargo.toml").read_text())
        npm = json.loads((folder / "package.json").read_text())
        assert cargo["dependencies"]["russet"]["version"] == f"={version}"
        assert npm["dependencies"]["russet-inertia"] == version
    if candidate:
        with (folder / "Cargo.toml").open("a") as manifest:
            manifest.write(f'\n[patch.crates-io]\nrusset = {{ path = {json.dumps(str(crate))} }}\n')
        if page in (None, "inertia"):
            use_tarball(folder, tarball)
    return folder


def add_provider(folder):
    files = snippets("routes")
    (folder / "projects.txt").write_text(files["projects.txt"])
    lib = folder / "src/lib.rs"
    code, count = re.subn(r"\.routes_from\(.*\)", ".route_provider(Projects)", lib.read_text())
    assert count == 1
    lib.write_text(code + "\n" + files["src/lib.rs"])


def portfolio(parent, candidate):
    folder = create(parent, "portfolio", "tutorial", candidate)
    run(folder, "cargo", "run", "--", "russet:make", "blog", "Fourth post")
    run(folder, "cargo", "run", "--", "russet:build", "--drafts")
    assert (folder / "_site-drafts/blog/fourth-post/index.html").is_file()
    run(folder, "cargo", "run", "--", "russet:build")
    out = folder / "_site"
    assert not (out / "blog/fourth-post").exists()
    for path in ["blog/page/2/index.html", "tags/rust/index.html", "rss.xml"]:
        assert (out / path).is_file(), path

    run(folder, "cargo", "add", "async-trait")
    add_provider(folder)
    run(folder, "cargo", "run", "--", "russet:check")


def reader(parent, folder):
    run(folder, "cargo", "generate-lockfile")
    run(folder, "npm", "install")
    run(folder, "npm", "run", "export")
    web = parent / "web"
    web.mkdir()
    (folder / "_site").rename(web / "reader")
    handler = partial(SimpleHTTPRequestHandler, directory=web)
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        Thread(target=server.serve_forever, daemon=True).start()
        try:
            run(parent, "node", ROOT / "scripts/verify_reader.mjs",
                f"http://127.0.0.1:{server.server_port}/reader/")
        finally:
            server.shutdown()


def preview_reader(app):
    # Use the actual preview server: a generic static server returns its own 404.
    with subprocess.Popen(
        ["cargo", "run", "--release", "--locked", "--", "russet:serve", "--port", "0"],
        cwd=app, stderr=subprocess.PIPE, text=True,
    ) as server:
        try:
            for line in server.stderr:
                if line.startswith("Preview: "):
                    run(app, "node", ROOT / "scripts/verify_reader.mjs",
                        line.removeprefix("Preview: ").strip(), "--markdown")
                    return
                print(line, end="")
            raise RuntimeError("reader preview failed to start")
        finally:
            server.terminate()


def pack(parent):
    # Exercise the actual packages, even before their versions exist on either registry.
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    run(ROOT, "cargo", "package", "--locked", "--no-verify", "-p", "russet")
    archive = Path(os.environ["CARGO_TARGET_DIR"]) / "package" / f"russet-{version}.crate"
    with tarfile.open(archive) as package:
        package.extractall(parent, filter="data")
    crate = parent / f"russet-{version}"
    run(ROOT / "packages/inertia", "npm", "pack", "--pack-destination", parent)
    tarball = parent / f"russet-inertia-{version}.tgz"
    assert tarball.is_file()
    return crate, tarball


def use_tarball(app, tarball):
    package = app / "package.json"
    data = json.loads(package.read_text())
    assert tarball.name == f'russet-inertia-{data["dependencies"]["russet-inertia"]}.tgz'
    data["dependencies"]["russet-inertia"] = tarball.as_uri()
    package.write_text(json.dumps(data))


def generated_reader(parent, candidate):
    name = "candidate-reader" if candidate else "generated-reader"
    app = create(parent, name, None, candidate)
    run(app, "cargo", "generate-lockfile")
    packages = tomllib.loads((app / "Cargo.lock").read_text())["package"]
    russet = next(p for p in packages if p["name"] == "russet")
    if candidate:
        assert "source" not in russet
    else:
        assert russet["source"].startswith("registry+")
    # Content creation must work without Vite, node_modules or a running renderer.
    for title, flags in [("Draft light", []), ("Second light", ["--publish"])]:
        run(app, "cargo", "run", "--release", "--locked", "--", "russet:make", "posts", title, *flags)

    run(app, "npm", "install")
    installed = app / "node_modules/russet-inertia/package.json"
    assert json.loads(installed.read_text())["version"] == russet["version"]
    run(app, "npm", "run", "render", "--", "cargo", "run", "--release", "--locked",
        "--", "russet:build", "--drafts")
    assert (app / "_site-drafts/posts/draft-light/index.html").is_file()
    for prefix in ["", "/reader"]:
        os.environ["APP_URL"] = "http://127.0.0.1:4400" + prefix
        run(app, "npm", "run", "export")
        out = app / "_site"
        assert not (out / "posts/draft-light").exists()
        assert "Second light" in (out / "atom.xml").read_text()
        assert "/404.html" not in (out / "sitemap.xml").read_text()
        navigation = out / "_russet/inertia"
        assert {p.relative_to(navigation).as_posix() for p in navigation.rglob("*.json")} == {
            "index.json", "moon/index.json"
        }
        preview_reader(app)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        os.environ.setdefault("CARGO_TARGET_DIR", str(Path(tmp) / "target"))
        os.environ["APP_URL"] = "http://127.0.0.1:4400"
        archives = pack(Path(tmp))
        candidate = archives if os.environ.get("RUSSET_CANDIDATE") == "1" else None
        portfolio(Path(tmp), candidate)
        atlas = create(Path(tmp), "atlas", "catalog", candidate)
        run(atlas, "cargo", "add", "async-trait", "serde_json")
        run(atlas, "cargo", "run", "--", "russet:build")
        assert "Rigel" in (atlas / "_site/stars/24436/index.html").read_text()
        os.environ["APP_URL"] += "/reader"
        reader(Path(tmp), create(Path(tmp), "reader", "inertia", candidate))

        generated_reader(Path(tmp), candidate)
        if not candidate:
            # Also exercise changes to the starter in PRs after the release.
            generated_reader(Path(tmp), archives)
