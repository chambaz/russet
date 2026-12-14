"""Measure a local Russet checkout against the standalone example applications."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile


root = Path(__file__).resolve().parents[1]
target = Path(os.environ.get("CARGO_TARGET_DIR", root / "target")).resolve()


def measure(source, app, runs):
    with tempfile.TemporaryDirectory(prefix=f"{app}-") as folder:
        project = Path(folder)
        for name in ("content", "data", "public", "resources", "src", "source"):
            if (source / name).is_dir():
                ignore = shutil.ignore_patterns("archive") if app == "monochrome" and name == "content" else None
                shutil.copytree(source / name, project / name, ignore=ignore)
        shutil.copy(source / "Cargo.lock", project)
        if app in ("sidereal", "dayline"):
            shutil.copy(source / ("catalog.json" if app == "sidereal" else "timetable.json"), project)
        if app == "monochrome":
            subprocess.run([sys.executable, (source / "scripts/archive.py").resolve()], cwd=project, check=True)
        shutil.copy(source / ".env.example", project / ".env")
        manifest = (source / "Cargo.toml").read_text()
        dependency = f'russet = {{ path = {json.dumps(str(root))}, features = ["images"] }}'
        manifest, count = re.subn(r"^russet = .+$", lambda _: dependency, manifest, flags=re.M)
        if count != 1:
            raise ValueError(f"Expected one russet dependency in {source}")
        (project / "Cargo.toml").write_text(manifest)
        env = dict(os.environ, CARGO_TARGET_DIR=str(target), APP_URL="https://example.org/demo",
                   RENDER_CONCURRENCY="8")
        subprocess.run(["cargo", "build", "--release"], cwd=project, env=env, check=True)
        for run in range(runs + 1):
            report = json.loads(subprocess.check_output(
                [target / "release" / app, "russet:check", "--json"], cwd=project, env=env,
            ))
            if run:
                print(json.dumps(dict(app=app, run=run, **report)), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("examples", type=Path, help="path to russet-examples")
    parser.add_argument("--runs", type=int, default=3)
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")
    for name in ("sidereal", "dayline", "monochrome", "mise"):
        measure(args.examples / name, name, args.runs)
