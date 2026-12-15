"""Build the published tutorials from the files a reader copies."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread
import json
import os
import re
import subprocess
import tempfile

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


def create(parent, name, page):
    run(parent, "russet", "new", name)
    folder = parent / name
    copy_files(folder, page)
    return folder


def add_provider(folder):
    files = snippets("routes")
    (folder / "projects.txt").write_text(files["projects.txt"])
    lib = folder / "src/lib.rs"
    code, count = re.subn(r"\.routes_from\(.*\)", ".route_provider(Projects)", lib.read_text())
    assert count == 1
    lib.write_text(code + "\n" + files["src/lib.rs"])


def portfolio(parent):
    folder = create(parent, "portfolio", "tutorial")
    run(folder, "cargo", "run", "--", "russet:build")
    out = folder / "_site"
    for path in ["blog/page/2/index.html", "tags/rust/index.html", "rss.xml"]:
        assert (out / path).is_file(), path

    run(folder, "cargo", "add", "async-trait")
    add_provider(folder)
    run(folder, "cargo", "run", "--", "russet:check")


def reader(parent, folder, *checks):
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
                f"http://127.0.0.1:{server.server_port}/reader/", *checks)
        finally:
            server.shutdown()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        os.environ.setdefault("CARGO_TARGET_DIR", str(Path(tmp) / "target"))
        os.environ["APP_URL"] = "http://127.0.0.1:4400"
        portfolio(Path(tmp))
        atlas = create(Path(tmp), "atlas", "catalog")
        run(atlas, "cargo", "add", "async-trait", "serde_json")
        run(atlas, "cargo", "run", "--", "russet:build")
        assert "Rigel" in (atlas / "_site/stars/24436/index.html").read_text()
        os.environ["APP_URL"] += "/reader"
        reader(Path(tmp), create(Path(tmp), "reader", "inertia"))

        # The CLI under review may pin a version not yet on crates.io.
        starter = Path(tmp) / "starter"
        starter.mkdir()
        app = starter / "reader"
        run(ROOT, "cargo", "run", "--locked", "--no-default-features",
            "--bin", "russet", "--", "new", app, "--inertia")
        with (app / "Cargo.toml").open("a") as manifest:
            manifest.write(f'\n[patch.crates-io]\nrusset = {{ path = {json.dumps(str(ROOT))} }}\n')
        reader(starter, app, "--markdown")
