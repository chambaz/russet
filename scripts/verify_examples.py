"""Build the two editorial examples at the root and under a deployment prefix."""

import json
import os
from pathlib import Path
import subprocess
from xml.etree import ElementTree

EXAMPLES = Path(__file__).resolve().parents[1] / "examples"


def build(name, prefix):
    app = EXAMPLES / name
    subprocess.run(
        ["cargo", "run", "--locked", "--", "russet:build"],
        cwd=app,
        env=dict(os.environ, APP_URL="https://example.org" + prefix),
        check=True,
    )
    return app / "_site"


def read(path):
    return path.read_text(encoding="utf-8")


for prefix in ("", "/preview"):
    docs = build("documentation", prefix)
    index = json.loads(read(docs / "search.json"))
    assert {entry["url"] for entry in index} == {
        prefix + "/docs/start/",
        prefix + "/docs/reference/build/",
    }
    chapter = read(docs / "docs/start/index.html")
    assert f'href="{prefix}/docs/reference/build/#generate-files"' in chapter
    assert 'href="#preview"' in chapter and 'id="preview"' in chapter
    assert (docs / "giallo-dark.css").stat().st_size
    assert (docs / "giallo-light.css").stat().st_size
    assert f'src="{prefix}/search.js"' in read(docs / "index.html")

    news = build("publication", prefix)
    assert "Pitch" in read(news / "page/2/index.html")
    assert "Launch" in read(news / "tags/publishing/index.html")
    story = read(news / "stories/launch/index.html")
    assert "By Alex Kim" in story
    (cover,) = (news / "_russet/images").glob("*.webp")
    assert f'src="{prefix}/_russet/images/{cover.name}"' in story
    assert len(ElementTree.parse(news / "atom.xml").findall("{*}entry")) == 2
    assert len(ElementTree.parse(news / "rss.xml").findall("channel/item")) == 3
