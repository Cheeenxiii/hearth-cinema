# Linux

One file, `hearth-cinema-x86_64.AppImage`, runs in Hearth and on a desktop with glibc 2.38 or later, such as Ubuntu 24.04, Debian 13 or Fedora 39. It brings what a system may lack, and counts on what Hearth promises to the programs it runs, listed in `xtask/src/bundle/linux.rs`.

```sh
packaging/linux/dependencies.sh target/linux/dependencies target/linux/work
packaging/linux/package.sh target/linux/dependencies target/linux/hearth-cinema-x86_64.AppImage
```

It is built on Ubuntu 24.04, whose libraries it takes and names in the list of the sources. It needs what the build needs, without libmpv and FFmpeg, and `meson`, `nasm`, `patchelf` and `mksquashfs`, with the development files that `dependencies.sh` enables: `.github/workflows/linux.yml` lists them. `packaging/linux/check.sh` opens the file on a system without the rest.

`hearth-cinema.svg` is the icon `film-slate-fill` of `@phosphor-icons/core` 2.1.1, on the background of the interface.
