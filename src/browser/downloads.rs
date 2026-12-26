//! What is copied from the server to the console.

use std::pin::Pin;

use cxx_qt::{CxxQtType, Threading};
#[cfg(target_os = "android")]
use hearth_kit_ui::transfers;
use tracing::warn;

use super::{BrowserRust, Describe, Described};
use crate::bridge::browser::ffi::{Browser, Download as ViewDownload};
use crate::downloads::{self, Local, Progress};
use crate::library::{EpisodeVideo, Started};

impl BrowserRust {
    /// Whether only what is on the console can be watched.
    pub(super) fn is_away(&self) -> bool {
        let downloads = self.downloads.as_ref();
        self.offline && downloads.is_some_and(|it| !it.is_empty() || !self.twins.is_empty())
    }

    /// The video of a film, or an episode, that is on the console or on a drive.
    pub(super) fn local(&self, started: &Started) -> Option<(String, Local)> {
        self.downloaded(started).or_else(|| {
            let video = match started.episode {
                Some(_) => &started.video,
                // Another version of the film may be the one under way.
                None => &started.title,
            };
            let file = self.copies_of(video).find_map(|it| self.file(it))?;
            let local = Local {
                file,
                subtitles: Vec::new(),
                course: None,
            };
            Some((started.video.clone(), local))
        })
    }

    fn downloaded(&self, started: &Started) -> Option<(String, Local)> {
        let video = self.copy_of(started)?;
        let local = self.downloads.as_ref()?.local(&video)?;
        Some((video, local))
    }

    /// The video that was asked for, of a film or an episode.
    fn copy_of(&self, started: &Started) -> Option<String> {
        let downloads = self.downloads.as_ref()?;
        if started.episode.is_none() {
            return downloads.of_film(&started.title);
        }
        let video = &started.video;
        downloads.progress(video).map(|_| video.clone())
    }

    /// The episodes of a series that can be copied: all of them, even while
    /// only the copies are shown, but not those that a drive holds.
    fn to_copy(&self, series: &str) -> Vec<EpisodeVideo> {
        let mut episodes = self.on_server.episodes(series);
        if episodes.is_empty() {
            episodes = self.browse.library().episodes(series);
        }
        let on_drive = |video: &str| self.copies_of(video).any(|it| self.file(it).is_some());
        let episodes = episodes.iter();
        episodes
            .filter(|it| !it.on_drive && !on_drive(&it.video))
            .cloned()
            .collect()
    }

    /// Of these episodes as a whole, once all were asked for.
    fn describe_all(&self, episodes: &[EpisodeVideo]) -> Described {
        let mut described = Described::default();
        let Some(downloads) = &self.downloads else {
            return described;
        };
        let episodes = episodes.iter().filter(|it| !it.on_drive);
        let progress: Option<Vec<_>> = episodes.map(|it| downloads.progress(&it.video)).collect();
        let Some(progress) = progress.filter(|it| !it.is_empty()) else {
            return described;
        };
        let done = progress.iter().filter(|it| **it == Progress::Done).count();
        let is_going = |it: &Progress| matches!(it, Progress::Waiting | Progress::Copying(_));
        let state = if done == progress.len() {
            ViewDownload::Downloaded
        } else if progress.contains(&Progress::WaitingForWifi) {
            ViewDownload::WaitingForWifi
        } else if !progress.iter().any(is_going) {
            if progress.contains(&Progress::NoRoom) {
                ViewDownload::NoRoom
            } else {
                ViewDownload::Gone
            }
        } else {
            let under_way = progress.iter().find_map(|it| match it {
                Progress::Copying(part) => Some(*part),
                _ => None,
            });
            if done == 0 && under_way.is_none() {
                ViewDownload::Waiting
            } else {
                let part = done as f64 + under_way.unwrap_or_default();
                described.put("progress", &(part / progress.len() as f64));
                ViewDownload::Copying
            }
        };
        described.put("state", &state.repr);
        described
    }

    /// Tells how far a copy is.
    pub(super) fn put_state(&self, described: &mut Described, progress: Progress) {
        let state = match progress {
            Progress::Waiting => ViewDownload::Waiting,
            Progress::WaitingForWifi => ViewDownload::WaitingForWifi,
            Progress::Copying(part) => {
                described.put("progress", &part);
                ViewDownload::Copying
            }
            Progress::Done => ViewDownload::Downloaded,
            Progress::NoRoom => ViewDownload::NoRoom,
            Progress::Gone => ViewDownload::Gone,
        };
        described.put("state", &state.repr);
    }

    fn describe_download(&self, video: &str) -> Described {
        let mut described = Described::default();
        let Some(downloads) = &self.downloads else {
            return described;
        };
        let Some(progress) = downloads.progress(video) else {
            return described;
        };
        self.put_state(&mut described, progress);
        if let Some(size) = downloads.size(video) {
            described.put("size", &(size as f64));
        }
        described
    }
}

impl Browser {
    /// Goes on with the downloads of the viewer. To call once.
    pub fn follow_downloads(mut self: Pin<&mut Self>) {
        let browser = self.qt_thread();
        let state = self.as_mut().rust_mut();
        #[cfg(target_os = "android")]
        let opened = downloads::of_process(&state.kept_in);
        #[cfg(not(target_os = "android"))]
        let opened = downloads::open(&state.kept_in);
        match opened {
            Ok(downloads) => {
                downloads.watch(move || {
                    // Nothing to show once the window has closed.
                    let _ = browser.queue(Browser::take_downloads);
                });
                downloads.be(state.account.clone());
                self.rust_mut().downloads = Some(downloads);
            }
            Err(error) => warn!(%error, "nothing can be downloaded"),
        }
    }

    fn take_downloads(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        let done = state.downloads.as_ref().map(|it| it.done());
        let done = done.unwrap_or_default();
        let is_new = state.downloaded != done;
        state.downloaded = done;
        state.downloads_edition += 1;
        // The library comes first, if the server gives it.
        let is_shown = !state.awaited || state.offline;
        if is_new && is_shown {
            state.failed = false;
            self.as_mut().show();
        }
        let mut state = self.as_mut().rust_mut();
        state.show_copies();
        state.come_to_copies();
        #[cfg(target_os = "android")]
        self.as_mut().keep_downloading();
        self.changed();
    }

    /// Tells Android that there is something to copy. It is told again each time,
    /// as it may have refused, or stopped what it had started.
    #[cfg(target_os = "android")]
    fn keep_downloading(self: Pin<&mut Self>) {
        let state = self.rust();
        let underway = state.downloads.as_ref().and_then(|it| it.underway());
        if underway.is_some() {
            transfers::keep(state.kept_in.allows_mobile_data());
        }
    }

    pub(super) fn allow_mobile_data(self: Pin<&mut Self>, is_allowed: bool) {
        self.rust().kept_in.keep_mobile_data(is_allowed);
        if let Some(downloads) = &self.rust().downloads {
            downloads.allow_metered(is_allowed);
        }
    }

    /// Copies these videos. When all the copies were asked for, cancels those
    /// that are not whole, or else removes them all.
    pub(super) fn download(mut self: Pin<&mut Self>, videos: &[Started]) {
        let state = self.rust();
        let Some(downloads) = &state.downloads else {
            return;
        };
        let copies: Vec<_> = videos.iter().filter_map(|it| state.copy_of(it)).collect();
        if copies.len() == videos.len() {
            let is_pending = |it: &&String| downloads.progress(it) != Some(Progress::Done);
            let pending: Vec<_> = copies.iter().filter(is_pending).cloned().collect();
            if pending.is_empty() {
                self.as_mut().rust_mut().browse.ask_removal(copies);
                self.changed();
            } else {
                self.remove_downloads(&pending);
            }
            return;
        }
        for started in videos {
            let library = state.browse.library();
            let Some(title) = library.title(&started.title) else {
                continue;
            };
            let shown = library.episodes(&title.id).iter();
            let mut episodes = shown.chain(state.on_server.episodes(&title.id));
            let episode = episodes.find(|it| it.video == started.video).cloned();
            // Gone meanwhile: it is not to be taken for a film.
            if started.episode.is_some() && episode.is_none() {
                continue;
            }
            downloads.add(title.clone(), started.video.clone(), episode);
        }
        self.take_downloads();
    }

    /// Asks before all that is left of a series is copied. Once all the copies
    /// were asked for, the same button cancels or removes them.
    pub(super) fn download_series(mut self: Pin<&mut Self>, series: String) {
        let state = self.rust();
        if state.downloads.is_none() {
            return;
        }
        let episodes = state.to_copy(&series);
        let mut missing = episodes
            .iter()
            .filter(|it| state.copy_of(&it.start(&series)).is_none())
            .peekable();
        if missing.peek().is_none() {
            let videos: Vec<_> = episodes.iter().map(|it| it.start(&series)).collect();
            return self.download(&videos);
        }
        let size = missing.map(|it| it.size).sum();
        let now = state.now();
        self.as_mut()
            .rust_mut()
            .browse
            .ask_download(series, size, now);
        self.changed();
    }

    /// Copies what is left of a series.
    pub(super) fn copy_series(self: Pin<&mut Self>, series: &str) {
        let episodes = self.rust().to_copy(series);
        let videos: Vec<_> = episodes.iter().map(|it| it.start(series)).collect();
        self.download(&videos);
    }

    pub(super) fn remove_downloads(self: Pin<&mut Self>, videos: &[String]) {
        if let Some(downloads) = &self.rust().downloads {
            for video in videos {
                downloads.remove(video);
            }
        }
        self.take_downloads();
    }

    /// Of the film, or of the whole series, whose page is shown.
    pub fn title_download(&self) -> Described {
        let state = self.rust();
        let Some(page) = state.browse.title_page() else {
            return Described::default();
        };
        let library = state.browse.library();
        if page.is_series(library) {
            return state.describe_all(&state.to_copy(page.title()));
        }
        let next = library.next(page.title());
        let video = next.and_then(|next| state.copy_of(&next));
        video.map_or_else(Described::default, |it| state.describe_download(&it))
    }

    pub fn episode_download(&self, season: i32, episode: i32) -> Described {
        let state = self.rust();
        let episode = state.episode(season, episode);
        episode.map_or_else(Described::default, |it| state.describe_download(&it.video))
    }

    pub fn season_download(&self, season: i32) -> Described {
        let state = self.rust();
        let places = state.season(season);
        places.map_or_else(Described::default, |it| {
            state.describe_all(&state.episodes()[it])
        })
    }

    pub fn is_away(&self) -> bool {
        self.rust().is_away()
    }

    pub fn downloads_edition(&self) -> i32 {
        self.rust().downloads_edition
    }

    pub fn removing(&self) -> i32 {
        let removal = self.rust().browse.removal();
        removal.map_or(0, |removal| super::number(removal.count()))
    }

    /// Whether it is asked if a whole series is to be downloaded.
    pub fn asks_for_series(&self) -> bool {
        self.rust().browse.series_download().is_some()
    }

    /// Of what would be downloaded, in bytes, or 0 when it is not known.
    pub fn series_size(&self) -> f64 {
        let download = self.rust().browse.series_download();
        download.and_then(|it| it.size).unwrap_or(0) as f64
    }

    pub fn series_agreed(&self) -> bool {
        let download = self.rust().browse.series_download();
        download.is_some_and(|it| it.question.is_agreed)
    }

    pub fn removal_agreed(&self) -> bool {
        let removal = self.rust().browse.removal();
        removal.is_some_and(|removal| removal.question.is_agreed)
    }
}
