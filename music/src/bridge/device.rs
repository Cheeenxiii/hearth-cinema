//! What goes between the music and `DeviceSongs.java`, which knows the songs of the
//! device itself.

use std::ffi::c_void;

use crate::device::{self, Device};

#[cxx::bridge(namespace = "hearth::music")]
mod ffi {
    // SAFETY: declared with the header that defines them; they only call the methods
    // of `DeviceSongs.java`, which any thread may do.
    unsafe extern "C++" {
        include!("hearth-music/device_android.h");
        #[rust_name = "read_device_songs"]
        fn readDeviceSongs() -> String;
        #[rust_name = "device_cover"]
        fn deviceCover(path: &str, width: u32) -> Vec<u8>;
        #[rust_name = "ask_for_device_songs"]
        fn askForDeviceSongs();
    }
}

/// The one that runs the application.
pub fn this() -> Device {
    Device {
        read: || Some(ffi::read_device_songs()).filter(|songs| !songs.is_empty()),
        cover: |path, width| {
            let cover = ffi::device_cover(path.to_str()?, width);
            (!cover.is_empty()).then_some(cover)
        },
        ask: ffi::ask_for_device_songs,
    }
}

/// `DeviceSongs.changed`.
// SAFETY: the name that the Java virtual machine gives to that method alone.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_hearth_1console_hearth_1music_DeviceSongs_changed(
    _: *mut c_void,
    _: *mut c_void,
) {
    device::tell_change();
}
