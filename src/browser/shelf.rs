//! The page of what was copied to the console.

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use hearth_kit::shelf::{Entry, Line};
use hearth_kit_ui::described::{Describe, Described, number};

use super::BrowserRust;
use crate::bridge::browser::ffi::Browser;
use crate::browse::Page;
use crate::downloads::{Copy, Progress};
use crate::library::{EpisodeVideo, Started};
use crate::owed::Mark;
use crate::pictures::Kind;

/// The set that QML names; none for an empty name.
fn set_of(series: &QString) -> Option<String> {
    Some(series.to_string()).filter(|it| !it.is_empty())
}

impl BrowserRust {
    /// Takes the copies as they are now.
    pub(super) fn show_copies(&mut self) {
        let downloads = self.downloads.as_ref();
        self.copies = downloads.map(|it| it.copies()).unwrap_or_default();
        let entries = self.copies.iter().map(|copy| {
            let episode = copy.episode.as_ref().map(|it| &it.episode);
            let of = |number: Option<u32>| number.unwrap_or_default();
            Entry {
                id: copy.video.clone(),
                set: episode.map(|_| copy.title.id.clone()),
                order: episode.map_or_else(Default::default, |it| (of(it.season), of(it.number))),
            }
        });
        self.browse.show_copies(entries.collect(), self.offline);
    }

    /// Without the server, goes to the copies if one can be watched.
    pub(super) fn come_to_copies(&mut self) {
        if self.offline && self.copies.iter().any(|it| it.progress == Progress::Done) {
            self.browse.open_downloads();
        }
    }

    /// Where a copy of an episode is watched from, as the page of its series would.
    fn start_of(&self, copy: &Copy, saved: &EpisodeVideo) -> Started {
        let library = self.browse.library();
        let title = copy.title.id.as_str();
        let started = library.started.iter().find(|it| it.video == copy.video);
        if let Some(started) = started {
            return started.clone();
        }
        let mut episodes = library.episodes(title).iter();
        if let Some(episode) = episodes.find(|it| it.video == copy.video) {
            return episode.start(title);
        }
        let mut start = saved.start(title);
        // Its series was not read since the server was told of a place.
        match self.on_server.marks.get(&copy.video) {
            Some(&Mark::At(millis)) => start.position = millis as f64 / 1000.0,
            Some(Mark::Watched) => start.position = 0.0,
            None => {}
        }
        start
    }

    fn describe_line(&self, line: &Line, is_open: bool) -> Described {
        let mut described = Described::default();
        let Some(copy) = (match line {
            &Line::One(entry) => self.copies.get(entry),
            Line::Set(members) => members.first().and_then(|&it| self.copies.get(it)),
        }) else {
            return described;
        };
        match line {
            Line::Set(members) => {
                described.put_text("series", &copy.title.id);
                let copies = members.iter().filter_map(|&it| self.copies.get(it));
                let size: u64 = copies.filter_map(|it| it.size).sum();
                described.put_text("name", &copy.title.name);
                described.put("count", &number(members.len()));
                described.put("size", &(size as f64));
                self.put_picture(&mut described, copy, false);
            }
            Line::One(_) => {
                let episode = copy.episode.as_ref();
                let name = match episode {
                    Some(it) if is_open => &it.episode.name,
                    _ => &copy.title.name,
                };
                described.put_text("name", name);
                if let Some(episode) = episode {
                    let numbers = [
                        ("season", episode.episode.season),
                        ("number", episode.episode.number),
                    ];
                    for (key, value) in numbers {
                        if let Some(value) = value {
                            described.put(key, &(value as i32));
                        }
                    }
                }
                let length = episode.map_or(copy.title.length, |it| it.length);
                if let Some(length) = length {
                    described.put(
                        "minutes",
                        &number((length / 60.0).round().max(1.0) as usize),
                    );
                }
                if let Some(size) = copy.size {
                    described.put("size", &(size as f64));
                }
                self.put_state(&mut described, copy.progress);
                self.put_picture(&mut described, copy, episode.is_some());
            }
        }
        described
    }

    fn put_picture(&self, described: &mut Described, copy: &Copy, of_episode: bool) {
        let art = &copy.title.pictures;
        let still = copy
            .episode
            .as_ref()
            .and_then(|it| it.episode.still.as_ref());
        let title = copy.title.id.as_str();
        let picture = if of_episode {
            (still.map(|it| (Kind::Still, copy.video.as_str(), it)))
                .or_else(|| art.backdrop.as_ref().map(|it| (Kind::Backdrop, title, it)))
        } else {
            (art.poster.as_ref().map(|it| (Kind::Poster, title, it)))
                .or_else(|| art.backdrop.as_ref().map(|it| (Kind::Backdrop, title, it)))
        };
        let address = picture.map(|(kind, of, version)| self.address(kind, of, version));
        described.put_text_if("picture", address.as_deref());
    }

    fn copy_of_video(&self, video: &str) -> Option<&Copy> {
        self.copies.iter().find(|it| it.video == video)
    }
}

impl Browser {
    pub fn has_downloads(&self) -> bool {
        self.rust().browse.is_shown(Page::Downloads)
    }

    pub fn copy_count(&self, series: &QString) -> i32 {
        let set = set_of(series);
        number(self.rust().browse.shelf().lines_of(set.as_deref()).len())
    }

    pub fn copy_at(&self, series: &QString, place: i32) -> Described {
        let state = self.rust();
        let set = set_of(series);
        let lines = state.browse.shelf().lines_of(set.as_deref());
        let line = usize::try_from(place).ok().and_then(|it| lines.get(it));
        line.map_or_else(Described::default, |it| {
            state.describe_line(it, set.is_some())
        })
    }

    pub fn copy_place(&self) -> i32 {
        number(self.rust().browse.shelf().place())
    }

    pub fn copy_on_action(&self) -> bool {
        self.rust().browse.shelf().on_action()
    }

    pub fn copied_series(&self) -> QString {
        let set = self.rust().browse.shelf().open_set();
        set.map(QString::from).unwrap_or_default()
    }

    pub fn copied_series_name(&self) -> QString {
        let state = self.rust();
        let set = state.browse.shelf().open_set();
        let mut copies = state.copies.iter();
        let copy = set.and_then(|set| copies.find(|it| it.title.id == set));
        copy.map(|it| QString::from(&it.title.name))
            .unwrap_or_default()
    }

    pub fn copied_size(&self) -> f64 {
        let sizes = self.rust().copies.iter().filter_map(|it| it.size);
        sizes.sum::<u64>() as f64
    }

    pub fn free_space(&self) -> f64 {
        let downloads = self.rust().downloads.as_ref();
        downloads.and_then(|it| it.free_space()).unwrap_or_default() as f64
    }

    /// Watches a copy, once it is whole.
    pub(super) fn open_copy(mut self: Pin<&mut Self>, video: &str) {
        let state = self.rust();
        let Some(copy) = state.copy_of_video(video) else {
            return;
        };
        if copy.progress != Progress::Done {
            return;
        }
        let started = match &copy.episode {
            Some(saved) => Some(state.start_of(copy, saved)),
            None => state.browse.library().next(&copy.title.id),
        };
        if let Some(started) = started {
            self.as_mut().rust_mut().unattended = 0;
            self.play(started);
        }
    }

    /// Gives up a copy that is on its way, or asks before removing it.
    pub(super) fn discard_copy(mut self: Pin<&mut Self>, video: String) {
        let state = self.rust();
        let Some(copy) = state.copy_of_video(&video) else {
            return;
        };
        if copy.progress == Progress::Done {
            self.as_mut().rust_mut().browse.ask_removal(vec![video]);
            self.changed();
        } else {
            self.remove_downloads(&[video]);
        }
    }
}
