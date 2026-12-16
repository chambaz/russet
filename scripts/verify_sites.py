"""Build both applications and verify the published documents as a static host would."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import xml.etree.ElementTree as XML

ROOT = Path(__file__).resolve().parents[1]
ORIGIN = "https://example.com"
NS = "{http://www.w3.org/2005/Atom}"


def inventory(folder):
    return {file.relative_to(folder).as_posix(): hashlib.sha256(file.read_bytes()).digest()
            for file in folder.rglob("*") if file.is_file()}


def verify(folder, prefix):
    env = dict(os.environ, APP_URL=ORIGIN + prefix)
    out = folder / "_site"

    def command(action, *args):
        subprocess.run(["cargo", "run", "--locked", "--", "russet:" + action, *args],
                       cwd=folder, env=env, check=True)
        if folder.name == "site" and action == "build":
            subprocess.run(["npm", "run", "highlight"], cwd=folder, check=True)

    command("check")
    command("build")
    files = inventory(out)
    command("build")
    assert files == inventory(out), "a second build changed the output"
    manifest = json.loads((out / ".russet-manifest.json").read_text())
    pages = manifest["pages"]
    urls = {ORIGIN + prefix + p["canonical_path"] for p in pages}
    generated = {Path(p["output_path"]).as_posix() for p in pages}
    public = {p.relative_to(folder / "public").as_posix()
              for p in (folder / "public").rglob("*") if p.is_file()}
    assert len(urls) == len(pages) == len(generated)
    assert set(files) == generated | public | {"sitemap.xml", ".russet-manifest.json"}
    assert all(p["redirect"].startswith(prefix + "/") for p in pages if p.get("redirect"))
    sitemap = {loc.text for loc in XML.parse(out / "sitemap.xml").iterfind(".//{*}loc")}
    expected = {ORIGIN + prefix + p["canonical_path"] for p in pages
                if p["output_path"].endswith(".html") and not p.get("redirect")
                and not p.get("noindex") and p["canonical_path"] != "/404.html"}
    assert sitemap == expected, sitemap ^ expected
    if folder.name == "site":
        for path in ("index.html", "docs/markdown/index.html"):
            html = (out / path).read_text()
            assert '<code class="language-rust"><span style="color:light-dark(' in html
        assert '<code class="language-text">' in (out / "index.html").read_text()
        index = json.loads((out / "search.json").read_text())
        docs = {row["url"] for row in index}
        assert prefix + "/docs/formal-verification/" in docs
        assert prefix + "/docs/creating-content/" in docs
        assert all(ORIGIN + url in sitemap for url in docs)
        for p in pages:
            path = p["canonical_path"]
            if path.endswith("/"):
                html = (out / p["output_path"]).read_text()
                assert f'rel="canonical" href="{ORIGIN}{prefix}{path}"' in html
                assert f'property="og:url" content="{ORIGIN}{prefix}{path}"' in html
        assert "guides/troubleshooting/index.md" in (out / "docs/guides/troubleshooting/index.html").read_text()
        return
    assert "blog/upcoming/index.html" not in generated
    assert f'href="{prefix}/blog/page/2/"' in (out / "blog/index.html").read_text()
    assert "blog/field-notes/checklist.txt" in generated
    assert "projects/laravel/index.html" in generated
    rss = XML.parse(out / "rss.xml")
    atom = XML.parse(out / "atom.xml")
    items = {link.text for link in rss.findall("./channel/item/link")}
    entries = {link.text for link in atom.findall(f"./{NS}entry/{NS}id")}
    assert items == entries and len(items) == 3 and items <= sitemap
    for feed in (rss, atom):
        assert ORIGIN + prefix + "/blog/field-notes/checklist.txt" in "".join(feed.getroot().itertext())
    command("build", "--drafts")
    assert (folder / "_site-drafts/blog/upcoming/index.html").exists()
    assert inventory(out) == files


if __name__ == "__main__":
    for name in ["examples/personal-site", "site"]:
        for path in ["/preview", ""]:
            verify(ROOT / name, path)
    # The deployment prefix can also be the first segment of a route.
    verify(ROOT / "site", "/docs")
