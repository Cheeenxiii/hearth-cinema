//! The titles of the drives, shown among those of the server, or alone when no
//! server is linked.

use std::io;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, PoisonError};

use cxx_qt::{CxxQtType, Threading};
use tracing::{error, warn};

use super::{BrowserRust, Source, Video};
use crate::artwork::Gallery;
use crate::bridge::browser::ffi::Browser;
use crate::drive::Drive;
use crate::library::{Library, Started};
use crate::mounts;
use crate::pictures;
use crate::places::PlaceOf;

impl BrowserRust {
    /// What the server gave, with what the viewer did since.
    pub(super) fn on_server(&self) -> Library {
        if self.account.is_none() {
            return Library::default();
        }
        let mut library = self.browse.library().clone();
        library.leave_out_drives();
        library
    }

    /// What is on the drives, for this viewer.
    pub(super) fn on_drives(&self) -> Library {
        let Some(drive) = &self.drive else {
            return Library::default();
        };
        drive.library(|video| self.places.as_ref()?.of(&self.note_of(video)))
    }

    /// Whether a drive with films is there.
    pub(super) fn has_drive(&self) -> bool {
        self.drive.as_ref().is_some_and(|drive| !drive.is_empty())
    }

    /// Whether there is no server, and no drive to do without.
    pub(super) fn has_nothing(&self) -> bool {
        self.account.is_none() && !self.has_drive()
    }

    pub(super) fn is_on_drive(&self, title: &str) -> bool {
        let title = self.browse.library().title(title);
        title.is_some_and(|title| title.on_drive)
    }

    /// The file of a video that is on a drive.
    pub(super) fn file(&self, video: &str) -> Option<PathBuf> {
        let drive = self.drive.as_ref()?;
        drive.file(video).map(ToOwned::to_owned)
    }

    /// Reads the pictures of the drives from there.
    fn show_pictures(&self, gallery: Arc<Gallery>) {
        let mut from = self
            .pictures_from
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        from.drives = Arc::clone(&gallery);
        drop(from);
        let directory = self.kept_in.pictures_of_drives();
        self.keeper
            .run(move || match pictures::trim(&directory, &gallery) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    warn!(%error, "the pictures of the drives before this one stay");
                }
                _ => {}
            });
    }

    fn place_of(&self, started: &Started) -> Option<PlaceOf> {
        Some(PlaceOf {
            places: self.places.clone()?,
            video: self.note_of(&started.video),
            length: started.length,
        })
    }
}

impl Browser {
    /// Follows the drives that come and go. To call once.
    pub fn follow_drives(self: Pin<&mut Self>) {
        let browser = self.qt_thread();
        let file = self.rust().kept_in.cache.join("drives.json");
        let gate = Arc::clone(&self.rust().drives_gate);
        let followed = mounts::follow(file, gate, move |drive| {
            browser
                .queue(move |browser| browser.take_drive(drive))
                .is_ok()
        });
        if let Err(error) = followed {
            error!(%error, "the drives are not followed");
            self.take_drive(Drive::default());
        }
    }

    fn take_drive(mut self: Pin<&mut Self>, drive: Drive) {
        let mut state = self.as_mut().rust_mut();
        let is_first = state.drive.is_none();
        let was_empty = !state.has_drive();
        let is_empty = drive.is_empty();
        state.show_pictures(drive.gallery());
        state.drive = Some(drive);
        if is_empty && was_empty {
            if is_first && state.account.is_none() && !state.linking {
                self.link();
            }
            return;
        }
        if !is_empty {
            state.failed = false;
        }
        let library = state.on_server();
        self.as_mut().show(library);
        if self.linking() {
            if self.rust().has_drive() {
                // It lasts as long as the window.
                let _ = self.rust().linker.queue(|linker| linker.let_return());
            }
        } else if self.rust().has_nothing() {
            self.link();
        }
    }

    pub(super) fn source_on_drive(&self, file: PathBuf, started: &Started, video: Video) -> Source {
        let place = self.rust().place_of(started);
        let viewer = self.qt_thread();
        Source::on_drive(file, video, place, move || {
            // Nothing to show once the window has closed.
            let _ = viewer.queue(|browser| {
                let library = browser.rust().on_server();
                browser.show(library);
            });
        })
    }
}
