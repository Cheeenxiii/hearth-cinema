//! What goes between the music and `MusicService.java`, by which Android shows it
//! on the locked screen, and takes the buttons of the headphones.

use std::ffi::{c_int, c_void};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use cxx_qt::{CxxQtType, Threading};

use super::music::ffi::Music;
use crate::covers::{Covers, Reply};
use crate::session::{Command, Session, Status};

#[cxx::bridge(namespace = "hearth::music")]
mod ffi {
    // SAFETY: declared with the header that defines them; they only call the
    // methods of the service, which any thread may do.
    unsafe extern "C++" {
        include!("hearth-music/session_android.h");
        #[allow(clippy::too_many_arguments)]
        #[rust_name = "show_song"]
        fn showSong(
            number: u64,
            title: &str,
            artist: &str,
            album: &str,
            length: f64,
            position: f64,
            is_playing: bool,
            can_skip: bool,
        );
        #[rust_name = "show_cover"]
        fn showCover(number: u64, file: &[u8]);
        #[rust_name = "show_nothing"]
        fn showNothing();
    }
}

type Take = Box<dyn Fn(Command) + Send>;

/// Who does what the system asks.
static LISTENER: Mutex<Option<Take>> = Mutex::new(None);

/// The cover of the song with this number, unless another one is shown.
struct Cover {
    number: u64,
    shown: Arc<AtomicU64>,
}

impl Reply for Cover {
    fn is_wanted(&self) -> bool {
        self.shown.load(Ordering::Relaxed) == self.number
    }

    fn finish(self: Box<Self>, file: &[u8], _: u32) {
        if self.is_wanted() {
            ffi::show_cover(self.number, file);
        }
    }
}

/// Has Android follow the music, and act on it, as long as the application runs.
pub fn open(mut music: Pin<&mut Music>, covers: Arc<Covers>) {
    let thread = music.qt_thread();
    let take = move |command| {
        // The window may have closed.
        let _ = thread.queue(move |music| music.command(command));
    };
    *LISTENER.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(take));

    let shown = Arc::new(AtomicU64::new(u64::MAX));
    let tell = move |status: Option<&Status>| match status {
        Some(status) => {
            let (song, number) = (status.track.song(), status.track.number());
            ffi::show_song(
                number,
                &song.title,
                song.artist.as_deref().unwrap_or_default(),
                song.album.as_deref().unwrap_or_default(),
                song.length.as_secs_f64(),
                status.position,
                status.is_playing,
                status.can_skip,
            );
            if shown.swap(number, Ordering::Relaxed) != number {
                let shown = Arc::clone(&shown);
                let reply = Box::new(Cover { number, shown });
                covers.give(&status.track, reply);
            }
        }
        None => {
            shown.store(u64::MAX, Ordering::Relaxed);
            ffi::show_nothing();
        }
    };
    let session = Session::new(Box::new(tell));
    music.as_mut().rust_mut().stage.follow_with(session);
}

impl Music {
    fn command(mut self: Pin<&mut Self>, command: Command) {
        self.as_mut().rust_mut().stage.command(command);
        self.show_after(true);
    }
}

/// `MusicService.ask`. The position is in seconds, and only for the last one.
// SAFETY: the name that the Java virtual machine gives to that method alone.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_hearth_1console_hearth_1music_MusicService_ask(
    _: *mut c_void,
    _: *mut c_void,
    command: c_int,
    position: f64,
) {
    let command = match command {
        0 => Command::Play,
        1 => Command::Pause,
        2 => Command::Next,
        3 => Command::Previous,
        _ => Command::Seek(position),
    };
    let listener = LISTENER.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(take) = &*listener {
        take(command);
    }
}
