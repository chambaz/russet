"""Compare the two editions, then browse only the public output."""
import functools
import html
import http.server
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import threading

site = Path("_site")


def inspect(mount):
    prefix = f"/{mount}" if mount else ""
    pages = json.loads((site / ".russet-manifest.json").read_text())["pages"]
    result = {}
    for page in pages:
        file = site / page["output_path"]
        if file.suffix == ".html" and not page.get("redirect"):
            text = file.read_text()
            if page["canonical_path"] == "/blog/field-notes/":
                for path in ("blog/field-notes/PACKING", "CREDITS"):
                    assert (site / path).is_file()
                    assert f'href="{prefix}/{path}"' in text
            fields = re.findall(r"<(title|h[1-6]|article)\b[^>]*>(.*?)</\1>", text, re.S)
            result[page["canonical_path"]] = [
                (tag, "".join(html.unescape(re.sub("<[^>]+>", "", body)).split()))
                for tag, body in fields
            ]
    return pages, result, [(site / name).read_bytes() for name in ("sitemap.xml", "rss.xml", "atom.xml")]


def browse(prefix):
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp) if prefix else site
        if prefix:
            (root / prefix).symlink_to(site.resolve(), target_is_directory=True)
        handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=str(root))
        with http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                url = f"http://127.0.0.1:{server.server_port}/{prefix}".rstrip("/") + "/"
                subprocess.run(["node", "browser.mjs", url], check=True, timeout=60)
            finally:
                server.shutdown()


for mount in ["", "portfolio", "preview", "blog"]:
    os.environ["APP_URL"] = f"https://example.org/{mount}"
    subprocess.run(["cargo", "run", "--locked", "--", "russet:build"], check=True)
    expected = inspect(mount)
    subprocess.run(["npm", "run", "export"], check=True)
    actual = inspect(mount)
    assert expected[0] == actual[0] and expected[2] == actual[2], mount
    for path, fields in expected[1].items():
        assert fields == actual[1][path], (path, fields, actual[1][path])
    files = list((site / "_russet/inertia").rglob("*.json"))
    assert len(files) == 14
    post = json.loads((site / "_russet/inertia/blog/second-post/index.json").read_text())["props"]["page"]
    assert post["previous"] == {"title": "Field notes", "slug": "field-notes", "permalink": "/blog/field-notes/"}
    assert post["next"] == {"title": "Hello, Russet", "slug": "hello-world", "permalink": "/blog/hello-world/"}
    for file in files:
        page = json.loads(file.read_text())
        assert "upcoming" not in file.read_text()
        assert page["url"].startswith(f"/{mount}/" if mount else "/")
    browse(mount)
    if mount == "portfolio":
        # Without the renderer, even a successful HTML response must fail closed.
        before = {p: p.read_bytes() for p in site.rglob("*") if p.is_file()}
        failure = subprocess.run(["cargo", "run", "--locked", "--features", "inertia",
                                  "--", "russet:build"], capture_output=True, text=True,
                                 env=dict(os.environ, INERTIA_SSR="false", SESSION_DRIVER="memory",
                                          CACHE_STORE="memory", APP_KEY="base64:" + "A" * 43 + "="))
        assert failure.returncode and "SSR unavailable" in failure.stdout + failure.stderr
        assert before == {p: p.read_bytes() for p in site.rglob("*") if p.is_file()}
        subprocess.run(["npm", "run", "export"], check=True,
                       env=dict(os.environ, RENDER_CONCURRENCY="1"))
        assert before == {p: p.read_bytes() for p in site.rglob("*") if p.is_file()}
        subprocess.run(["node", "node_modules/russet-inertia/export.mjs",
                        "cargo", "run", "--locked", "--features", "inertia",
                        "--", "russet:build", "--drafts"], check=True)
        for name in ("blog/upcoming/index.html", "_russet/inertia/blog/upcoming/index.json"):
            assert (Path("_site-drafts") / name).is_file()
            assert not (site / name).exists()
