//! The titles of the drives, shown among those of the server, or alone when no
//! server is linked.

use std::iter;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, PoisonError};

use cxx_qt::{CxxQtType, Threading};
use tracing::{error, warn};

use super::{BrowserRust, Source, Video};
use crate::artwork::Gallery;
use crate::bridge::browser::ffi::Browser;
use crate::downloads::Downloads;
use crate::drive::Drive;
use crate::library::{EpisodeVideo, Library, Started};
use crate::mounts;
use crate::pictures;
use crate::places::PlaceOf;
use crate::twins;

impl BrowserRust {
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

    /// The episodes on the drives of the series that this one is of.
    pub(super) fn episodes_on_drives(&self, played: &Started) -> Vec<EpisodeVideo> {
        if played.episode.is_none() {
            return Vec::new();
        }
        let on_drives = self.on_drives();
        let copies = iter::once(played.title.as_str()).chain(self.copies_of(&played.title));
        copies
            .flat_map(|series| on_drives.episodes(series))
            .cloned()
            .collect()
    }

    /// The file of a video that is on a drive.
    pub(super) fn file(&self, video: &str) -> Option<PathBuf> {
        let drive = self.drive.as_ref()?;
        drive.file(video).map(ToOwned::to_owned)
    }

    /// What is on the drives of this title, or of this episode, of the server.
    pub(super) fn copies_of(&self, video: &str) -> impl Iterator<Item = &str> {
        let twins = self.twins.iter();
        twins
            .filter(move |(_, twin)| *twin == video)
            .map(|(copy, _)| copy.as_str())
    }

    /// The server knows where the viewer is in a video from now on. What they
    /// watched to its end before stays so.
    pub(super) fn leave_copies_of(&self, video: &str) {
        for copy in self.copies_of(video) {
            if let Some(places) = self.places.clone() {
                let place = PlaceOf {
                    places,
                    video: self.note_of(copy),
                    length: None,
                };
                place.keep(0.0);
            }
        }
    }

    /// Reads the pictures of the downloads from the console. While the server is
    /// away, those of its films that are on a drive too are read from there.
    pub(super) fn show_copied_pictures(&self) {
        let mut copied = Gallery::new();
        if let Some(drive) = self.drive.as_ref().filter(|_| self.is_away()) {
            copied = twins::pictures(&self.on_server, &self.twins, &drive.gallery());
        }
        copied.extend(self.downloads.iter().flat_map(Downloads::gallery));
        self.pictures_from
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .copied = copied;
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
        self.keeper.run(move || {
            if let Err(error) = pictures::trim(&directory, &gallery) {
                warn!(%error, "the pictures of the drives before this one stay");
            }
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
        let opened = state.browse.series();
        self.as_mut().show();
        self.as_mut().ask_twins();
        let shown = self.rust().browse.series();
        if shown != opened
            && let Some(series) = shown
        {
            // That of the drive has become one of the server.
            self.as_mut().ask_episodes(series);
        }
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
            let _ = viewer.queue(Browser::show);
        })
    }
}
