//! The episodes that can be watched instead of the one that plays.

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList};

use super::{BrowserRust, Described, number};
use crate::bridge::browser::ffi::Browser;
use crate::browse::Places;
use crate::library::{EpisodeVideo, Started};
use crate::playback;

/// The episodes of a series, in the order of the player. The library may lose
/// them while one plays, with the server.
#[derive(Default)]
pub(super) struct Beside {
    pub series: String,
    pub episodes: Vec<EpisodeVideo>,
}

/// Two places as near as this, in seconds, are the same for the viewer.
const NEAR: f64 = 5.0;

impl BrowserRust {
    /// Where the viewer left this video on this device, in seconds, when they
    /// went on with it elsewhere since.
    pub(super) fn left_here(&self, started: &Started) -> Option<f64> {
        let session = &self.account.as_ref()?.session;
        let copy = self.local(started).map(|(copy, _)| copy);
        let video = copy.as_ref().unwrap_or(&started.video);
        let known = self.on_server.marks.get(video).copied();
        let here = self.owed.as_ref()?.choice(session, video, known)?.position;
        ((here - started.position).abs() > NEAR).then_some(here)
    }
}

impl Browser {
    /// Those beside the episode that plays, and all those of its series if the
    /// server just gave them. The viewer may have left that episode since.
    pub(super) fn put_beside(
        mut self: Pin<&mut Self>,
        plays: u64,
        beside: Beside,
        learnt: Option<Vec<EpisodeVideo>>,
    ) {
        let mut state = self.as_mut().rust_mut();
        if !state.playing || state.plays != plays {
            return;
        }
        let series = beside.series.clone();
        state.beside = beside;
        match learnt {
            Some(episodes) => self.learn_episodes(series, episodes),
            None => self.renew(),
        }
    }

    pub fn beside_count(&self) -> i32 {
        number(self.rust().beside.episodes.len())
    }

    pub fn beside_at(&self, place: i32) -> Described {
        let state = self.rust();
        let episodes = &state.beside.episodes;
        let episode = usize::try_from(place).ok().and_then(|it| episodes.get(it));
        episode.map_or_else(Described::default, |it| state.describe_episode(it))
    }

    /// The two places to go on from, here and elsewhere, as the player writes
    /// them, or empty for the start; none when the viewer has nothing to choose.
    pub fn places(&self) -> QStringList {
        let places = self.rust().browse.places().map(Places::both);
        let mut written = QStringList::default();
        for place in places.into_iter().flatten() {
            let place = (place > 0.0).then(|| playback::clock(place));
            written.append(QString::from(&place.unwrap_or_default()));
        }
        written
    }

    pub fn place_answer(&self) -> i32 {
        let places = self.rust().browse.places();
        places.map_or(0, |places| number(places.answer()))
    }

    /// Plays one of them, once the last one is left.
    pub(super) fn jump(mut self: Pin<&mut Self>, place: usize) {
        self.as_mut().rust_mut().unattended = 0;
        let Beside { series, episodes } = &self.rust().beside;
        match episodes.get(place).map(|episode| episode.start(series)) {
            Some(started) => self.play(started),
            None => self.come_back(),
        }
    }
}
