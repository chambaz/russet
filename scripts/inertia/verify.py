"""Verify the pinned skeleton with a renderer, then only a plain file host."""
import base64
import functools
import hashlib
import http.server
import json
import os
from pathlib import Path
import re
import socket
import subprocess
import sys
import threading
import time
from urllib.request import urlopen


def build(app):
    env = dict(os.environ, APP_URL="https://example.org/demo", APP_NAME="Proof",
               APP_ENV="production", APP_DEBUG="false", INERTIA_SSR="true",
               APP_KEY="base64:" + base64.b64encode(os.urandom(32)).decode(),
               SESSION_DRIVER="memory", CACHE_STORE="memory", QUEUE_CONNECTION="sync")
    command = [app / "target/debug/laravel-rust-skeleton", "russet:build"]
    with socket.socket() as check:
        check.bind(("127.0.0.1", 13714))
    renderer = subprocess.Popen(["node", "bootstrap/ssr/app.js"], cwd=app, env=env)
    try:
        deadline = time.monotonic() + 15
        while renderer.poll() is None and time.monotonic() < deadline:
            try:
                with urlopen("http://127.0.0.1:13714/health", timeout=1) as response:
                    if json.load(response)["status"] == "OK":
                        break
            except OSError:
                time.sleep(0.1)
        else:
            raise RuntimeError("Inertia renderer did not start")
        build = subprocess.run(command, cwd=app, env=env, capture_output=True, text=True, timeout=60)
        if build.returncode:
            raise RuntimeError(build.stderr)
        visits = sorted(line for line in build.stderr.splitlines() if line.startswith("proof:"))
        assert visits == [f"proof: /demo/{path} ssr=true" for path in ("", "about/", "posts/first/")], visits
    finally:
        if renderer.poll() is None:
            renderer.terminate()
            try:
                renderer.wait(timeout=5)
            except subprocess.TimeoutExpired:
                renderer.kill()
                renderer.wait()

    site = app / "_site"
    manifest = json.loads((site / ".russet-manifest.json").read_text())
    assert {p["canonical_path"]: p["source"] for p in manifest["pages"]} == {
        "/": "route", "/about/": "route", "/plain/": "route", "/posts/first/": "markdown:posts",
    }
    pages = site / "_russet/inertia"
    assert len(list(pages.rglob("*.json"))) == 3
    for path in ["", "about/", "posts/first/"]:
        html = (site / path / "index.html").read_text()
        match = re.search(r'<script data-page="app" type="application/json">(.*?)</script>', html)
        assert match and 'data-server-rendered="true"' in html
        page = json.loads((pages / path / "index.json").read_text())
        assert json.loads(match[1]) == page
        assert page["url"] == "/demo/" + path and page["props"]["name"] == "Proof"

    # An unreachable SSR server normally gives a 200 client-only response.
    def inventory():
        return {f: hashlib.sha256(f.read_bytes()).digest() for f in site.rglob("*") if f.is_file()}

    before = inventory()
    failed = subprocess.run(command, cwd=app, env=env, capture_output=True, text=True, timeout=60)
    assert failed.returncode != 0 and "ssr=false" in failed.stderr, failed.stderr
    assert before == inventory(), "Failed SSR changed the previous output"
    return site


def browse(site, directory):
    mount = directory / "demo"
    if not mount.is_symlink():
        mount.symlink_to(site, target_is_directory=True)
    handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=str(directory))
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            subprocess.run(["node", directory.parent / "browser.mjs",
                            f"http://127.0.0.1:{server.server_port}"], check=True, timeout=60)
        finally:
            server.shutdown()


if __name__ == "__main__":
    folder = Path(sys.argv[1]).resolve()
    root = folder / "static"
    root.mkdir(exist_ok=True)
    browse(build(folder / "russet-skeleton"), root)
