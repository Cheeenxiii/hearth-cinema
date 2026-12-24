<div align="center">

# Hearth Cinema

**Your films, your series and live TV, made for a television.**

Pick up a controller, choose something, watch.

[What it does](#what-it-does) · [Project status](#project-status) · [Use it](#use-it) · [Build](#build)

<img src="docs/images/home.jpg" width="860" alt="The home screen of Hearth Cinema: the name of the film Sintel over a picture from it, and a row of posters below">

</div>

Hearth Cinema plays what you already have: the videos on a USB drive, and the library of a [Jellyfin](https://jellyfin.org) server at home. Everything is done with a controller, from the first start to the last episode.

It is made for [Hearth](https://github.com/Cheeenxiii/hearth), a console system for the PC, and also runs by itself on Linux and Windows.

> [!IMPORTANT]
> Hearth Cinema is in development, and **there is nothing to download yet**. Until the first release, the only way to get it is to [build it from source](#build).

## What it does

- **Plug in a drive and watch.** Films and series are recognised by the names of their files, without a server or a network.
- **Your whole server on the television.** Link a Jellyfin account with a code typed on your phone, then find your films, your series and where you stopped in each.
- **Live TV,** with a programme guide, when your server has channels.
- **Films to take away.** Copy a film or a season from the server, and watch it later without a connection.
- **The right language by itself.** Set the voices and the subtitles once. They can still be changed in any film.
- **You never lose your place.** An accidental press only shows the controls, and a film starts again where you left it.
- **English and French.**

<img src="docs/images/player.jpg" alt="A film being played: thumbnails above the seek bar show the scenes around the chosen moment">

Looking for a scene shows thumbnails of the film. For now, only films on a drive have them.

## Project status

| Stage | What |
|---|---|
| **Works today** | Drives, Jellyfin servers, live TV, downloads, search, and packages for Linux and Windows |
| **In progress** | Android TV |
| **Next** | Installing it from Hearth, and a first release |

It is tested on computers without a graphics card, and has not been tried on a real television yet.

## Use it

### Controls

| Button | Everywhere | In a film |
|---|---|---|
| Directions | Move | Show the controls, then move in the film or between the buttons |
| A | Open | Pause or play |
| B | Go back | Hide the controls, or leave the film |

A keyboard works too: the arrows, Enter and Escape.

### Files on a drive

| What | Name |
|---|---|
| A film | `Film (2019).mkv` |
| An episode | `Series/Season 1/Series S01E02.mkv` |
| Pictures of a film or a series, in its own directory | `poster.jpg`, `fanart.jpg`, `logo.png` |
| Pictures beside a file | `Film (2019)-poster.jpg`, `Series S01E02-thumb.jpg` |

## Build

It needs Rust, Qt 6.8 with its Linguist tools, libclang, and the development files of libmpv, FFmpeg, OpenGL and libudev. The tests also run the `ffmpeg` command.

```sh
cargo run                # open the application
cargo run -- film.mkv    # play one film
```

To make a single file that installs or runs elsewhere, follow the instructions for [Linux](packaging/linux/README.md) or [Windows](packaging/windows/README.md). Before changing the code, read the [working rules](AGENTS.md).

## Licence

Hearth Cinema is free software under the [GPL-3.0-or-later](LICENSE). What it includes from others keeps its own licence, recorded in [REUSE.toml](REUSE.toml). The films in the pictures are open films by the Blender Foundation, [credited here](docs/images/README.md).

Hearth Cinema comes without films or channels, and is not affiliated with Jellyfin.
