"""Test host: serve the published files and proxy one prefix to a Laravel example."""
from contextlib import contextmanager
from http.client import HTTPConnection
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import secrets
import socket
import subprocess
import threading
import time
from urllib.parse import urlsplit


@contextmanager
def live_site(example, mount, live_path, features=(), build=None, strip_mount=False):
    class Host(SimpleHTTPRequestHandler):
        def do_GET(self):
            path = urlsplit(self.path).path
            if path == live_path or path.startswith(live_path + "/"):
                return self.proxy()
            # Laravel's live Vite tags refer to /build/ at the origin root.
            if path.startswith(mount):
                self.path = "/" + self.path[len(mount):]
            elif not path.startswith("/build/"):
                return self.send_error(404)
            self.directory = str(Path("_site").resolve())
            super().do_GET()

        def proxy(self):
            conn = HTTPConnection("127.0.0.1", port, timeout=5)
            try:
                body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
                target = "/" + self.path[len(mount):] if strip_mount else self.path
                conn.request(self.command, target, body, dict(self.headers))
                response = conn.getresponse()
                self.send_response(response.status)
                for key, value in response.getheaders():
                    if key.lower() not in ("connection", "transfer-encoding"):
                        self.send_header(key, value)
                self.end_headers()
                self.wfile.write(response.read())
            finally:
                conn.close()

        do_POST = proxy

    with ThreadingHTTPServer(("127.0.0.1", 0), Host) as server:
        url = f"http://127.0.0.1:{server.server_port}{mount}"
        env = dict(os.environ, APP_URL=url, ASSET_URL=mount.rstrip("/"),
                   APP_KEY=secrets.token_hex(16), APP_DEBUG="false", INERTIA_SSR="false",
                   SESSION_DRIVER="memory", CACHE_STORE="memory")
        cargo = ["cargo", "run", "--locked", "--example", example, *features, "--"]
        subprocess.run(build or [*cargo, "russet:build"], env=env, check=True)
        subprocess.run(["cargo", "build", "--locked", "--example", example, *features], check=True)
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
        threading.Thread(target=server.serve_forever, daemon=True).start()
        with subprocess.Popen([*cargo, "serve", "--host=127.0.0.1", f"--port={port}"], env=env) as app:
            try:
                deadline = time.monotonic() + 15
                while True:
                    try:
                        with socket.create_connection(("127.0.0.1", port), timeout=1):
                            break
                    except ConnectionRefusedError:
                        if app.poll() is not None or time.monotonic() > deadline:
                            raise
                        time.sleep(0.1)
                yield url
            finally:
                app.terminate()
                server.shutdown()
