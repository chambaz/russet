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


def inspect():
    pages = json.loads((site / ".russet-manifest.json").read_text())["pages"]
    result = {}
    for page in pages:
        file = site / page["output_path"]
        if file.suffix == ".html" and not page.get("redirect"):
            text = file.read_text()
            fields = re.findall(r"<(title|h[1-6]|article)\b[^>]*>(.*?)</\1>", text, re.S)
            result[page["canonical_path"]] = [
                (tag, "".join(html.unescape(re.sub("<[^>]+>", "", body)).split()))
                for tag, body in fields
            ]
    return pages, result, (site / "sitemap.xml").read_bytes()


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


for mount in ["", "portfolio", "blog"]:
    os.environ["APP_URL"] = f"https://example.org/{mount}"
    subprocess.run(["cargo", "run", "--locked", "--", "russet:build"], check=True)
    expected = inspect()
    subprocess.run(["npm", "run", "export"], check=True)
    actual = inspect()
    assert expected[0] == actual[0] and expected[2] == actual[2], mount
    for path, fields in expected[1].items():
        assert fields == actual[1][path], (path, fields, actual[1][path])
    files = list((site / "_russet/inertia").rglob("*.json"))
    assert len(files) == 14
    for file in files:
        page = json.loads(file.read_text())
        assert "upcoming" not in file.read_text()
        assert page["url"].startswith(f"/{mount}/" if mount else "/")
    browse(mount)
