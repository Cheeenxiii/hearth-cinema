//! What the window holds: what the listener has and what plays, the threads that
//! work for them, and who holds which button.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use hearth_controller::buttons::Button;
use hearth_controller::{Hand, Heard};
use hearth_design::navigation::Direction;
use hearth_kit::files;
use hearth_kit::mounts::Mounts;
use hearth_kit::worker::Worker;
use tracing::{error, info, warn};

use crate::browsing::Browsing;
use crate::covers::Covers;
use crate::held::{Act, Held};
use crate::lyrics::Lyrics;
use crate::playback::Order;
use crate::player::{Player, Report};
use crate::playing::{Errand, Playing, Sign, direction_of};
use crate::queue::Queue;
use crate::records::Records;
use crate::track::Track;

/// What the threads tell.
pub enum News {
    Player(Report),
    Words(Track, Option<Lyrics>),
    /// All that the listener has now.
    Records(Box<Records>),
}

/// Where the music is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Directories(Vec<PathBuf>),
    /// Those that are plugged in, as they come and go.
    Drives,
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
    /// Holds what was played.
    played: Option<PathBuf>,
    tell: Tell,
}

#[derive(Default)]
pub struct Stage {
    pub browsing: Browsing,
    pub playing: Playing,
    /// What plays is seen, and not what there is to play.
    is_on_player: bool,
    /// All that there is plays as soon as it is read.
    plays_all: bool,
    /// Grows each time that the records or the rows of the home change.
    edition: i32,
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
    /// Starts the threads, which end with this. What was played is kept in a file.
    pub fn start(
        &mut self,
        place: Place,
        played: Option<PathBuf>,
        tell: Tell,
    ) -> anyhow::Result<Arc<Covers>> {
        let kept = played.as_deref().map(files::read).transpose();
        let kept = kept.unwrap_or_else(|error| {
            warn!(%error, "what was played is not read");
            None
        });
        self.browsing = Browsing::new(kept.flatten().unwrap_or_default());
        let covers = Arc::new(Covers::open()?);
        let reports = Arc::clone(&tell);
        let player = Player::new(&[], move |report| reports(News::Player(report)))?;
        look_in(place, Arc::clone(&tell))?;
        self.threads = Some(Threads {
            player,
            reader: Worker::new("songs")?,
            covers: Arc::clone(&covers),
            current: Arc::default(),
            played,
            tell,
        });
        Ok(covers)
    }

    pub fn hand(&self) -> Hand {
        self.held.hand()
    }

    /// Whether what plays is seen, and not what there is to play.
    pub fn is_on_player(&self) -> bool {
        self.is_on_player
    }

    /// Changes each time that the records or the rows of the home do.
    pub fn edition(&self) -> i32 {
        self.edition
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
                self.remember();
            }
            News::Player(report) => self.playing.take(report),
            News::Words(track, words) => self.playing.learn(&track, words),
            News::Records(records) => {
                self.is_ready = true;
                if let Some(threads) = &self.threads {
                    // What plays may be gone, and is still seen.
                    let queue = self.playing.queue().songs();
                    threads.covers.know(records.tracks().chain(queue));
                }
                if !records.albums().is_empty() && std::mem::take(&mut self.plays_all) {
                    self.play(Queue::new(records.all(), 0));
                }
                self.browsing.renew(*records);
                self.edition += 1;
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
                (Act::Press(Button::Action), None) if !self.is_on_player => {
                    if self.playing.song().is_some() {
                        self.is_on_player = true;
                    } else {
                        self.nudges.push(None);
                    }
                }
                (Act::Press(button), None) if self.is_on_player => self.playing.press(button),
                (Act::Repeat(repeat), None) if self.is_on_player => self.playing.repeat(repeat),
                (Act::Press(button), None) => self.browsing.press(button),
                (Act::Repeat(repeat), None) => self.browsing.press(repeat.button),
            }
            for sign in self.playing.take_signs() {
                match sign {
                    Sign::Nudge(direction) => self.nudges.push(direction),
                    Sign::Leave => self.is_on_player = false,
                }
            }
            for sign in self.browsing.take_signs() {
                match sign {
                    Sign::Nudge(direction) => self.nudges.push(direction),
                    Sign::Leave if self.playing.is_playing() => self.quits = Some(false),
                    Sign::Leave => self.has_left = true,
                }
            }
            if let Some(queue) = self.browsing.take_chosen() {
                self.play(queue);
            }
        }
        self.obey();
    }

    /// Plays all that there is, album after album, as soon as it is read.
    pub fn play_all(&mut self) {
        self.plays_all = true;
    }

    fn play(&mut self, queue: Queue<Track>) {
        self.playing.play(queue);
        self.is_on_player = true;
    }

    fn remember(&mut self) {
        let Some(song) = self.playing.song() else {
            return;
        };
        self.browsing.remember(song);
        self.edition += 1;
        if let Some(threads) = &self.threads {
            threads.keep(self.browsing.played().to_vec());
        }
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

    fn keep(&self, songs: Vec<String>) {
        let Some(file) = self.played.clone() else {
            return;
        };
        self.reader.run(move || {
            if let Err(error) = files::keep(&file, &songs) {
                warn!(%error, "what was played is not kept");
            }
        });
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

/// Tells what is there, and again each time that a drive comes or goes. The
/// thread ends with the application.
fn look_in(place: Place, tell: Tell) -> io::Result<()> {
    let show = move |directories: &[PathBuf]| {
        tell(News::Records(Box::new(Records::read(directories))));
    };
    let library = thread::Builder::new().name("library".to_owned());
    match place {
        Place::Directories(directories) => library.spawn(move || show(&directories))?,
        Place::Drives => {
            let mut mounts = Mounts::open()?;
            library.spawn(move || {
                loop {
                    show(&mounts.drives());
                    if let Err(error) = mounts.wait() {
                        error!(%error, "the drives are not followed any more");
                        return;
                    }
                }
            })?
        }
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use hearth_controller::Change;
    use hearth_controller::buttons::Device;

    use super::*;
    use crate::library::{Clue, Song};
    use crate::track::test::track;

    fn press(stage: &mut Stage, button: Button) {
        for change in [Change::Pressed(button), Change::Released(button)] {
            stage.hear(Heard::Button(Device::Keyboard, change));
        }
    }

    /// On the page of an album of two songs, the first of which plays.
    fn playing() -> Stage {
        let songs = ["a", "b"].map(|id| {
            track(Song {
                id: id.to_owned(),
                title: id.to_owned(),
                album: Some("Tides".to_owned()),
                ..Song::default()
            })
        });
        let clue = Clue::Song("a".to_owned());
        let mut stage = Stage::default();
        let records = Records::new(songs.into(), &[clue]);
        stage.learn(News::Records(Box::new(records)));
        press(&mut stage, Button::Confirm);
        assert!(!stage.is_on_player());
        press(&mut stage, Button::Confirm);
        stage.learn(News::Player(Report::Started(1)));
        stage
    }

    #[test]
    fn the_listener_goes_from_what_plays_to_the_album_and_back() {
        let mut stage = playing();
        assert!(stage.is_on_player());
        assert_eq!(stage.browsing.played(), ["a"]);
        press(&mut stage, Button::Back);
        assert!(!stage.is_on_player());
        assert!(stage.browsing.leaf().is_some());
        press(&mut stage, Button::Action);
        assert!(stage.is_on_player());
        assert_eq!(stage.take_nudges(), []);
        let mut stage = Stage::default();
        press(&mut stage, Button::Action);
        assert_eq!(stage.take_nudges(), [None]);
    }

    #[test]
    fn all_plays_once_there_is_something_to_play() {
        let mut stage = Stage::default();
        stage.play_all();
        stage.learn(News::Records(Box::default()));
        assert!(!stage.is_on_player());
        let song = track(Song::default());
        let records = Records::new(vec![song], &[]);
        stage.learn(News::Records(Box::new(records)));
        assert!(stage.is_on_player());
    }

    #[test]
    fn the_listener_is_asked_before_the_music_stops() {
        let mut stage = playing();
        for _ in 0..4 {
            press(&mut stage, Button::Back);
        }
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
