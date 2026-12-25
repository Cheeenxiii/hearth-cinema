# Android

One file, `hearth-cinema-android.apk`, installs the application on a television, a box, a phone or a tablet with Android 9 or later, and plays the films of the server and of the USB drives with the decoders of the device. The remote drives it, and so do a controller and the fingers.

On a phone, the pages stay upright and the film lies down; a tablet turns freely. What does it, for all the applications, is in `kit-ui/android` and `kit-ui/cpp/stage_android.cpp`.

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi
packaging/android/toolchain.sh target/android/toolchain arm64-v8a armeabi-v7a
for abi in arm64-v8a armeabi-v7a; do
  ANDROID_NDK_ROOT=$(realpath target/android/toolchain/sdk/ndk/*) \
    packaging/android/dependencies.sh $abi target/android/dependencies/$abi target/android/work/$abi
done
packaging/android/package.sh target/android/toolchain target/android/dependencies target/android/hearth-cinema-android.apk arm64-v8a armeabi-v7a
```

It is built from Linux, which needs what the build for Linux needs, without libmpv and FFmpeg, and `meson`, `cmake`, `ninja`, `nasm`, `gperf`, `7z` and a JDK 17 or later. `packaging/android/run.sh` runs any other command of cargo for Android. `packaging/android/check.sh` installs the file on an emulator, opens it, plays a film, pauses it and goes back with the remote, then plugs in a drive and plays its film. `packaging/android/check-phone.sh` turns the emulator of a phone, leaves a film for another application and comes back, plays the film of a drive without a network, and then does as a tablet. The checks of each change run it, so what the file holds for ARM is built but never run.

The files of a drive are only for the applications that the viewer allows on a page of the system. The application asks as a drive is plugged in, and the answer changes in its settings. It starts again once allowed, since Android gives the right to a process as it starts. Televisions only have this page since Android 13. Before, a permission lets the application read the drives that the system shows to all of them, and Android 11 and 12 then hide the subtitles and the descriptions beside the films. Android closes the application when the drive that it plays from is pulled out.

Android only replaces the application with one signed with the same key: `package.sh` tells how to give it.

`package/res/drawable-xhdpi/banner.png` is what a television shows of the application, made with the typeface in `kit-ui/assets/manrope`:

```sh
rsvg-convert --width 320 --height 180 packaging/android/banner.svg --output packaging/android/package/res/drawable-xhdpi/banner.png
```
