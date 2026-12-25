//! What the window holds: the songs that play, the threads that work for them,
//! and who holds which button.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use hearth_controller::buttons::Button;
use hearth_controller::{Hand, Heard};
use hearth_design::navigation::Direction;
use hearth_kit::worker::Worker;
use tracing::{error, info, warn};

use crate::covers::Covers;
use crate::drive;
use crate::held::{Act, Held};
use crate::library::{Library, Song};
use crate::lyrics::Lyrics;
use crate::playback::Order;
use crate::player::{Player, Report};
use crate::playing::{Errand, Playing, Sign, direction_of};
use crate::queue::Queue;
use crate::track::{Source, Track};

/// What the threads tell.
pub enum News {
    Player(Report),
    Words(Track, Option<Lyrics>),
    /// The songs to play, in order.
    Songs(Vec<Track>),
}

/// Takes the news, from any thread.
pub type Tell = Arc<dyn Fn(News) + Send + Sync>;

struct Threads {
    player: Player,
    reader: Worker,
    covers: Arc<Covers>,
    /// The number of the song that plays: the words of the others are not looked
    /// for any more.
    current: Arc<AtomicU64>,
    tell: Tell,
}

#[derive(Default)]
pub struct Stage {
    pub playing: Playing,
    held: Held,
    threads: Option<Threads>,
    /// The songs are read.
    is_ready: bool,
    /// The listener is asked whether to quit, and is on the button that does.
    quits: Option<bool>,
    has_left: bool,
    nudges: Vec<Option<Direction>>,
}

impl Stage {
    /// Starts the threads, which end with this, and plays the songs of these
    /// directories.
    pub fn start(&mut self, directories: Vec<PathBuf>, tell: Tell) -> anyhow::Result<Arc<Covers>> {
        let covers = Arc::new(Covers::open()?);
        let reports = Arc::clone(&tell);
        let player = Player::new(&[], move |report| reports(News::Player(report)))?;
        let reader = Worker::new("songs")?;
        let songs = Arc::clone(&tell);
        reader.run(move || songs(News::Songs(read(&directories))));
        self.threads = Some(Threads {
            player,
            reader,
            covers: Arc::clone(&covers),
            current: Arc::default(),
            tell,
        });
        Ok(covers)
    }

    pub fn hand(&self) -> Hand {
        self.held.hand()
    }

    pub fn is_ready(&self) -> bool {
        self.is_ready
    }

    /// Whether the listener is asked to quit, and then, whether they are about to.
    pub fn quits(&self) -> Option<bool> {
        self.quits
    }

    pub fn has_left(&self) -> bool {
        self.has_left
    }

    pub fn learn(&mut self, news: News) {
        match news {
            News::Player(report @ Report::Started(_)) => {
                info!("a song starts");
                self.playing.take(report);
            }
            News::Player(report) => self.playing.take(report),
            News::Words(track, words) => self.playing.learn(&track, words),
            News::Songs(tracks) => {
                self.is_ready = true;
                if let Some(threads) = &self.threads {
                    threads.covers.know(&tracks);
                }
                self.playing.play(Queue::new(tracks, 0));
            }
        }
        self.obey();
    }

    pub fn hear(&mut self, heard: Heard) -> Vec<Act> {
        let acts = self.held.hear(heard);
        self.follow(&acts);
        acts
    }

    pub fn let_keys_go(&mut self) {
        let acts = self.held.let_keys_go();
        self.follow(&acts);
    }

    /// Whether [`Self::tick`] has something to do later.
    pub fn is_ticking(&self) -> bool {
        self.held.is_ticking()
    }

    /// Repeats the button that is held. False when nothing happened.
    pub fn tick(&mut self) -> bool {
        let acts = self.held.tick();
        self.follow(&acts);
        !acts.is_empty()
    }

    /// Where the listener found nothing; `None` for a button that does nothing.
    pub fn take_nudges(&mut self) -> Vec<Option<Direction>> {
        std::mem::take(&mut self.nudges)
    }

    fn follow(&mut self, acts: &[Act]) {
        for act in acts {
            match (*act, self.quits) {
                (Act::Release(button), _) => self.playing.release(button),
                (Act::Press(button), Some(is_on_quit)) => self.answer(button, is_on_quit),
                (Act::Repeat(_), Some(_)) => {}
                (Act::Press(button), None) => self.playing.press(button),
                (Act::Repeat(repeat), None) => self.playing.repeat(repeat),
            }
            for sign in self.playing.take_signs() {
                match sign {
                    Sign::Nudge(direction) => self.nudges.push(direction),
                    Sign::Leave => self.quits = Some(false),
                }
            }
        }
        self.obey();
    }

    fn answer(&mut self, button: Button, is_on_quit: bool) {
        match button {
            Button::Left if is_on_quit => self.quits = Some(false),
            Button::Right if !is_on_quit => self.quits = Some(true),
            Button::Confirm if is_on_quit => self.has_left = true,
            Button::Confirm | Button::Back => self.quits = None,
            _ => self.nudges.push(direction_of(button)),
        }
    }

    /// Gives the threads what there is to do.
    fn obey(&mut self) {
        let errands = self.playing.take_errands();
        let Some(threads) = &self.threads else {
            return;
        };
        for errand in errands {
            match errand {
                Errand::Play(order) => threads.play(order),
                Errand::FindWords(track) => threads.find_words(track),
            }
        }
    }
}

impl Threads {
    fn play(&self, order: Order<Track>) {
        let done = match order {
            Order::Open(track, ticket) => self.player.obey(Order::Open(&track.address(), ticket)),
            Order::FollowWith(next) => {
                let track = next.as_ref().map(|(track, _)| track.clone());
                self.covers.prepare(track);
                let next = next.map(|(track, ticket)| (track.address(), ticket));
                let next = next.as_ref().map(|(address, ticket)| (&**address, *ticket));
                self.player.obey(Order::FollowWith(next))
            }
            Order::Play => self.player.obey(Order::Play),
            Order::Pause => self.player.obey(Order::Pause),
            Order::Seek(position) => self.player.obey(Order::Seek(position)),
            Order::Stop => self.player.obey(Order::Stop),
        };
        if let Err(error) = done {
            error!(%error, "the player does not obey");
        }
    }

    fn find_words(&self, track: Track) {
        let number = track.number();
        let tell = Arc::clone(&self.tell);
        let current = Arc::clone(&self.current);
        current.store(number, Ordering::Relaxed);
        self.reader.run(move || {
            if current.load(Ordering::Relaxed) != number {
                return;
            }
            let words = track.lyrics().unwrap_or_else(|error| {
                warn!(%error, "the words of a song are not read");
                None
            });
            tell(News::Words(track, words));
        });
    }
}

/// Album after album.
fn read(directories: &[PathBuf]) -> Vec<Track> {
    let mut tracks = Vec::new();
    for directory in directories {
        let mut found: HashMap<_, _> = drive::find(directory)
            .into_iter()
            .map(|found| (found.id.clone(), found))
            .collect();
        let songs = found.values().filter_map(song);
        let library = Library::new(songs.collect::<Vec<_>>());
        let songs = library.albums.into_iter().flat_map(|album| album.songs);
        tracks.extend(songs.filter_map(|song| {
            let source = Source::Drive(found.remove(&song.id)?);
            Some(Track::new(song, source))
        }));
    }
    tracks
}

fn song(found: &drive::Found) -> Option<Song> {
    found
        .read()
        .inspect_err(|error: &io::Error| warn!(%error, "a song is not read"))
        .ok()
        .flatten()
}

#[cfg(test)]
mod tests {
    use hearth_controller::Change;
    use hearth_controller::buttons::Device;

    use super::*;

    fn press(stage: &mut Stage, button: Button) {
        for change in [Change::Pressed(button), Change::Released(button)] {
            stage.hear(Heard::Button(Device::Keyboard, change));
        }
    }

    #[test]
    fn the_listener_is_asked_before_the_music_stops() {
        let mut stage = Stage::default();
        press(&mut stage, Button::Back);
        assert_eq!(stage.quits(), Some(false));
        press(&mut stage, Button::Confirm);
        assert_eq!((stage.quits(), stage.has_left()), (None, false));
        press(&mut stage, Button::Back);
        press(&mut stage, Button::Right);
        press(&mut stage, Button::Back);
        assert_eq!((stage.quits(), stage.has_left()), (None, false));
        for button in [Button::Back, Button::Right, Button::Confirm] {
            press(&mut stage, button);
        }
        assert!(stage.has_left());
    }
}
