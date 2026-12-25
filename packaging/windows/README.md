# Windows

One file, `hearth-cinema-x86_64-setup.exe`, installs the application for the user on Windows 10 or later, without a question, and opens it. All that it needs and that Windows lacks goes with it. Its uninstaller also removes all that the application kept, with the films copied from a server.

```sh
rustup target add x86_64-pc-windows-gnullvm
packaging/windows/toolchain.sh target/windows/toolchain
packaging/windows/dependencies.sh target/windows/toolchain target/windows/dependencies target/windows/work
packaging/windows/package.sh target/windows/toolchain target/windows/dependencies target/windows/hearth-cinema-x86_64-setup.exe
```

It is built from Linux, which needs what the build for Linux needs, without libmpv and FFmpeg, and `meson`, `cmake`, `nasm`, `7z` and `makensis`: `.github/workflows/windows.yml` lists them. `packaging/windows/run.sh` runs any other command of cargo for Windows, such as the tests with Wine. On Windows, `packaging/windows/check.ps1` installs the file, opens the application and uninstalls it.

`hearth-cinema.ico` is made from the icon in `packaging/linux`, and from `hearth-cinema-small.svg`, the same scene with fewer details, for the small sizes:

```sh
for size in 16 24 32; do
  rsvg-convert --width $size --output $size.png packaging/windows/hearth-cinema-small.svg
done
for size in 48 64 256; do
  rsvg-convert --width $size --output $size.png packaging/linux/hearth-cinema.svg
done
icotool --create --output packaging/windows/hearth-cinema.ico {16,24,32,48,64}.png --raw=256.png
```
