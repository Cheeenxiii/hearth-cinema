# Android TV

One file, `hearth-cinema-android.apk`, installs the application on a television or a box with Android 9 or later, and plays the films of the server with the decoders of the device. The remote drives it, and so does a controller.

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi
packaging/android/toolchain.sh target/android/toolchain arm64-v8a armeabi-v7a
for abi in arm64-v8a armeabi-v7a; do
  ANDROID_NDK_ROOT=$(realpath target/android/toolchain/sdk/ndk/*) \
    packaging/android/dependencies.sh $abi target/android/dependencies/$abi target/android/work/$abi
done
packaging/android/package.sh target/android/toolchain target/android/dependencies target/android/hearth-cinema-android.apk arm64-v8a armeabi-v7a
```

It is built from Linux, which needs what the build for Linux needs, without libmpv and FFmpeg, and `meson`, `cmake`, `ninja`, `nasm`, `gperf`, `7z` and a JDK 17 or later. `packaging/android/run.sh` runs any other command of cargo for Android. `packaging/android/check.sh` installs the file on a device that `adb` sees, opens it, plays a film, pauses it and goes back with the remote. The checks of each change run it on an emulator, so what the file holds for ARM is built but never run.

Android only replaces the application with one signed with the same key: `package.sh` tells how to give it.

`package/res/drawable-xhdpi/banner.png` is what a television shows of the application, made with the typeface in `assets/manrope`:

```sh
rsvg-convert --width 320 --height 180 packaging/android/banner.svg --output packaging/android/package/res/drawable-xhdpi/banner.png
```
