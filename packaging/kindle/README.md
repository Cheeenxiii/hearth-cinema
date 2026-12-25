# Kindle

Hearth Reader for a jailbroken Kindle with a touch screen and firmware 5.12.4 or later. One archive, `hearth-reader-kindle.zip`, holds a static program, so that the libraries of the firmware do not matter.

To install it, extract the archive at the root of the Kindle's drive. Hearth Reader is then in KUAL, and among the books where the jailbreak opens scripts from there. It shows the comics and novels of the `books` folder, and those of a Komga, Kavita, Jellyfin or OPDS server. To remove it, delete `extensions/hearth-reader` and `documents/hearth-reader.sh`.

```sh
packaging/kindle/dependencies.sh target/kindle/fbink
packaging/kindle/package.sh target/kindle/fbink target/kindle/hearth-reader-kindle.zip
packaging/kindle/check.sh target/kindle/hearth-reader-kindle.zip
```

It needs [cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild), Zig and `zip`, with the target `armv7-unknown-linux-musleabihf`, and `qemu-user-static` to check. `extension/start.sh` takes the screen from the system of the Kindle, and gives it back when the application ends. The log of the last run is in `extensions/hearth-reader/log.txt`.
