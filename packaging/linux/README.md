# Linux

One file, `hearth-cinema-x86_64.AppImage`, runs on a desktop and in Hearth. It brings what a system may lack, and counts on what Hearth promises to the programs it runs, listed in `xtask/src/bundle.rs`.

```sh
packaging/linux/dependencies.sh target/linux/dependencies target/linux/work
packaging/linux/package.sh target/linux/dependencies target/linux/hearth-cinema-x86_64.AppImage
```

It needs what the build needs, without libmpv and FFmpeg, and `meson`, `nasm`, `patchelf` and `mksquashfs`, with the development files that `dependencies.sh` enables.

`hearth-cinema.svg` is the icon `film-slate-fill` of `@phosphor-icons/core` 2.1.1, on the background of the interface.
