#!/usr/bin/env python3
"""Goes through the screens of the applications with the buttons of a controller
alone, each as its `.walk` file says. Linux only; it needs the applications built, Qt
(`QMAKE`), a C++ compiler, ffmpeg and Xvfb, which stands for the screen: films
are drawn with OpenGL.

Usage: walk.py [cinema|reader|music]...

A line of a walk presses a button (up, down, left, right, a, b, y, menu), as many
times as it says, or waits for a text to be on the screen (see) or to have left
it (gone). The last one leaves the application."""

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", HERE.parents[1] / "target")) / "debug"
# What Qt says of an interface that is wrong.
BROKEN = re.compile(r"Binding loop|TypeError|ReferenceError|Unable to assign|is not a type")


def run(*command):
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout.strip()


def ffmpeg(*arguments):
    run("ffmpeg", "-loglevel", "error", "-y", *arguments)


def build_driver(directory):
    qmake = os.environ.get("QMAKE") or shutil.which("qmake6") or "qmake"
    headers, libraries, version = (run(qmake, "-query", name) for name in
                                   ("QT_INSTALL_HEADERS", "QT_INSTALL_LIBS", "QT_VERSION"))
    driver = directory / "drive.so"
    modules = ("QtCore", "QtGui", "QtQml", "QtQmlModels", "QtNetwork", "QtQuick")
    run(os.environ.get("CXX", "c++"), "-std=c++17", "-shared", "-fPIC", str(HERE / "drive.cpp"),
        "-o", str(driver), f"-I{headers}", *(f"-I{headers}/{module}" for module in modules),
        f"-L{libraries}", "-lQt6Quick", "-lQt6Gui", "-lQt6Core", f"-Wl,-rpath,{libraries}")
    return driver, libraries


def picture(path):
    ffmpeg("-f", "lavfi", "-i", "color=c=teal:size=400x600", "-frames:v", "1", str(path))


def cinema(directory, state):
    """Linked to the pretend server, and what stops it."""
    video, poster = directory / "video.mkv", directory / "poster.jpg"
    ffmpeg("-f", "lavfi", "-i", "testsrc=duration=60:size=320x180:rate=10", "-c:v", "mpeg4", str(video))
    picture(poster)
    server = subprocess.Popen([sys.executable, str(HERE / "server.py"), str(video), str(poster)],
                              stdout=subprocess.PIPE, text=True)
    account = {"address": f"http://127.0.0.1:{server.stdout.readline().strip()}", "device": "walk",
               "session": {"viewer": "alice", "token": "walk"}, "companion": None}
    (state / "hearth-cinema" / "account.json").write_text(json.dumps(account))
    return [], server


def reader(directory, state):
    """With two series of two books on a drive."""
    page = directory / "page.jpg"
    picture(page)
    for series in ("Alpha", "Beta"):
        (directory / "comics" / series).mkdir(parents=True)
        for volume in (1, 2):
            with zipfile.ZipFile(directory / "comics" / series / f"{series} v0{volume}.cbz", "w") as book:
                for number in range(1, 5):
                    book.write(page, f"{number:03}.jpg")
    return [str(directory / "comics")], None


def music(directory, state):
    """With two albums of three songs on a drive."""
    (directory / "music").mkdir()
    for album in (1, 2):
        for song in (1, 2, 3):
            ffmpeg("-f", "lavfi", "-i", "sine=duration=120", "-metadata", f"title=Song {album}-{song}",
                   "-metadata", f"album=Album {album}", "-metadata", f"artist=Artist {album}",
                   "-metadata", f"track={song}", str(directory / "music" / f"{album}{song}.flac"))
    return [str(directory / "music")], None


def walk(application, prepare, driver, libraries, display, directory):
    """Whether the walk of this application went to its end."""
    for name in ("state", "cache", "data", "run"):
        (directory / name).mkdir(mode=0o700)
    # What is published must not change what the screens show.
    kept = directory / "state" / f"hearth-{application}"
    kept.mkdir()
    (kept / "updates.json").write_text(json.dumps({"looks": False, "told": None}))
    arguments, server = prepare(directory, directory / "state")
    # The machine may have no sound card.
    (directory / "asound.conf").write_text("pcm.!default { type null }\n")
    script = HERE / f"{application}.walk"
    lines = [number for number, line in enumerate(script.read_text().splitlines(), 1)
             if line.strip() and not line.startswith("#")]
    environment = dict(os.environ, DRIVE=str(script), LD_PRELOAD=str(driver),
                       LD_LIBRARY_PATH=f"{libraries}:{os.environ.get('LD_LIBRARY_PATH', '')}",
                       DISPLAY=display, QT_QPA_PLATFORM="xcb", LIBGL_ALWAYS_SOFTWARE="1",
                       LANG="C.UTF-8", LC_ALL="C.UTF-8", LANGUAGE="en",
                       ALSA_CONFIG_PATH=str(directory / "asound.conf"),
                       XDG_STATE_HOME=str(directory / "state"), XDG_CACHE_HOME=str(directory / "cache"),
                       XDG_DATA_HOME=str(directory / "data"), XDG_RUNTIME_DIR=str(directory / "run"))
    log = directory / "log"
    with log.open("w") as out:
        try:
            status = subprocess.run([TARGET / f"hearth-{application}", *arguments], env=environment,
                                    stdout=out, stderr=out, timeout=240).returncode
        except subprocess.TimeoutExpired:
            status = "still running"
        finally:
            if server:
                server.kill()
    said = log.read_text(errors="replace")
    played = [int(number) for number in re.findall(r"^walk: line (\d+)$", said, re.MULTILINE)]
    broken = [line for line in said.splitlines() if BROKEN.search(line)]
    if status == 0 and played[-1:] == lines[-1:] and not broken:
        print(f"{application}: ok")
        return True
    print(f"{application}: failed (status {status}, line {played[-1] if played else 'none'} of {script.name})")
    print(said[-6000:], *broken, sep="\n")
    return False


def start_screen():
    """A screen of its own, and its name."""
    said, told = os.pipe()
    screen = subprocess.Popen(["Xvfb", "-displayfd", str(told), "-screen", "0", "1920x1080x24", "-nolisten", "tcp"],
                              pass_fds=[told], stderr=subprocess.DEVNULL)
    os.close(told)
    with os.fdopen(said) as number:
        return screen, f":{number.readline().strip()}"


def main():
    applications = {"cinema": cinema, "reader": reader, "music": music}
    with tempfile.TemporaryDirectory() as scratch:
        driver, libraries = build_driver(Path(scratch))
        screen, display = start_screen()
        passed = []
        try:
            for name in sys.argv[1:] or applications:
                (Path(scratch) / name).mkdir()
                passed.append(walk(name, applications[name], driver, libraries, display, Path(scratch) / name))
        finally:
            screen.terminate()
    sys.exit(0 if all(passed) else 1)


main()
