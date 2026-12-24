"""Android 与 HarmonyOS 冒烟测试共用的临时 WebDAV 服务。"""
import threading
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler
from socketserver import ThreadingTCPServer


class Dav(BaseHTTPRequestHandler):
    def etag(self):
        if self.path.startswith("/dav/"):
            return f'V{self.server.version}._~+/=-'
        return f'"{self.server.version}"'

    def reply(self, status, body=b""):
        self.server.events.append((self.command, status))
        self.send_response(status)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("ETag", self.etag())
        self.end_headers()
        self.wfile.write(body)

    def do_MKCOL(self):
        self.reply(405 if self.server.snapshot else 201)

    def do_GET(self):
        self.reply(200 if self.server.snapshot else 404, self.server.snapshot)

    def do_PUT(self):
        data = self.rfile.read(int(self.headers["Content-Length"]))
        if not self.server.snapshot:
            allowed = self.headers.get("If-None-Match") == "*" and "If-Match" not in self.headers
        else:
            allowed = self.headers.get("If-Match") == self.etag() and "If-None-Match" not in self.headers
        if not allowed:
            return self.reply(412)
        if self.server.version in (1, 3):
            self.server.version += 1
            return self.reply(412)
        self.server.snapshot = data
        self.server.version += 1
        self.reply(201)


@contextmanager
def dav_server():
    with ThreadingTCPServer(("127.0.0.1", 0), Dav) as server:
        server.snapshot = b""
        server.version = 0
        server.events = []
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            yield server.server_address[1]
            assert server.events == [
                ("MKCOL", 201), ("GET", 404), ("PUT", 201),
                ("MKCOL", 405), ("GET", 200), ("PUT", 412), ("GET", 200), ("PUT", 201),
                ("MKCOL", 405), ("GET", 200),
                ("MKCOL", 405), ("GET", 200), ("PUT", 412), ("GET", 200), ("PUT", 201),
                ("MKCOL", 405), ("GET", 200),
            ], server.events
        finally:
            server.shutdown()
