# Hearth Cinema

Films, series and live TV for [Hearth](https://github.com/Cheeenxiii/hearth), made for a television and driven entirely with a controller.

> [!IMPORTANT]
> In development. It plays the films and the series of a USB drive, and those of a [Jellyfin](https://jellyfin.org) server with its live TV. A film or a season of the server can be copied to the console, to watch it on a journey.

It runs in Hearth, and by itself on [Linux](packaging/linux), [Windows](packaging/windows) and [Android TV](packaging/android).

## Build

It needs Rust, Qt 6.8 with its Linguist tools, libclang, and the development files of libmpv, FFmpeg, OpenGL and libudev. The tests also run the `ffmpeg` command.

```sh
cargo run
```

A USB drive plugged in is enough. Without one, it finds the server on the network the first time, and asks which account to use. `cargo run -- film.mkv` plays one film alone.

## On a drive

The names of the files tell the films from the episodes: `Film (2019).mkv`, `Series/Season 1/Series S01E02.mkv`. Pictures can go with them, named as media centres name them: `poster.jpg`, `fanart.jpg` and `logo.png` in a directory that holds only that film, or that has the name of the series; `Film (2019)-poster.jpg` or `Series S01E02-thumb.jpg` beside a file.

## Controls

A direction moves the focus, A opens what has it, and B goes back. In a film:

| Button | Over the film | On the seek bar |
| --- | --- | --- |
| Left, right | Show the controls | Look for another place, with thumbnails |
| Up | Show the controls | Go to the buttons above the bar |
| A | Pause or play | Pause or play, or play from the place found |
| B | Leave the film, whose place is kept | Hide the controls, or cancel the search |

The centre of the remote of an Android TV is A, and its back button B.

## Licence

[GPL-3.0-or-later](LICENSE). Other licences are recorded in [REUSE.toml](REUSE.toml).
