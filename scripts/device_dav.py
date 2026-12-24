"""仅监听本机的设备测试网盘，同步文件保留为真实加密信封。"""
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import json
import threading


class DeviceDav(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def answer(self, status, data=b''):
        dav = self.server
        with dav.lock:
            dav.events.append((self.command, status))
        self.send_response(status)
        self.send_header('Content-Length', str(len(data)))
        self.send_header('ETag', dav.tag)
        self.end_headers()
        self.wfile.write(data)

    def authorized(self):
        if self.server.reject:
            self.answer(self.server.reject)
            return False
        if self.headers.get('Authorization') != 'Basic dTpw':
            self.answer(401)
            return False
        path = '/dav/movie-tracker/' + ('' if self.command == 'MKCOL' else 'snapshot.json.enc')
        if self.path != path:
            self.answer(400)
            return False
        return True

    def do_MKCOL(self):
        if self.authorized():
            self.answer(405 if self.server.path.exists() else 201)

    def do_GET(self):
        if self.path == '/v1/models':
            if self.headers.get('Authorization') == 'Bearer sample-vision':
                self.answer(200, b'{"data":[{"id":"sample-vision-vl"},{"id":"model-beta"}]}')
            else:
                self.answer(401)
            return
        if not self.authorized():
            return
        dav = self.server
        dav.reading.set()
        dav.release.wait(timeout=30)
        if dav.path.exists():
            self.answer(200, dav.path.read_bytes())
        else:
            self.answer(404)

    def do_POST(self):
        if self.path != '/v1/chat/completions':
            self.answer(404)
            return
        if self.headers.get('Authorization') != 'Bearer sample-vision':
            self.answer(401)
            return
        server = self.server
        server.tickets.append(json.loads(self.rfile.read(int(self.headers['Content-Length']))))
        server.reading.set()
        server.release.wait(timeout=30)
        content = '```json\n' + json.dumps({'title': '晚风吹过', 'seat': 'A3'}, ensure_ascii=False) + '\n```'
        body = json.dumps({'choices': [{'message': {'content': content}}]}).encode()
        try:
            self.answer(server.reject or 200, body if not server.reject else b'')
        except (BrokenPipeError, ConnectionResetError):
            pass  # 用户取消识别后，客户端会主动断开连接。

    def do_PUT(self):
        if not self.authorized():
            return
        dav = self.server
        data = self.rfile.read(int(self.headers['Content-Length']))
        with dav.lock:
            exists = dav.path.exists()
            valid = ((self.headers.get('If-Match') == dav.tag and 'If-None-Match' not in self.headers)
                     if exists else (self.headers.get('If-None-Match') == '*' and 'If-Match' not in self.headers))
            if not valid:
                self.answer(412)
                return
            envelope = json.loads(data)
            if set(envelope) != {'v', 'iter', 'salt', 'iv', 'data'} or envelope['v'] != 1:
                self.answer(400)
                return
            dav.revision += 1
            dav.tag = f'"rev-{dav.revision}"'
            if dav.conflicts:
                dav.conflicts -= 1
                self.answer(412)
                return
            dav.path.write_bytes(data)
            self.answer(204 if exists else 201)


@contextmanager
def device_dav(folder, port=0):
    folder = Path(folder)
    folder.mkdir(exist_ok=True, parents=True)
    with ThreadingHTTPServer(('127.0.0.1', port), DeviceDav) as dav:
        dav.lock = threading.RLock()
        dav.revision, dav.reject, dav.conflicts = 0, 0, 0
        dav.tag = '"rev-0"'
        dav.path = folder / 'snapshot.json.enc'
        dav.events = []
        dav.tickets = []
        dav.reading, dav.release = threading.Event(), threading.Event()
        dav.release.set()
        thread = threading.Thread(target=dav.serve_forever, daemon=True)
        thread.start()
        try:
            yield dav
        finally:
            dav.release.set()
            dav.shutdown()
            thread.join()


if __name__ == '__main__':
    import argparse
    parser = argparse.ArgumentParser()
    parser.add_argument('directory')
    parser.add_argument('--port', type=int, default=19764)
    parser.add_argument('--conflicts', type=int, default=0)
    args = parser.parse_args()
    with device_dav(args.directory, args.port) as dav:
        dav.conflicts = args.conflicts
        print('http://127.0.0.1:%d/dav' % dav.server_port, flush=True)
        try:
            while True:
                command = input()
                if command == 'quit':
                    break
                print(dav.events, flush=True)
        except (EOFError, KeyboardInterrupt):
            pass
