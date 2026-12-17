#!/usr/bin/env python3
"""Zero-dependency compressed static HTTP server for Decadence Rune (web/)."""

from __future__ import annotations

import gzip
import mimetypes
import sys
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urlsplit

WEB_ROOT = Path(__file__).resolve().parent

CONTENT_TYPES = {
    ".wasm": "application/wasm",
    ".js": "application/javascript; charset=utf-8",
    ".mjs": "application/javascript; charset=utf-8",
    ".html": "text/html; charset=utf-8",
    ".htm": "text/html; charset=utf-8",
    ".css": "text/css; charset=utf-8",
    ".json": "application/json; charset=utf-8",
    ".svg": "image/svg+xml",
    ".png": "image/png",
    ".jpg": "image/jpeg",
    ".jpeg": "image/jpeg",
    ".webp": "image/webp",
    ".ico": "image/x-icon",
    ".txt": "text/plain; charset=utf-8",
}

COMPRESSIBLE_EXTS = {
    ".wasm",
    ".js",
    ".mjs",
    ".html",
    ".htm",
    ".css",
    ".json",
    ".svg",
    ".txt",
}


def parse_accept_encoding(header: str | None) -> set[str]:
    """Return the set of accepted encodings with q > 0."""
    if not header:
        return set()
    accepted: set[str] = set()
    for part in header.split(","):
        pieces = [p.strip() for p in part.split(";") if p.strip()]
        if not pieces:
            continue
        enc = pieces[0].lower()
        q = 1.0
        for param in pieces[1:]:
            if param.lower().startswith("q="):
                try:
                    q = float(param[2:].strip())
                except ValueError:
                    q = 0.0
        if q > 0.0:
            accepted.add(enc)
    return accepted


def content_type_for(path: Path) -> str:
    ext = path.suffix.lower()
    if ext in CONTENT_TYPES:
        return CONTENT_TYPES[ext]
    guessed, _ = mimetypes.guess_type(str(path))
    return guessed or "application/octet-stream"


def resolve_path(url_path: str) -> Path | None:
    raw = unquote(urlsplit(url_path).path)
    if not raw or raw == "/":
        rel = "index.html"
    else:
        rel = raw.lstrip("/")
    candidate = (WEB_ROOT / rel).resolve()
    try:
        candidate.relative_to(WEB_ROOT)
    except ValueError:
        return None
    if candidate.is_dir():
        candidate = candidate / "index.html"
    if not candidate.is_file():
        return None
    return candidate


class CompressedStaticHandler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def do_HEAD(self) -> None:
        self._serve(send_body=False)

    def do_GET(self) -> None:
        self._serve(send_body=True)

    def _serve(self, *, send_body: bool) -> None:
        target = resolve_path(self.path)
        if target is None:
            body = b"404 Not Found\n"
            self.send_response(HTTPStatus.NOT_FOUND)
            self.send_header("Content-Type", "text/plain; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            if send_body:
                self.wfile.write(body)
            return

        orig_stat = target.stat()
        ctype = content_type_for(target)
        accepted = parse_accept_encoding(self.headers.get("Accept-Encoding"))

        encoding: str | None = None
        served_path: Path | None = None
        payload: bytes | None = None

        # 1. Prefer pre-compressed Brotli (.br) when fresh.
        # Compare at 1-second granularity because `brotli` and `gzip` copy
        # source mtimes with 1s / 1µs precision (truncating sub-second ns).
        if "br" in accepted:
            br_path = Path(f"{target}.br")
            if br_path.is_file():
                br_stat = br_path.stat()
                if int(br_stat.st_mtime) >= int(orig_stat.st_mtime):
                    encoding = "br"
                    served_path = br_path

        # 2. Fall back to pre-compressed gzip (.gz) when fresh.
        if encoding is None and "gzip" in accepted:
            gz_path = Path(f"{target}.gz")
            if gz_path.is_file():
                gz_stat = gz_path.stat()
                if int(gz_stat.st_mtime) >= int(orig_stat.st_mtime):
                    encoding = "gzip"
                    served_path = gz_path

        # 3. Fall back to on-the-fly gzip for compressible assets.
        if encoding is None and "gzip" in accepted and target.suffix.lower() in COMPRESSIBLE_EXTS:
            encoding = "gzip"
            etag = f'"gzip-otf-{orig_stat.st_mtime_ns:x}-{orig_stat.st_size:x}"'
            if self._check_not_modified(etag, target):
                return
            payload = gzip.compress(target.read_bytes(), compresslevel=6)
        else:
            file_to_read = served_path or target
            st = file_to_read.stat()
            enc_tag = encoding or "identity"
            etag = f'"{enc_tag}-{st.st_mtime_ns:x}-{st.st_size:x}"'
            if self._check_not_modified(etag, target):
                return
            content_length = st.st_size

        if payload is not None:
            content_length = len(payload)

        self.send_response(HTTPStatus.OK)
        self.send_header("Content-Type", ctype)
        if encoding:
            self.send_header("Content-Encoding", encoding)
        self.send_header("Vary", "Accept-Encoding")
        self.send_header("Cache-Control", self._cache_control(target))
        self.send_header("ETag", etag)
        self.send_header("Content-Length", str(content_length))
        self.end_headers()

        if not send_body:
            return

        if payload is not None:
            self.wfile.write(payload)
        else:
            file_to_read = served_path or target
            with file_to_read.open("rb") as fh:
                while True:
                    chunk = fh.read(256 * 1024)
                    if not chunk:
                        break
                    self.wfile.write(chunk)

    def _cache_control(self, target: Path) -> str:
        # Use no-cache + ETag everywhere so browsers cache across reloads
        # while revalidating cheaply and never getting stuck on stale dev builds.
        if target.name == "index.html":
            return "no-cache"
        return "no-cache"

    def _check_not_modified(self, etag: str, target: Path) -> bool:
        inm = self.headers.get("If-None-Match")
        if inm and (inm.strip() == etag or etag in [t.strip() for t in inm.split(",")]):
            self.send_response(HTTPStatus.NOT_MODIFIED)
            self.send_header("ETag", etag)
            self.send_header("Vary", "Accept-Encoding")
            self.send_header("Cache-Control", self._cache_control(target))
            self.end_headers()
            return True
        return False


class ReusableThreadingHTTPServer(ThreadingHTTPServer):
    allow_reuse_address = True


def main(argv: list[str]) -> int:
    port = 8080
    if len(argv) > 1:
        try:
            port = int(argv[1])
        except ValueError:
            print(f"Usage: python3 {argv[0]} [port]", file=sys.stderr)
            return 2

    server = ReusableThreadingHTTPServer(("0.0.0.0", port), CompressedStaticHandler)
    print(f"==> Serving {WEB_ROOT} at http://0.0.0.0:{port}/ (br/gzip enabled)", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\n==> Server stopped.", flush=True)
    finally:
        server.server_close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
