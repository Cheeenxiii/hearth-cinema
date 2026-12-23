# Hearth Cinema

Films, series and live TV for [Hearth](https://github.com/Cheeenxiii/hearth), made for a television and driven entirely with a controller.

> [!IMPORTANT]
> In development. So far it plays one film, given on the command line; it does not connect to a media server yet.

## Build

It needs Rust, Qt 6.8 with its Linguist tools, libclang, and the development files of libmpv, FFmpeg, OpenGL and libudev. The tests also run the `ffmpeg` command.

```sh
cargo run -- film.mkv
```

## Controls

| Button | Over the film | On the seek bar |
| --- | --- | --- |
| Left, right | Show the controls | Look for another place, with thumbnails |
| Up | Show the controls | Go to the buttons above the bar |
| A | Pause or play | Pause or play, or play from the place found |
| B | Leave the film, whose place is kept | Hide the controls, or cancel the search |

## Licence

[GPL-3.0-or-later](LICENSE). Other licences are recorded in [REUSE.toml](REUSE.toml).
