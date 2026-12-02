#!/usr/bin/env python3
"""A tiny stand-in for GitHub's API, for trying the web app locally.

It answers the requests SimQ makes (repository, tree, contents, GraphQL for
files, and releases for uploaded files), keeps everything in memory, and
allows calls from web pages (CORS), like api.github.com does.

    python3 tools/mock_github.py                # listens on http://localhost:8787
    SIMQ_API_BASE=http://localhost:8787 trunk serve

Then use the team key  team/simq-data:mock_token_123  in the app. Any token of
at least ten characters is accepted, except one containing "denied". Reading
files works without a token too, as for a public repository (the door of a
server, see src/door).
"""
import base64
import hashlib
import json
import re
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, unquote, urlparse

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8787
BASE = f"http://localhost:{PORT}"

FILES = {}      # (repo, path) -> bytes
VERSION = [0]   # bumps on every change, used as the tree's ETag
RELEASES = {}   # tag -> {"id", "assets": {name: {"id", "bytes"}}}
ASSETS = {}     # asset id -> (tag, name)
NEXT_ID = [1]


def next_id():
    NEXT_ID[0] += 1
    return NEXT_ID[0]


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt, *args):
        sys.stderr.write("%s %s\n" % (self.command, self.path))

    def cors(self):
        self.send_header("Access-Control-Allow-Origin", "*")
        self.send_header("Access-Control-Allow-Headers", "Authorization, Accept, Content-Type, If-None-Match, X-GitHub-Api-Version")
        self.send_header("Access-Control-Allow-Methods", "GET, POST, PUT, DELETE, OPTIONS")
        self.send_header("Access-Control-Expose-Headers", "ETag, X-RateLimit-Remaining")

    def reply(self, code, body=b"", content_type="application/json", extra=None):
        if isinstance(body, (dict, list)):
            body = json.dumps(body).encode()
        self.send_response(code)
        self.cors()
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        for key, value in (extra or {}).items():
            self.send_header(key, value)
        self.end_headers()
        self.wfile.write(body)

    def body(self):
        length = int(self.headers.get("Content-Length") or 0)
        return self.rfile.read(length) if length else b""

    def authorised(self, anonymous_ok=False):
        auth = self.headers.get("Authorization", "")
        if not auth and anonymous_ok:
            return True
        token = auth.removeprefix("Bearer ")
        if len(token) < 10 or "denied" in token:
            self.reply(401, {"message": "Bad credentials"})
            return False
        return True

    def do_OPTIONS(self):
        self.reply(204)

    def route(self):
        url = urlparse(self.path)
        return url.path, parse_qs(url.query)

    def do_GET(self):
        if not self.authorised(anonymous_ok=True):
            return
        path, query = self.route()
        m = re.fullmatch(r"/repos/([^/]+)/([^/]+)", path)
        if m:
            return self.reply(200, {"default_branch": "main", "permissions": {"push": True}})
        m = re.fullmatch(r"/repos/([^/]+/[^/]+)/git/trees/([^/]+)", path)
        if m:
            repo = m.group(1)
            files = {p: b for (r, p), b in FILES.items() if r == repo}
            if not files:
                return self.reply(409, {"message": "Git Repository is empty."})
            etag = f'"v{VERSION[0]}"'
            if self.headers.get("If-None-Match") == etag:
                return self.reply(304)
            tree = [{"path": p, "type": "blob", "size": len(b), "sha": hashlib.sha1(b).hexdigest()}
                    for p, b in sorted(files.items())]
            return self.reply(200, {"tree": tree, "truncated": False}, extra={"ETag": etag})
        m = re.fullmatch(r"/repos/([^/]+/[^/]+)/contents/(.+)", path)
        if m:
            repo, name = m.group(1), unquote(m.group(2))
            raw = "raw" in self.headers.get("Accept", "")
            if (repo, name) in FILES:
                data = FILES[(repo, name)]
                if raw:
                    return self.reply(200, data, "application/octet-stream")
                return self.reply(200, {"type": "file", "path": name, "sha": hashlib.sha1(data).hexdigest()})
            children = [p for (r, p) in FILES if r == repo and p.startswith(name + "/") and "/" not in p[len(name) + 1:]]
            if children and not raw:
                return self.reply(200, [{"type": "file", "path": p, "name": p.rsplit("/", 1)[1],
                                         "sha": hashlib.sha1(FILES[(repo, p)]).hexdigest()} for p in sorted(children)])
            return self.reply(404, {"message": "Not Found"})
        m = re.fullmatch(r"/repos/[^/]+/[^/]+/releases/tags/(.+)", path)
        if m:
            release = RELEASES.get(m.group(1))
            if not release:
                return self.reply(404, {"message": "Not Found"})
            return self.reply(200, self.release_json(m.group(1)))
        m = re.fullmatch(r"/repos/[^/]+/[^/]+/releases/(\d+)/assets", path)
        if m:
            page = int(query.get("page", ["1"])[0])
            for tag, release in RELEASES.items():
                if release["id"] == int(m.group(1)):
                    assets = [self.asset_json(n, a) for n, a in release["assets"].items()]
                    return self.reply(200, assets if page == 1 else [])
            return self.reply(404, {"message": "Not Found"})
        m = re.fullmatch(r"/repos/[^/]+/[^/]+/releases/assets/(\d+)", path)
        if m and int(m.group(1)) in ASSETS:
            tag, name = ASSETS[int(m.group(1))]
            return self.reply(200, RELEASES[tag]["assets"][name]["bytes"], "application/octet-stream")
        self.reply(404, {"message": "Not Found"})

    def release_json(self, tag):
        release = RELEASES[tag]
        return {"id": release["id"],
                "upload_url": f"{BASE}/uploads/{release['id']}/assets{{?name,label}}"}

    def asset_json(self, name, asset):
        return {"id": asset["id"], "name": name, "size": len(asset["bytes"]),
                "state": "uploaded", "url": f"{BASE}/repos/x/y/releases/assets/{asset['id']}"}

    def do_PUT(self):
        if not self.authorised():
            return
        path, _ = self.route()
        m = re.fullmatch(r"/repos/([^/]+/[^/]+)/contents/(.+)", path)
        if not m:
            return self.reply(404, {"message": "Not Found"})
        key = (m.group(1), unquote(m.group(2)))
        payload = json.loads(self.body() or b"{}")
        if key in FILES and payload.get("sha") != hashlib.sha1(FILES[key]).hexdigest():
            return self.reply(422 if "sha" not in payload else 409, {"message": "sha wasn't supplied"})
        FILES[key] = base64.b64decode(payload.get("content", ""))
        VERSION[0] += 1
        self.reply(201, {"content": {"path": key[1]}})

    def do_POST(self):
        if not self.authorised():
            return
        path, query = self.route()
        if path == "/graphql":
            payload = json.loads(self.body() or b"{}")
            repository = {}
            owner_name = re.search(r'repository\(owner: "([^"]+)", name: "([^"]+)"\)', payload.get("query", ""))
            repo = "/".join(owner_name.groups()) if owner_name else ""
            for alias, expression in re.findall(r'(f\d+): object\(expression: "([^"]+)"\)', payload.get("query", "")):
                name = expression.split(":", 1)[1]
                data = FILES.get((repo, name))
                repository[alias] = None if data is None else {
                    "text": data.decode("utf-8", "replace"), "byteSize": len(data), "isBinary": False}
            return self.reply(200, {"data": {"repository": repository}})
        m = re.fullmatch(r"/repos/[^/]+/[^/]+/releases", path)
        if m:
            payload = json.loads(self.body() or b"{}")
            tag = payload["tag_name"]
            if tag in RELEASES:
                return self.reply(422, {"message": "already_exists"})
            RELEASES[tag] = {"id": next_id(), "assets": {}}
            return self.reply(201, self.release_json(tag))
        m = re.fullmatch(r"/uploads/(\d+)/assets", path)
        if m:
            name = query.get("name", [""])[0]
            for tag, release in RELEASES.items():
                if release["id"] == int(m.group(1)):
                    if name in release["assets"]:
                        return self.reply(422, {"message": "already_exists"})
                    asset_id = next_id()
                    release["assets"][name] = {"id": asset_id, "bytes": self.body()}
                    ASSETS[asset_id] = (tag, name)
                    return self.reply(201, self.asset_json(name, release["assets"][name]))
        self.reply(404, {"message": "Not Found"})

    def do_DELETE(self):
        self.body()  # read it, so the connection stays in step
        if not self.authorised():
            return
        path, _ = self.route()
        m = re.fullmatch(r"/repos/([^/]+/[^/]+)/contents/(.+)", path)
        if m:
            key = (m.group(1), unquote(m.group(2)))
            if key not in FILES:
                return self.reply(404, {"message": "Not Found"})
            del FILES[key]
            VERSION[0] += 1
            return self.reply(200, {"commit": {}})
        m = re.fullmatch(r"/repos/[^/]+/[^/]+/releases/assets/(\d+)", path)
        if m and int(m.group(1)) in ASSETS:
            tag, name = ASSETS.pop(int(m.group(1)))
            del RELEASES[tag]["assets"][name]
            return self.reply(204)
        self.reply(404, {"message": "Not Found"})


if __name__ == "__main__":
    print(f"mock GitHub on {BASE}", file=sys.stderr)
    ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
