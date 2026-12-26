//! How much of each song the listener hears, for a server that keeps count.

use std::time::Duration;

use jiff::Timestamp;

use crate::track::Track;

/// A song counts once half of it was heard, or this long, in seconds.
const LONG_ENOUGH: f64 = 240.0;
/// Longer than between two reports of the player, in seconds: the listener went
/// elsewhere in the song.
const LEAP: f64 = 2.0;

/// What the listener did with a song.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    /// At this time.
    Started(Timestamp),
    /// They heard enough of it to count, since this time.
    Enough(Timestamp),
    /// They left it at this place, and nothing plays.
    Stopped(Duration),
}

struct Current {
    track: Track,
    since: Timestamp,
    /// In seconds, as the next.
    place: f64,
    heard: f64,
    is_counted: bool,
}

#[derive(Default)]
pub struct Hearing {
    current: Option<Current>,
}

impl Hearing {
    /// This song starts, maybe again. A server learns that its song stopped from the
    /// next one, but not from one of the drives.
    pub fn start(&mut self, track: &Track, since: Timestamp) -> Option<(Track, Heard)> {
        let current = self.current.as_ref();
        // The player can tell of a song that was left before it started.
        if current.is_some_and(|it| it.track == *track && it.heard == 0.0) {
            return None;
        }
        let left = self.stop();
        self.current = Some(Current {
            track: track.clone(),
            since,
            place: 0.0,
            heard: 0.0,
            is_counted: false,
        });
        match track.server() {
            Some(_) => Some((track.clone(), Heard::Started(since))),
            None => left,
        }
    }

    /// The song is at this place, in seconds.
    pub fn reach(&mut self, place: f64) -> Option<(Track, Heard)> {
        let Some(current) = &mut self.current else {
            return None;
        };
        let step = place - current.place;
        current.place = place;
        if (0.0..LEAP).contains(&step) {
            current.heard += step;
        }
        let length = current.track.song().length.as_secs_f64();
        let enough = if length > 0.0 {
            LONG_ENOUGH.min(length / 2.0)
        } else {
            LONG_ENOUGH
        };
        if current.is_counted || current.heard < enough {
            return None;
        }
        current.is_counted = true;
        Some((current.track.clone(), Heard::Enough(current.since)))
    }

    /// Nothing plays any more.
    pub fn stop(&mut self) -> Option<(Track, Heard)> {
        let current = self.current.take()?;
        let place = Duration::try_from_secs_f64(current.place).unwrap_or_default();
        Some((current.track, Heard::Stopped(place)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downloads::Copies;
    use crate::library::Song;
    use crate::server::test::Noting;
    use crate::track::{Source, test::track};
    use std::sync::Arc;

    const SINCE: Timestamp = Timestamp::UNIX_EPOCH;

    fn song(seconds: u64) -> Track {
        let song = Song {
            length: Duration::from_secs(seconds),
            ..Song::default()
        };
        let server = Arc::new(Noting::default());
        Track::new(song, Source::Server(server, Copies::default(), None))
    }

    /// What is told of a song that is heard from one second to another.
    fn hear(hearing: &mut Hearing, from: u32, to: u32) -> Vec<Heard> {
        let told = (from..=to).filter_map(|second| hearing.reach(f64::from(second)));
        told.map(|(_, heard)| heard).collect()
    }

    #[test]
    fn a_song_counts_once_half_of_it_was_heard() {
        let mut hearing = Hearing::default();
        let song = song(100);
        let started = Some((song.clone(), Heard::Started(SINCE)));
        assert_eq!(hearing.start(&song, SINCE), started);
        assert_eq!(hear(&mut hearing, 0, 49), []);
        // What the listener goes past is not heard.
        assert_eq!(hear(&mut hearing, 90, 90), []);
        let played = Heard::Enough(SINCE);
        assert_eq!(hear(&mut hearing, 20, 60), [played]);
        // Once more, as it is repeated.
        assert_eq!(hearing.start(&song, SINCE), started);
        assert_eq!(hear(&mut hearing, 0, 100), [played]);
    }

    #[test]
    fn four_minutes_of_a_long_song_are_enough() {
        let mut hearing = Hearing::default();
        hearing.start(&song(3600), SINCE);
        assert_eq!(hear(&mut hearing, 0, 239), []);
        assert_eq!(hear(&mut hearing, 240, 240).len(), 1);
    }

    #[test]
    fn a_song_is_told_once_to_start_and_to_stop() {
        let mut hearing = Hearing::default();
        let song = song(100);
        hearing.start(&song, SINCE);
        assert_eq!(hearing.start(&song, SINCE), None);
        hearing.reach(1.0);
        let stopped = Heard::Stopped(Duration::from_secs(1));
        assert_eq!(hearing.stop(), Some((song, stopped)));
        assert_eq!(hearing.stop(), None);
    }

    #[test]
    fn a_server_learns_that_the_drives_took_over() {
        let mut hearing = Hearing::default();
        let song = song(100);
        hearing.start(&song, SINCE);
        hearing.reach(1.0);
        let stopped = Heard::Stopped(Duration::from_secs(1));
        let of_drive = track(Song::default());
        assert_eq!(hearing.start(&of_drive, SINCE), Some((song, stopped)));
    }
}
