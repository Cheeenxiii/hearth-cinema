//! What Android gives an application that decodes films or music, as it loads it.
//! The application links FFmpeg.

use std::ffi::{c_int, c_void};
use std::ptr;

use tracing::error;

/// The version of the interface that the first Android of the application has.
const JNI_VERSION_1_6: c_int = 0x0001_0006;

unsafe extern "C" {
    fn av_jni_set_java_vm(machine: *mut c_void, log: *mut c_void) -> c_int;
}

/// Called once, when Android loads the library: FFmpeg reaches the decoders of
/// the device, and libmpv its loudspeakers, through the machine.
// SAFETY: the name that the Java virtual machine looks for, which the other
// libraries of the application have each for itself.
#[unsafe(no_mangle)]
extern "system" fn JNI_OnLoad(machine: *mut c_void, _: *mut c_void) -> c_int {
    // SAFETY: Android gives the machine of the process, which lasts as long.
    if unsafe { av_jni_set_java_vm(machine, ptr::null_mut()) } < 0 {
        error!("FFmpeg cannot reach the decoders of the device");
    }
    JNI_VERSION_1_6
}
