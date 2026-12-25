<div align="center">

# Hearth Cinema

**Your films, your series and live TV, made for a television.**

Pick up a controller, choose something, watch.

[What it does](#what-it-does) · [Project status](#project-status) · [Use it](#use-it) · [Build](#build)

<img src="docs/images/home.jpg" width="860" alt="The home screen of Hearth Cinema: the name of the film Sintel over a picture from it, and a row of posters below">

</div>

Hearth Cinema plays what you already have: the videos on a USB drive, and the library of a [Jellyfin](https://jellyfin.org) server at home. Everything is done with a controller, from the first start to the last episode.

It is made for [Hearth](https://github.com/hearth-console/hearth), a console system for the PC, and also runs on its own on Linux, Windows and Android.

> [!IMPORTANT]
> Hearth Cinema is young, and has not been tried on a real television yet. [Download the latest version](https://github.com/hearth-console/hearth-cinema/releases/latest) for Linux, Windows or Android.

[Hearth Reader](reader/README.md), for comics and novels, is made here too.

## What it does

- **Plug in a drive and watch.** Films and series are recognised from their file names, with no server or network. What is on your server too is shown once.
- **Your whole server on the television.** Link a Jellyfin account with a code typed on your phone, and pick up every film and series where you stopped.
- **Live TV,** with a programme guide, when your server has channels.
- **Films for the road.** Copy a film or a season from the server, and watch it later without a connection.
- **Your languages, set once.** Choose the languages of the voices and subtitles once, and change them in any film. Subtitles can show two languages together.
- **Voices you can follow.** One choice raises them over the music and the loud scenes.
- **A film for two.** Say who you watch with, and find films that neither of you has seen.
- **You never lose your place.** Brushing a direction only shows the controls, and a film resumes where you left it.
- **English and French.**

<img src="docs/images/player.jpg" alt="A film being played: thumbnails above the seek bar show the scenes around the chosen moment">

While you look for a scene, thumbnails show the film around that moment. For films streamed from a server, they are those that the server has made.

## Project status

| Stage | What |
|---|---|
| **Works today** | Drives, Jellyfin servers, live TV, downloads, search, and packages for Linux, Windows and Android, on televisions, phones and tablets |
| **Next** | Installing it from Hearth |

It is tested on computers without a graphics card.

## Use it

### Controls

| Button | Everywhere | In a film |
|---|---|---|
| Directions | Move | Show the controls, then move in the film or between the buttons |
| A | Open | Pause or play |
| B | Go back | Hide the controls, or leave the film |

A keyboard works too: the arrows, Enter and Escape. On the remote of an Android TV, A is the centre and B the back button.

### Files on a drive

| What | Name |
|---|---|
| A film | `Film (2019).mkv` |
| An episode | `Series/Season 1/Series S01E02.mkv` |
| Pictures of a film alone in its directory, or of a series in the directory with its name | `poster.jpg`, `fanart.jpg`, `logo.png` |
| Pictures beside a file | `Film (2019)-poster.jpg`, `Series S01E02-thumb.jpg` |
| Descriptions, as Jellyfin and Kodi write them | `Film (2019).nfo`, `movie.nfo`, `tvshow.nfo`, `Series S01E02.nfo` |

## Build

It needs Rust, Qt 6.8 with its Linguist tools, libclang, and the development files of libmpv, FFmpeg, OpenGL and libudev. The tests also run the `ffmpeg` command.

```sh
cargo run                # open the application
cargo run -- film.mkv    # play one film
```

To build a package, follow the instructions for [Linux](packaging/linux/README.md), [Windows](packaging/windows/README.md), [Android](packaging/android/README.md) or, for Hearth Reader, a [Kindle](packaging/kindle/README.md). Before changing the code, read the [working rules](AGENTS.md).

## Licence

Hearth Cinema is free software under the [GPL-3.0-or-later](LICENSE). Third-party parts keep their own licences, recorded in [REUSE.toml](REUSE.toml). The pictures show open films by the Blender Foundation, [credited here](docs/images/README.md).

Hearth Cinema comes without films or channels, and is not affiliated with Jellyfin.
