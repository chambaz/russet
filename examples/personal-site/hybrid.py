import os
from pathlib import Path
import subprocess
from live_site import live_site

mount = "/preview/caf%C3%A9/"
os.environ["VITE_HYBRID_BASE"] = mount
with live_site("hybrid", mount, mount + "account", ["--features", "inertia"],
               ["npm", "run", "export"]) as url:
    for folder in ["_site", "_site/_russet/inertia"]:
        assert not (Path(folder) / "account").exists()
    subprocess.run(["node", "hybrid.mjs", url], check=True, timeout=60)
