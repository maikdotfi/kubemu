#!/usr/bin/env python3
"""A read-only registry needing Basic auth, for scripts/real-pod-check.sh.

usage: basic-auth-registry.py BLOBS_DIR MANIFEST_DIGEST USER:PASSWORD PORT_FILE

Serves the manifest MANIFEST_DIGEST (a blob in BLOBS_DIR, a kubemu image
store's blobs/sha256) under any repository and tag, and the blobs in
BLOBS_DIR, on 127.0.0.1 (plain HTTP, as for any loopback registry). Every
request without the credentials gets 401 with a Basic challenge. Writes
its port to PORT_FILE.
"""
import base64
import http.server
import json
import os
import re
import sys

blobs, manifest_digest, userpass, port_file = sys.argv[1:5]
want = "Basic " + base64.b64encode(userpass.encode()).decode()


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def send(self, status, body=b"", headers=()):
        self.send_response(status)
        for k, v in headers:
            self.send_header(k, v)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    def do_GET(self):
        if self.headers.get("Authorization") != want:
            return self.send(401, b"{}", [("WWW-Authenticate", 'Basic realm="kubemu"')])
        if self.path == "/v2/":
            return self.send(200, b"{}")
        m = re.fullmatch(r"/v2/.+/(manifests|blobs)/([^/]+)", self.path)
        if not m:
            return self.send(404)
        kind, ref = m.groups()
        digest = manifest_digest if kind == "manifests" and not ref.startswith("sha256:") else ref
        path = os.path.join(blobs, digest.removeprefix("sha256:"))
        if not re.fullmatch(r"sha256:[0-9a-f]{64}", digest) or not os.path.isfile(path):
            return self.send(404)
        with open(path, "rb") as f:
            body = f.read()
        headers = [("Docker-Content-Digest", digest)]
        if kind == "manifests":
            headers.append(("Content-Type", json.loads(body)["mediaType"]))
        self.send(200, body, headers)

    do_HEAD = do_GET


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
with open(port_file, "w") as f:
    f.write(str(server.server_address[1]))
server.serve_forever()
