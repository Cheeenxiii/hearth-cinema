//! The episodes that can be watched instead of the one that plays.

use std::pin::Pin;

use cxx_qt::CxxQtType;

use super::{Described, number};
use crate::bridge::browser::ffi::Browser;
use crate::library::EpisodeVideo;

/// The episodes of a series, in the order of the player. The library may lose
/// them while one plays, with the server.
#[derive(Default)]
pub(super) struct Beside {
    pub series: String,
    pub episodes: Vec<EpisodeVideo>,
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

    /// Plays one of them, once the last one is left.
    pub(super) fn jump(mut self: Pin<&mut Self>, place: usize) {
        self.as_mut().rust_mut().unattended = 0;
        let Beside { series, episodes } = &self.rust().beside;
        match episodes.get(place).map(|episode| episode.start(series)) {
            Some(started) => self.play(&started),
            None => self.come_back(),
        }
    }
}
