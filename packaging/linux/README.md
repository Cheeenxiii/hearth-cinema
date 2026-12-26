# Linux

One file for each application, such as `hearth-cinema-x86_64.AppImage`, runs in Hearth and on a desktop with glibc 2.39 or later, such as Ubuntu 24.04, Debian 13 or Fedora 40. It brings what a system may lack, and counts on what Hearth promises to the programs it runs, listed in `xtask/src/bundle/linux.rs`.

```sh
packaging/linux/dependencies.sh hearth-cinema target/linux/dependencies target/linux/work
packaging/linux/package.sh hearth-cinema target/linux/dependencies target/linux/hearth-cinema-x86_64.AppImage
```

`hearth-music` or `hearth-reader` in its place makes the file of Hearth Music or of Hearth Reader. A file is for the kind of processor that builds it: x86_64, or 64-bit ARM. What only one application has is in the `packaging/linux/` of its directory.

It is built on Ubuntu 24.04, whose libraries it takes and names in the list of the sources. It needs what the build needs, without libmpv and FFmpeg, and `meson`, `nasm`, `patchelf` and `mksquashfs`, with the development files that `dependencies.sh` enables: `.github/workflows/linux-package.yml` lists them. `packaging/linux/check.sh` opens the file on a system without the rest.

The icon of each application is drawn for Hearth: a scene of its own, in a colour of its own, without the orange that the flame of Hearth's logo keeps for itself. Windows and Android have the same scene.
