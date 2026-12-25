//! What goes between the application and its activity, `CinemaActivity.java`: the
//! keys, and the drives.

use std::collections::HashMap;
use std::ffi::{CString, c_char, c_int, c_void};
use std::io::{self, Write};
use std::ptr;
use std::sync::{Condvar, Mutex, PoisonError};

use hearth_controller::buttons::{Button, Device};
use hearth_controller::labels::{self, Labels};
use hearth_controller::{Change, Hand, Heard};
use hearth_kit_ui::touch;
use tracing::error;

use crate::keys::{self, Down, Key};
use crate::mounts::Access;
use crate::playback::Command;

/// The version of the interface that the first Android of the application has.
const JNI_VERSION_1_6: c_int = 0x0001_0006;

/// Who is told of the keys.
struct Listener {
    used: &'static [Button],
    labels: Labels,
    /// By device.
    down: HashMap<usize, Down>,
    hear: Box<dyn Fn(Heard) -> bool + Send + Sync>,
    command: Box<dyn Fn(Command) -> bool + Send + Sync>,
    go_back: Box<dyn Fn() -> bool + Send + Sync>,
}

static LISTENER: Mutex<Option<Listener>> = Mutex::new(None);

/// How many times a drive has come or gone.
static CHANGES: Mutex<u64> = Mutex::new(0);
static CHANGED: Condvar = Condvar::new();

#[cxx::bridge(namespace = "hearth::cinema")]
mod ffi {
    // SAFETY: declared with the header that defines them; they only call the
    // methods of the activity, which any thread may do.
    unsafe extern "C++" {
        include!("hearth-cinema/drives_android.h");
        fn drives() -> Vec<String>;
        #[rust_name = "can_read_drives"]
        fn canReadDrives() -> bool;
        #[rust_name = "can_ask_for_drives"]
        fn canAskForDrives() -> bool;
        #[rust_name = "ask_for_drives"]
        fn askForDrives();
    }
}

/// Where the drives are.
pub use ffi::drives;

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

unsafe extern "C" {
    fn av_jni_set_java_vm(machine: *mut c_void, log: *mut c_void) -> c_int;
}

/// The log of the device. Each write is a line of its own.
pub struct Log;

impl Write for Log {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        const INFO: c_int = 4;
        let text = CString::new(line.trim_ascii_end())?;
        // SAFETY: both strings last until it returns.
        unsafe { __android_log_write(INFO, c"HearthCinema".as_ptr(), text.as_ptr()) };
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Tells `hear` the presses of the buttons in `used`, and `command` those of the
/// keys that act on a video. `go_back` is for the gesture of the system, while
/// the application is used by touch. The viewer is taken to have the remote in hand.
pub fn listen(
    used: &'static [Button],
    hear: Box<dyn Fn(Heard) -> bool + Send + Sync>,
    command: Box<dyn Fn(Command) -> bool + Send + Sync>,
    go_back: Box<dyn Fn() -> bool + Send + Sync>,
) {
    let mut listener = Listener {
        used,
        labels: Labels::default(),
        down: HashMap::new(),
        hear,
        command,
        go_back,
    };
    listener.hold(Labels::Remote);
    *LISTENER.lock().unwrap_or_else(PoisonError::into_inner) = Some(listener);
}

/// Whether the viewer lets the application read the drives.
pub fn access_to_drives() -> Access {
    Access {
        is_given: ffi::can_read_drives(),
        ask: ffi::can_ask_for_drives().then_some(ffi::ask_for_drives),
    }
}

/// Counts the drives that come and go, for [`wait_after`].
pub fn last_change() -> u64 {
    *CHANGES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Waits until a drive comes or goes after this one did.
pub fn wait_after(change: u64) {
    let changes = CHANGES.lock().unwrap_or_else(PoisonError::into_inner);
    drop(CHANGED.wait_while(changes, |last| *last == change));
}

impl Listener {
    fn hold(&mut self, labels: Labels) {
        if labels != self.labels {
            self.labels = labels;
            (self.hear)(Heard::Hand(Hand {
                labels,
                confirms_right: false,
            }));
        }
    }

    /// Whether the key does something. `change` is `None` when it is still down.
    fn take(&mut self, code: i32, change: Option<bool>, device: usize, labels: Labels) -> bool {
        let Some(key) = keys::key(code) else {
            return false;
        };
        if code == keys::BACK && labels == Labels::Remote && touch::is_used() {
            if change == Some(true) {
                (self.go_back)();
            }
            return true;
        }
        if let Key::Button(button) = key
            && !self.used.contains(&button)
        {
            return false;
        }
        let down = self.down.entry(device).or_default();
        let acts = match change {
            Some(true) => down.press(code),
            Some(false) => {
                down.release(code);
                true
            }
            None => false,
        };
        if !acts {
            return true;
        }
        let is_down = change == Some(true);
        if is_down {
            self.hold(labels);
        }
        match key {
            Key::Button(button) => {
                let change = if is_down {
                    Change::Pressed(button)
                } else {
                    Change::Released(button)
                };
                (self.hear)(Heard::Button(Device::Controller(device), change));
            }
            Key::Command(command) if is_down => {
                (self.command)(command);
            }
            Key::Command(_) => {}
        }
        true
    }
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

/// `CinemaActivity.take`, as [`Listener::take`].
// SAFETY: the name that the Java virtual machine gives to that method alone.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_hearth_1console_hearth_1cinema_CinemaActivity_take(
    _: *mut c_void,
    _: *mut c_void,
    code: c_int,
    is_down: u8,
    repeats: u8,
    device: c_int,
    is_controller: u8,
    vendor: c_int,
    product: c_int,
) -> u8 {
    let labels = if is_controller != 0 {
        labels::of(u16::try_from(vendor).ok(), u16::try_from(product).ok())
    } else {
        Labels::Remote
    };
    let change = (repeats == 0).then_some(is_down != 0);
    // Negative for the keys that come from no device.
    let device = usize::try_from(device).unwrap_or(usize::MAX);
    LISTENER
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_mut()
        .is_some_and(|listener| listener.take(code, change, device, labels))
        .into()
}

/// `Drives.changed`.
// SAFETY: the name that the Java virtual machine gives to that method alone.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_hearth_1console_hearth_1cinema_Drives_changed(
    _: *mut c_void,
    _: *mut c_void,
) {
    *CHANGES.lock().unwrap_or_else(PoisonError::into_inner) += 1;
    CHANGED.notify_all();
}
