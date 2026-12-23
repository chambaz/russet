from pathlib import Path
import subprocess
from live_site import live_site

mount = "/preview/caf%C3%A9/"
with live_site("fragments", mount, mount + "account", strip_mount=True) as url:
    assert not Path("_site/account").exists()
    assert "Saved:" not in Path("_site/reading/index.html").read_text()
    subprocess.run(["node", "fragments.mjs", url], check=True, timeout=60)
