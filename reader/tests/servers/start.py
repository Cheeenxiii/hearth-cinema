#!/usr/bin/env python3
"""Starts a Komga, a Kavita and a Jellyfin, for the tests that read from real servers.

    start.py DIRECTORY    writes books there, and starts the servers over them
    docker rm --force reader-komga reader-kavita reader-jellyfin    stops them
"""

import base64
import json
import struct
import subprocess
import sys
import time
import urllib.error
import urllib.request
import zipfile
import zlib
from pathlib import Path

KOMGA_IMAGE = "gotson/komga@sha256:3585021bc37f2a6dd4247c7501c918cf5d760f4e20aaded6cbdc02730369e115"
KAVITA_IMAGE = "jvmilazz0/kavita@sha256:699638256eaf484bb634deb9a68dbf93b9aeb77562bfe2f90c9b57dbdfff2571"
JELLYFIN_IMAGE = "jellyfin/jellyfin@sha256:fea863d0cd9ec445985d9c75fc6ed64e38a1d2766cf0c250a33d553f4fc1b771"
KOMGA = "http://localhost:25600"
KAVITA = "http://localhost:5000"
JELLYFIN = "http://localhost:8096"
NAME, EMAIL, PASSWORD = "reader", "reader@example.org", "potion12"

PAGES = 10
ABOUT_MANGA = """<?xml version="1.0"?>
<ComicInfo>
  <Series>Harbour</Series><Number>{number}</Number><Volume>{number}</Volume>
  <Writer>Ada Writer</Writer><Summary>A lighthouse and its keeper.</Summary>
  <Genre>Mystery</Genre><Manga>YesAndRightToLeft</Manga>
</ComicInfo>"""
# How Kavita calls them, each with the only sources of metadata it accepts.
COMIC = {"type": 1, "metadataProvider": 2}
MANGA = {"type": 0, "metadataProvider": 3}
NOVEL = {"type": 2, "metadataProvider": 2}
# By library: its directory, its kind, and its books.
LIBRARIES = {
    "Comics": ("comics", COMIC, [f"Orchard/Orchard T{n:02}.cbz" for n in (1, 2, 3)]),
    "Mangas": ("mangas", MANGA, [f"Harbour/Harbour T{n:02}.cbz" for n in (1, 2, 3, 4)]),
    "Webtoons": ("webtoons", MANGA, [f"Tide/Tide Chapter {n}.cbz" for n in (1, 2)]),
    "Novels": ("novels", NOVEL, ["Lantern/Lantern.epub"]),
}

CONTAINER = """<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles>
  <rootfile full-path="OPS/book.opf" media-type="application/oebps-package+xml"/>
</rootfiles></container>"""
# Its cover is in the order of its files, but is not to be read in it.
PACKAGE = """<?xml version="1.0"?>
<package version="3.0" unique-identifier="id" xmlns="http://www.idpf.org/2007/opf">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="id">urn:uuid:5b7c1f0e-2f0b-4a63-9a53-0d3d5c0f7a11</dc:identifier>
    <dc:title>Lantern</dc:title><dc:creator>Eve Writer</dc:creator>
    <dc:language>en</dc:language><dc:subject>Night</dc:subject>
    <dc:description>A lantern on a boat.</dc:description>
    <meta property="dcterms:modified">2026-01-01T00:00:00Z</meta>
  </metadata>
  <manifest>
    <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
    <item id="picture" href="cover.png" media-type="image/png" properties="cover-image"/>
    <item id="cover" href="cover.xhtml" media-type="application/xhtml+xml"/>
    <item id="part1" href="part%201.xhtml" media-type="application/xhtml+xml"/>
    <item id="part2" href="part%202.xhtml" media-type="application/xhtml+xml"/>
    <item id="part3" href="part%203.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine>
    <itemref idref="cover" linear="no"/>
    <itemref idref="part1"/><itemref idref="part2"/><itemref idref="part3"/>
  </spine>
</package>"""
PART = """<?xml version="1.0"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>{title}</title></head><body>{body}</body></html>"""


def picture(width: int, height: int, shade: int) -> bytes:
    """A PNG of one shade of grey."""

    def chunk(kind: bytes, content: bytes) -> bytes:
        checksum = struct.pack(">I", zlib.crc32(kind + content))
        return struct.pack(">I", len(content)) + kind + content + checksum

    header = struct.pack(">IIBBBBB", width, height, 8, 0, 0, 0, 0)
    lines = (b"\0" + bytes([shade]) * width) * height
    content = chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(lines))
    return b"\x89PNG\r\n\x1a\n" + content + chunk(b"IEND", b"")


def write_books(root: Path) -> None:
    for directory, _, books in LIBRARIES.values():
        for number, book in enumerate(books, 1):
            path = root / directory / book
            if path.suffix == ".epub":
                write_novel(path)
                continue
            path.parent.mkdir(parents=True, exist_ok=True)
            with zipfile.ZipFile(path, "w") as archive:
                for page in range(PAGES):
                    # No two are the same: a server takes those for one book.
                    content = picture(200, 300 + number, 20 * page + len(book))
                    archive.writestr(f"{page + 1:03}.png", content)
                if directory == "mangas":
                    archive.writestr("ComicInfo.xml", ABOUT_MANGA.format(number=number))


def write_novel(path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    parts = range(1, 4)
    links = "".join(f'<li><a href="part%20{n}.xhtml">Part {n}</a></li>' for n in parts)
    files = {
        "META-INF/container.xml": CONTAINER,
        "OPS/book.opf": PACKAGE,
        "OPS/nav.xhtml": PART.format(
            title="Contents", body=f'<nav epub:type="toc"><ol>{links}</ol></nav>'
        ),
        "OPS/cover.png": picture(200, 300, 90),
        "OPS/cover.xhtml": PART.format(title="Cover", body='<p><img src="cover.png" alt=""/></p>'),
    }
    for number in parts:
        lines = (f"<p>The boat goes on, and night {n} comes.</p>" for n in range(1000 * number))
        body = f"<h1>Part {number}</h1>{''.join(lines)}"
        files[f"OPS/part {number}.xhtml"] = PART.format(title=f"Part {number}", body=body)
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as book:
        # It comes first, as it is.
        book.writestr("mimetype", "application/epub+zip", zipfile.ZIP_STORED)
        for name, content in files.items():
            book.writestr(name, content)


def fetch(url: str, body: object = None, **headers: str) -> bytes:
    data = None if body is None else json.dumps(body).encode()
    headers = {name.replace("_", "-"): value for name, value in headers.items()}
    request = urllib.request.Request(url, data, {"Content-Type": "application/json", **headers})
    # It is on this computer, whatever the proxy.
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    with opener.open(request, timeout=30) as answer:
        return answer.read()


def ask(url: str, body: object = None, **headers: str) -> object:
    return json.loads(fetch(url, body, **headers) or "null")


def wait(what: str, is_ready) -> None:
    deadline = time.monotonic() + 90
    while time.monotonic() < deadline:
        try:
            if is_ready():
                return
        except (urllib.error.URLError, OSError):
            pass
        time.sleep(1)
    sys.exit(f"{what} is not ready")


def start(name: str, image: str, port: int, root: Path) -> None:
    command = ["docker", "run", "--detach", "--name", name, "--publish", f"{port}:{port}"]
    subprocess.run([*command, "--volume", f"{root}:/data:ro", image], check=True)


def set_up_komga() -> None:
    wait("Komga", lambda: fetch(f"{KOMGA}/api/v1/claim"))
    ask(f"{KOMGA}/api/v1/claim", {}, X_Komga_Email=EMAIL, X_Komga_Password=PASSWORD)
    login = base64.b64encode(f"{EMAIL}:{PASSWORD}".encode()).decode()
    reader = {"Authorization": f"Basic {login}"}
    choices = {
        "importComicInfoBook": True,
        "importComicInfoSeries": True,
        "importComicInfoCollection": False,
        "importComicInfoReadList": False,
        "importComicInfoSeriesAppendVolume": False,
        "importEpubBook": True,
        "importEpubSeries": True,
        "importMylarSeries": False,
        "importLocalArtwork": False,
        "importBarcodeIsbn": False,
        "scanForceModifiedTime": False,
        "scanInterval": "DISABLED",
        "scanOnStartup": False,
        "scanCbx": True,
        "scanPdf": False,
        "scanEpub": True,
        "scanDirectoryExclusions": [],
        "repairExtensions": False,
        "convertToCbz": False,
        "emptyTrashAfterScan": False,
        "seriesCover": "FIRST",
        "hashFiles": False,
        "hashPages": False,
        "hashKoreader": False,
        "analyzeDimensions": True,
    }
    for name, (directory, _, _) in LIBRARIES.items():
        library = {"name": name, "root": f"/data/{directory}", **choices}
        ask(f"{KOMGA}/api/v1/libraries", library, **reader)

    def is_read() -> bool:
        listed = ask(f"{KOMGA}/api/v1/books/list?unpaged=true", {}, **reader)
        states = [book["media"]["status"] for book in listed["content"]]
        books = sum(len(books) for _, _, books in LIBRARIES.values())
        return len(states) == books and set(states) == {"READY"}

    wait("the library of Komga", is_read)


def set_up_kavita() -> None:
    wait("Kavita", lambda: fetch(f"{KAVITA}/api/health"))
    account = {"username": NAME, "password": PASSWORD, "email": EMAIL}
    token = ask(f"{KAVITA}/api/Account/register", account)["token"]
    reader = {"Authorization": f"Bearer {token}"}
    choices = {
        "id": 0,
        "folderWatchMode": 0,
        "includeInDashboard": True,
        "includeInSearch": True,
        "includeInRecommended": True,
        "manageCollections": True,
        "manageReadingLists": True,
        "allowScrobbling": False,
        "allowMetadataMatching": False,
        "enableMetadata": True,
        "removePrefixForSortName": False,
        "inheritWebLinksFromFirstChapter": False,
        "defaultLanguage": "",
        "fileGroupTypes": [1, 2, 3, 4],
        "libraryFileTypes": [1, 2, 3, 4],
        "excludePatterns": [],
    }
    def is_read() -> bool:
        libraries = ask(f"{KAVITA}/api/Library/libraries", **reader)
        return not any(library["lastScanned"].startswith("0001") for library in libraries)

    for name, (directory, kind, _) in LIBRARIES.items():
        library = {"name": name, "folders": [f"/data/{directory}"], **kind, **choices}
        ask(f"{KAVITA}/api/Library/create", library, **reader)
        # It puts off by minutes what it is asked while it reads another one.
        wait("the library of Kavita", is_read)


def set_up_jellyfin() -> None:
    client = 'MediaBrowser Client="Tests", Device="Tests", DeviceId="tests", Version="1"'
    anyone = {"Authorization": client}
    wait("Jellyfin", lambda: fetch(f"{JELLYFIN}/Startup/User", **anyone))
    choices = {
        "UICulture": "en-US",
        "MetadataCountryCode": "US",
        "PreferredMetadataLanguage": "en",
    }
    fetch(f"{JELLYFIN}/Startup/Configuration", choices, **anyone)
    fetch(f"{JELLYFIN}/Startup/User", {"Name": NAME, "Password": PASSWORD}, **anyone)
    fetch(f"{JELLYFIN}/Startup/Complete", {}, **anyone)
    account = {"Username": NAME, "Pw": PASSWORD}
    signed_in = ask(f"{JELLYFIN}/Users/AuthenticateByName", account, **anyone)
    reader = {"Authorization": f'{client}, Token="{signed_in["AccessToken"]}"'}
    for name, (directory, _, _) in LIBRARIES.items():
        options = {"LibraryOptions": {"PathInfos": [{"Path": f"/data/{directory}"}]}}
        library = f"name={name}&collectionType=books"
        fetch(f"{JELLYFIN}/Library/VirtualFolders?{library}", options, **reader)
    fetch(f"{JELLYFIN}/Library/Refresh", {}, **reader)

    def is_read() -> bool:
        query = "recursive=true&includeItemTypes=Book&fields=Genres"
        listed = ask(f"{JELLYFIN}/Items?{query}", **reader)["Items"]
        books = sum(len(books) for _, _, books in LIBRARIES.values())
        told = [book for book in listed if book["Genres"]]
        has_covers = all(book["ImageTags"] for book in listed)
        return len(listed) == books and len(told) == 5 and has_covers

    wait("the library of Jellyfin", is_read)


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    root = Path(sys.argv[1]).resolve()
    write_books(root)
    start("reader-komga", KOMGA_IMAGE, 25600, root)
    start("reader-kavita", KAVITA_IMAGE, 5000, root)
    start("reader-jellyfin", JELLYFIN_IMAGE, 8096, root)
    set_up_komga()
    set_up_kavita()
    set_up_jellyfin()


if __name__ == "__main__":
    main()
