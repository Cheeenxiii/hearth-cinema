//! The page of the television.

use std::mem;
use std::pin::Pin;
use std::sync::Arc;
use std::thread;

use cxx_qt::{CxxQtType, Threading};
use hearth_kit_ui::described::{Describe, Described, number};
use jiff::Timestamp;
use tracing::error;

use super::BrowserRust;
use crate::bridge::browser::ffi::{Browser, Page as ViewPage};
use crate::browse::Page;
use crate::guide;
use crate::jellyfin::{self, Server};
use crate::pictures::Kind;
use crate::playback::Dial;
use crate::source::{LiveChannel, Source, Tuner};
use crate::tv::Programme;

/// As the dates of QML: milliseconds.
fn milliseconds(time: Timestamp) -> f64 {
    time.as_millisecond() as f64
}

impl BrowserRust {
    /// Tells whether the guide on the screen starts at another half hour.
    pub(super) fn pass_time(&mut self) -> bool {
        let moved = self.browse.guide.pass(Timestamp::now());
        moved && self.edition > 0 && self.browse.page() == Page::Tv
    }

    fn describe_programme(&self, programme: &Programme) -> Described {
        let mut described = Described::default();
        described.put_text("id", &programme.id);
        described.put_text("name", &programme.name);
        described.put_text_if("episode", programme.episode.as_deref());
        described.put_text("synopsis", &programme.synopsis);
        described.put("start", &milliseconds(programme.start));
        described.put("end", &milliseconds(programme.end));
        let picture = programme.picture.as_ref();
        let address = picture.map(|it| self.address(Kind::Programme, &programme.id, it));
        described.put_text_if("picture", address.as_deref());
        described
    }
}

impl Browser {
    pub fn has_tv(&self) -> bool {
        self.rust().browse.is_shown(Page::Tv)
    }

    pub fn channel(&self) -> i32 {
        number(self.rust().browse.guide.place())
    }

    pub fn programme(&self) -> i32 {
        number(self.rust().browse.guide.focus())
    }

    pub fn guide_from(&self) -> f64 {
        milliseconds(self.rust().browse.guide.from())
    }

    pub fn scroll_guide(mut self: Pin<&mut Self>, from: f64) {
        if let Ok(from) = Timestamp::from_millisecond(from as i64) {
            self.as_mut().rust_mut().browse.guide.scroll(from);
            self.changed();
        }
    }

    pub fn settle_guide(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().browse.guide.settle();
        self.changed();
    }

    pub fn follow_guide(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().browse.guide.follow();
        self.changed();
    }

    pub fn guide_now(&self) -> f64 {
        milliseconds(self.rust().browse.guide.now())
    }

    pub fn guide_start(&self) -> f64 {
        milliseconds(self.rust().browse.guide.hours().0)
    }

    pub fn guide_length(&self) -> f64 {
        guide::LENGTH.as_millis() as f64
    }

    pub fn guide_shown(&self) -> f64 {
        guide::SHOWN.as_millis() as f64
    }

    pub fn programmes_pending(&self) -> bool {
        let state = self.rust();
        state.programmes_reading && !state.browse.guide.is_known()
    }

    pub fn channel_count(&self) -> i32 {
        number(self.rust().browse.guide.channels().len())
    }

    pub fn channel_at(&self, channel: i32) -> Described {
        let mut described = Described::default();
        let state = self.rust();
        let channels = state.browse.guide.channels();
        let channel = usize::try_from(channel)
            .ok()
            .and_then(|it| channels.get(it));
        let Some(channel) = channel else {
            return described;
        };
        described.put_text("name", &channel.name);
        described.put_text_if("number", channel.number.as_deref());
        let logo = channel.logo.as_ref();
        let address = logo.map(|logo| state.address(Kind::Channel, &channel.id, logo));
        described.put_text_if("logo", address.as_deref());
        described
    }

    pub fn programme_count(&self, channel: i32) -> i32 {
        let guide = &self.rust().browse.guide;
        usize::try_from(channel).map_or(0, |channel| number(guide.cells(channel).len()))
    }

    pub fn programme_at(&self, channel: i32, place: i32) -> Described {
        let state = self.rust();
        let cell = usize::try_from(channel).ok().and_then(|channel| {
            let cells = state.browse.guide.cells(channel);
            cells.get(usize::try_from(place).ok()?).copied()
        });
        let Some(cell) = cell else {
            return Described::default();
        };
        let programme = cell.programme;
        let mut described =
            programme.map_or_else(Described::default, |it| state.describe_programme(it));
        described.put("from", &milliseconds(cell.start));
        described.put("until", &milliseconds(cell.end));
        described
    }

    pub fn programme_shown(&self, channel: i32, time: f64) -> Described {
        let state = self.rust();
        let time = Timestamp::from_millisecond(time as i64).ok();
        let programme = usize::try_from(channel)
            .ok()
            .zip(time)
            .and_then(|(channel, time)| state.browse.guide.shown(channel, time));
        programme.map_or_else(Described::default, |it| state.describe_programme(it))
    }

    /// Time has passed on the page of the television.
    pub fn pass_time(mut self: Pin<&mut Self>) {
        let moved = self.as_mut().rust_mut().pass_time();
        self.as_mut().changed();
        if moved {
            self.as_mut().renew();
        }
        if self.page() == ViewPage::Tv {
            self.ask_programmes();
        }
    }

    /// Reads what the channels show, for the page of the television, when it is
    /// due.
    pub(super) fn ask_programmes(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        let is_due = state.browse.guide.is_due() && !state.programmes_reading && !state.linking;
        let Some(account) = state.account.clone().filter(|_| is_due) else {
            return;
        };
        state.programmes_asked += 1;
        state.programmes_reading = true;
        let asked = state.programmes_asked;
        let (start, _) = state.browse.guide.hours();
        let (from, until) = state.browse.guide.needed();
        self.as_mut().changed();
        let viewer = self.qt_thread();
        thread::spawn(move || {
            let server = Server::of(&account);
            let read = server.programmes(&account.session, from, until);
            // Nothing to show once the window has closed.
            let _ = viewer.queue(move |browser| browser.receive_programmes(asked, start, read));
        });
    }

    fn receive_programmes(
        mut self: Pin<&mut Self>,
        asked: u64,
        start: Timestamp,
        read: jellyfin::Result<Vec<Programme>>,
    ) {
        let mut state = self.as_mut().rust_mut();
        if state.programmes_asked != asked {
            return;
        }
        state.programmes_reading = false;
        match read {
            Ok(programmes) => state.browse.guide.show(start, programmes),
            Err(jellyfin::Error::Refused) => {
                self.sign_out();
                return;
            }
            Err(error) => {
                error!(%error, "cannot read what the channels show");
                if error.is_absence() {
                    self.as_mut().lose_server();
                }
            }
        }
        self.as_mut().changed();
        self.renew();
    }

    /// Plays what the channel at this place of the guide shows now.
    pub(super) fn watch(mut self: Pin<&mut Self>, place: usize) {
        let viewer = self.qt_thread();
        let mut state = self.as_mut().rust_mut();
        state.on_channel = true;
        state.asked += 1;
        state.reading_postponed |= mem::take(&mut state.reading);
        state.browse.guide.go_to(place);
        let channels = state.browse.guide.channels();
        let count = channels.len();
        let (Some(account), Some(channel)) = (state.account.clone(), channels.get(place)) else {
            self.come_back();
            return;
        };
        let live = LiveChannel {
            server: Server::of(&account),
            session: account.session.clone(),
            id: channel.id.clone(),
            title: channel.name.clone(),
            wishes: state.wishes(&channel.id),
            subtitles_size: state.browse.settings.preferences.subtitles_size,
        };
        let choices = state.choice_of(&channel.id);
        let tuner = Tuner {
            dial: Dial {
                count,
                current: place,
            },
            tune: Box::new(move |place| {
                // Nothing to play once the window has closed.
                let _ = viewer.queue(move |browser| browser.watch(place));
            }),
        };
        let source = Source::channel(live, Arc::clone(&state.teller), choices, tuner);
        self.show_player(source);
    }
}
