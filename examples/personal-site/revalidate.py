"""Run under the exporter's SSR process, with one Vite build for both generations."""
import json
import os
from pathlib import Path
import subprocess

site = Path("_site")
html = site / "featured/index.html"
data = site / "_russet/inertia/featured/index.json"
other = site / "_russet/inertia/projects/rust/index.json"


def run(*args, featured="rust", success=True):
    output = subprocess.run(
        ["cargo", "run", "--quiet", "--locked", "--example", "revalidate",
         "--features", "inertia", "--", *args],
        env=dict(os.environ, FEATURED=featured), capture_output=True, text=True)
    assert (output.returncode == 0) == success, output.stdout + output.stderr
    return output.stdout


def check(slug):
    assert f"<h1>{slug}</h1>" in html.read_text()
    page = json.loads(data.read_text())
    assert page["props"]["slug"] == slug
    assert page["url"] == "/demo/featured/"
    assert page["version"] == json.loads(other.read_text())["version"]


run("russet:build")
check("rust")
original = other.read_bytes()
refresh = ["russet:revalidate", "/featured/"]
impact = json.loads(run(*refresh, "--dry-run", featured="laravel"))
assert impact["reuse"] == ["/projects/laravel/", "/projects/rust/"]
assert "/blog/" in impact["rebuild"] and "/rss.xml" in impact["rebuild"]
check("rust")
run(*refresh, featured="laravel")
check("laravel")
assert other.read_bytes() == original
manifest = site / ".russet-manifest.json"
saved = manifest.read_bytes()
metadata = json.loads(saved)
del metadata["revalidation"]["pages"]["/projects/rust/"]["json"]
manifest.write_text(json.dumps(metadata))
run(*refresh, success=False)
assert other.read_bytes() == original
manifest.write_bytes(saved)
other.write_text("{}")
run(*refresh, success=False)
assert json.loads(data.read_text())["props"]["slug"] == "laravel"
assert "<h1>laravel</h1>" in html.read_text()
other.write_bytes(original)
