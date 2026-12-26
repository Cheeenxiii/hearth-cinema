"""A pretend film server for the walk of Hearth Cinema: a series of two episodes
and a few films. Usage: server.py <video> <picture>. Prints its port."""

import json
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

VIDEO, PICTURE = (open(path, "rb").read() for path in sys.argv[1:3])


def title(identifier, name, kind, **more):
    return {"Id": identifier, "Name": name, "Type": kind, "ProductionYear": 2020,
            "Overview": "About it.", "Genres": ["Comedy"], "UserData": {},
            "DateCreated": "2026-01-01T10:00:00Z",
            "ImageTags": {"Primary": "a"}, "BackdropImageTags": ["b"], **more}


def episode(number, position=0):
    data = {"PlaybackPositionTicks": position}
    if position:
        data["LastPlayedDate"] = "2026-01-02T10:00:00Z"
    return title(f"e{number}", f"Episode {number}", "Episode", SeriesId="show", SeriesName="A Series",
                 ParentIndexNumber=1, IndexNumber=number, RunTimeTicks=600000000, UserData=data)


TITLES = [title("show", "A Series", "Series")] + [
    title(f"f{number}", f"Film {number}", "Movie", RunTimeTicks=54000000000) for number in range(1, 7)]


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def send(self, body, kind="application/json", code=200):
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        try:
            self.wfile.write(body)
        except OSError:
            pass

    def do_POST(self):
        self.rfile.read(int(self.headers.get("content-length") or 0))
        self.send(b"", code=204)

    def do_GET(self):
        url = urlparse(self.path)
        query, path = parse_qs(url.query), url.path
        answer = {"Items": []}
        if "/Images/" in path:
            return self.send(PICTURE, "image/jpeg")
        if path.startswith("/Videos/"):
            return self.send(VIDEO, "video/x-matroska")
        if path == "/System/Info/Public":
            answer = {"Id": "srv", "ServerName": "Films", "ProductName": "Jellyfin Server",
                      "Version": "10.11.0", "StartupWizardCompleted": True}
        elif path == "/Users/Me":
            answer = {"Id": "alice", "Name": "Alice", "Configuration": {}}
        elif path == "/Localization/Cultures":
            answer = []
        elif path == "/UserItems/Resume":
            answer = {"Items": [episode(1, 200000000)]}
        elif path == "/Shows/show/Episodes":
            answer = {"Items": [episode(1, 200000000), episode(2)]}
        elif path == "/Items" and "Movie" in query.get("includeItemTypes", [""])[0]:
            if query.get("startIndex", ["0"])[0] == "0":
                answer = {"Items": TITLES}
        elif path.startswith("/Items/") and path.count("/") == 2:
            answer = {"Id": path[7:], "Type": "Episode", "MediaStreams": [], "MediaSources": []}
        self.send(json.dumps(answer).encode())


server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
print(server.server_address[1], flush=True)
server.serve_forever()
