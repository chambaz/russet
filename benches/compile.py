"""Compare clean and warm builds of a fresh consumer without changing the checkout."""
import json, os, subprocess, tempfile, time
from pathlib import Path
root = Path(__file__).resolve().parents[1]
for highlighting in (False, True):
    with tempfile.TemporaryDirectory() as tmp:
        app = Path(tmp)
        (app / "src").mkdir()
        source = app / "src/lib.rs"
        for file in ("src/lib.rs", "src/main.rs"):
            (app / file).write_text((root / "examples/personal-site" / file).read_text())
        manifest = (root / "examples/personal-site/Cargo.toml").read_text()
        manifest = manifest.replace('"../.."', json.dumps(str(root))).replace("default-features = false", f"default-features = {str(highlighting).lower()}", 1)
        (app / "Cargo.toml").write_text(manifest)
        env = dict(os.environ, CARGO_TARGET_DIR=str(app / "target"), CARGO_PROFILE_DEV_DEBUG="0")
        subprocess.run(["cargo", "generate-lockfile"], cwd=app, env=env, check=True)
        for run in ("cold", "incremental"):
            if run == "incremental":
                source.write_text(source.read_text() + "\n// edit\n")
            start = time.monotonic()
            subprocess.run(["cargo", "build", "--locked"], cwd=app, env=env, check=True)
            print(json.dumps(dict(run=run, highlighting=highlighting, seconds=time.monotonic()-start)), flush=True)
