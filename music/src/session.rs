//! What the system shows of the music, and asks of it, while the listener does
//! something else.

use std::time::{Duration, Instant};

use crate::playing::Playing;
use crate::track::Track;

/// How far the song may be from where the system believes it, before it is told
/// again.
const DRIFT: Duration = Duration::from_millis(1500);

/// What the system asks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    Play,
    Pause,
    Next,
    Previous,
    /// Goes to this place in the song, in seconds.
    Seek(f64),
}

/// The song, and what can be done with it.
pub struct Status {
    pub track: Track,
    pub is_playing: bool,
    pub can_skip: bool,
    /// In seconds.
    pub position: f64,
}

impl Status {
    /// Whether the system believes the same as `now`, this long after it was told.
    fn leads_to(&self, now: &Self, since: Duration) -> bool {
        let since = if self.is_playing {
            since
        } else {
            Duration::ZERO
        };
        let drift = self.position + since.as_secs_f64() - now.position;
        self.track == now.track
            && self.is_playing == now.is_playing
            && self.can_skip == now.can_skip
            && drift.abs() <= DRIFT.as_secs_f64()
    }
}

/// Tells the system, or that there is no song any more.
pub type Tell = Box<dyn Fn(Option<&Status>)>;

/// The system knows by itself how the time goes: it is only told of the rest.
#[derive(Default)]
pub struct Session {
    tell: Option<Tell>,
    told: Option<(Status, Instant)>,
}

impl Session {
    pub fn new(tell: Tell) -> Self {
        Self {
            tell: Some(tell),
            told: None,
        }
    }

    /// Tells the system what it does not know yet.
    pub fn follow(&mut self, playing: &Playing, now: Instant) {
        let Some(tell) = &self.tell else {
            return;
        };
        let status = playing.song().map(|track| Status {
            track: track.clone(),
            is_playing: playing.is_playing(),
            can_skip: playing.can_skip(),
            position: playing.reached(),
        });
        let is_known = match (&self.told, &status) {
            (Some((told, at)), Some(status)) => told.leads_to(status, now.duration_since(*at)),
            (told, status) => told.is_none() && status.is_none(),
        };
        if !is_known {
            tell(status.as_ref());
            self.told = status.map(|status| (status, now));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;
    use crate::library::Song;
    use crate::player::Report;
    use crate::queue::Queue;
    use crate::track;

    /// What was told: the title of the song, whether it plays, and its place.
    type Told = Option<(String, bool, f64)>;

    struct Followed {
        session: Session,
        playing: Playing,
        start: Instant,
        told: mpsc::Receiver<Told>,
    }

    impl Followed {
        fn new() -> Self {
            let (tell, told) = mpsc::channel();
            let tell = move |status: Option<&Status>| {
                let status = status.map(|status| {
                    let title = status.track.song().title.clone();
                    (title, status.is_playing, status.position)
                });
                assert!(tell.send(status).is_ok());
            };
            Self {
                session: Session::new(Box::new(tell)),
                playing: Playing::default(),
                start: Instant::now(),
                told,
            }
        }

        fn after(&mut self, seconds: u64) -> Vec<Told> {
            let now = self.start + Duration::from_secs(seconds);
            self.session.follow(&self.playing, now);
            self.told.try_iter().collect()
        }
    }

    fn songs() -> Queue<Track> {
        let songs = ["a", "b"].map(|title| {
            track::test::track(Song {
                id: title.to_owned(),
                title: title.to_owned(),
                length: Duration::from_secs(100),
                ..Song::default()
            })
        });
        Queue::new(songs.into(), 0)
    }

    fn told(title: &str, is_playing: bool, position: f64) -> Vec<Told> {
        vec![Some((title.to_owned(), is_playing, position))]
    }

    #[test]
    fn the_system_is_told_of_what_it_cannot_know() {
        let mut it = Followed::new();
        assert_eq!(it.after(0), []);
        it.playing.play(songs());
        it.playing.take(Report::Started(1));
        assert_eq!(it.after(0), told("a", true, 0.0));
        // It counts the time by itself.
        it.playing.take(Report::Reached(1, 10.2));
        assert_eq!(it.after(10), []);
        // The server is slow.
        it.playing.take(Report::Reached(1, 12.0));
        assert_eq!(it.after(20), told("a", true, 12.0));
        it.playing.obey(Command::Pause);
        assert_eq!(it.after(21), told("a", false, 12.0));
        assert_eq!(it.after(60), []);
        it.playing.obey(Command::Seek(50.0));
        assert_eq!(it.after(60), told("a", false, 50.0));
        // A finger looks for a place, and has not left the bar.
        it.playing.slide(0.9);
        assert_eq!(it.after(60), []);
        it.playing.cancel_slide();
        it.playing.obey(Command::Next);
        assert_eq!(it.after(61)[0].as_ref().map(|it| &*it.0), Some("b"));
        it.playing.play(Queue::default());
        assert_eq!(it.after(62), [None]);
        assert_eq!(it.after(63), []);
    }
}
