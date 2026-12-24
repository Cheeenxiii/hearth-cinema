//! The library that Android starts: Qt loads it, and calls its `main`.

#![allow(unsafe_code)]

use std::ffi::{CStr, OsStr, OsString, c_char, c_int};
use std::os::unix::ffi::OsStrExt;
use std::slice;

/// Runs the application, on the thread of its interface.
///
/// # Safety
///
/// `values` must hold `count` strings, as for the `main` of any program.
// SAFETY: no other library of the application has a function of this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn main(count: c_int, values: *const *const c_char) -> c_int {
    let count = usize::try_from(count).unwrap_or_default();
    // SAFETY: the caller gives as many strings, which last as long as it runs.
    let arguments: Vec<OsString> = unsafe { slice::from_raw_parts(values, count) }
        .iter()
        .map(|value| unsafe { CStr::from_ptr(*value) })
        .map(|value| OsStr::from_bytes(value.to_bytes()).to_owned())
        .collect();
    c_int::from(!hearth_cinema::app::main(arguments))
}
