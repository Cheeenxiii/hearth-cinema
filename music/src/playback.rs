//! What the listener does with the songs that play, and what it asks of the
//! player. It opens each song before the one that plays ends, so that nothing is
//! heard between the two.

use rand::Rng;

use crate::player::Report;
use crate::queue::{Queue, Repeat};

/// Past this much, in seconds, a song was heard: going back starts it again.
const STARTED: f64 = 3.0;
/// After this many songs in a row that do not play, the drive or the server is
/// gone.
const MOST_FAILURES: u32 = 5;

/// Tells apart the songs given to the player, even the same one twice. It only
/// grows.
pub type Ticket = u64;

/// What the player has to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Order<T> {
    /// Leaves what plays for this song.
    Open(T, Ticket),
    /// Goes on with this song when the current one ends, or with nothing.
    FollowWith(Option<(T, Ticket)>),
    Play,
    Pause,
    /// Goes to this place in the song, in seconds.
    Seek(f64),
    Stop,
}

pub struct Playback<T> {
    queue: Queue<T>,
    /// The last one given.
    ticket: Ticket,
    /// That of the current song.
    current: Ticket,
    /// That of the song the player goes on with.
    following: Option<Ticket>,
    is_paused: bool,
    /// The last song has ended.
    has_ended: bool,
    /// In seconds.
    position: f64,
    /// The player has told where the song is: before, it cannot go anywhere else
    /// in it.
    is_open: bool,
    /// Where to go once it is open, in seconds.
    awaited: Option<f64>,
    failures: u32,
    /// Where the listener was when the songs began to fail: the place in the queue, and
    /// in the song, in seconds.
    lost: Option<(usize, f64)>,
    /// Where the song goes on from after it was cut, in seconds.
    resumed: Option<f64>,
}

impl<T> Default for Playback<T> {
    fn default() -> Self {
        Self {
            queue: Queue::default(),
            ticket: 0,
            current: 0,
            following: None,
            is_paused: false,
            has_ended: true,
            position: 0.0,
            is_open: false,
            awaited: None,
            failures: 0,
            lost: None,
            resumed: None,
        }
    }
}

impl<T: Clone> Playback<T> {
    pub fn queue(&self) -> &Queue<T> {
        &self.queue
    }

    pub fn is_playing(&self) -> bool {
        !self.is_paused && !self.has_ended
    }

    /// Whether there is nothing left to play.
    pub fn has_ended(&self) -> bool {
        self.has_ended
    }

    /// In seconds.
    pub fn position(&self) -> f64 {
        self.position
    }

    /// Plays these songs in place of the others, in the order they have.
    pub fn play(&mut self, queue: Queue<T>) -> Vec<Order<T>> {
        let repeat = self.queue.repeat;
        self.queue = queue;
        self.queue.repeat = repeat;
        self.start()
    }

    pub fn toggle(&mut self) -> Vec<Order<T>> {
        if self.has_ended {
            let position = self.position;
            let orders = self.start();
            if position > 0.0 && !self.has_ended {
                self.position = position;
                self.awaited = Some(position);
                self.resumed = Some(position);
            }
            return orders;
        }
        self.is_paused = !self.is_paused;
        vec![if self.is_paused {
            Order::Pause
        } else {
            Order::Play
        }]
    }

    pub fn skip(&mut self) -> Vec<Order<T>> {
        self.move_to(Queue::skip)
    }

    pub fn go_back(&mut self) -> Vec<Order<T>> {
        let is_started = self.position > STARTED && !self.has_ended;
        if is_started || !self.queue.go_back() {
            return self.restart();
        }
        self.start()
    }

    /// Goes to a place in the song, in seconds.
    pub fn seek(&mut self, position: f64) -> Vec<Order<T>> {
        if self.has_ended {
            return Vec::new();
        }
        self.position = position;
        self.resumed = None;
        if self.is_open {
            vec![Order::Seek(position)]
        } else {
            self.awaited = Some(position);
            Vec::new()
        }
    }

    /// Goes to one of the upcoming songs.
    pub fn jump(&mut self, upcoming: usize) -> Vec<Order<T>> {
        self.move_to(|queue| queue.jump(upcoming))
    }

    pub fn repeat(&mut self, repeat: Repeat) -> Vec<Order<T>> {
        self.change(|queue| queue.repeat = repeat)
    }

    pub fn shuffle(&mut self, is_shuffled: bool, rng: &mut impl Rng) -> Vec<Order<T>> {
        self.change(|queue| queue.shuffle(is_shuffled, rng))
    }

    /// Plays these songs after the current one, or now if nothing plays.
    pub fn insert_next(&mut self, songs: Vec<T>) -> Vec<Order<T>> {
        if self.has_ended {
            return self.play(Queue::new(songs, 0));
        }
        self.change(|queue| queue.insert_next(songs))
    }

    /// Plays these songs after all the others, or now if nothing plays.
    pub fn extend(&mut self, songs: Vec<T>) -> Vec<Order<T>> {
        if self.has_ended {
            return self.play(Queue::new(songs, 0));
        }
        self.change(|queue| queue.extend(songs))
    }

    /// The next song is not where it was.
    pub fn find_next_again(&mut self) -> Vec<Order<T>> {
        self.change(|_| {})
    }

    /// Takes out one of the upcoming songs.
    pub fn remove(&mut self, upcoming: usize) -> Vec<Order<T>> {
        self.change(|queue| {
            queue.remove(upcoming);
        })
    }

    pub fn take(&mut self, report: Report) -> Vec<Order<T>> {
        match report {
            Report::Started(ticket) if self.following == Some(ticket) => {
                self.queue.finish();
                self.current = ticket;
                self.arrive();
                vec![self.follow()]
            }
            // What was to follow has changed just as the song ended.
            Report::Started(ticket) if ticket > self.current && !self.has_ended => self.go_on(),
            Report::Started(_) => Vec::new(),
            Report::Reached(ticket, position) => {
                if ticket != self.current {
                    return Vec::new();
                }
                self.failures = 0;
                self.lost = None;
                self.is_open = true;
                let awaited = self.awaited.take();
                self.position = awaited.unwrap_or(position);
                awaited.map(Order::Seek).into_iter().collect()
            }
            Report::Failed(ticket) => {
                if ticket != self.current {
                    return Vec::new();
                }
                self.failures += 1;
                // A song that ends again where it went on from has no more to play.
                let is_whole = self.is_open
                    && self
                        .resumed
                        .is_some_and(|resumed| self.position < resumed + STARTED);
                let position = if is_whole { 0.0 } else { self.position };
                self.lost.get_or_insert((self.queue.place(), position));
                if self.failures < MOST_FAILURES {
                    return Vec::new();
                }
                self.end();
                vec![Order::Stop]
            }
            // The song ended before the player was told what follows.
            Report::Ended(ticket) if ticket == self.current && self.following.is_some() => {
                self.go_on()
            }
            Report::Ended(ticket) => {
                if ticket == self.current && !self.has_ended {
                    self.end();
                }
                Vec::new()
            }
        }
    }

    /// Stays on the song that is left when there is no other.
    fn move_to(&mut self, go: impl FnOnce(&mut Queue<T>) -> bool) -> Vec<Order<T>> {
        if !go(&mut self.queue) {
            return Vec::new();
        }
        self.start()
    }

    fn restart(&mut self) -> Vec<Order<T>> {
        if self.has_ended {
            return self.start();
        }
        self.seek(0.0)
    }

    fn change(&mut self, change: impl FnOnce(&mut Queue<T>)) -> Vec<Order<T>> {
        change(&mut self.queue);
        self.lost = None;
        if self.has_ended {
            return Vec::new();
        }
        vec![self.follow()]
    }

    /// Plays the current song, as the listener asked.
    fn start(&mut self) -> Vec<Order<T>> {
        self.failures = 0;
        self.lost = None;
        self.is_paused = false;
        self.open()
    }

    /// Opens what plays after the current song.
    fn go_on(&mut self) -> Vec<Order<T>> {
        if self.queue.finish() {
            self.open()
        } else {
            self.end();
            vec![Order::Stop]
        }
    }

    /// Opens the current song, and leaves the music paused if it is.
    fn open(&mut self) -> Vec<Order<T>> {
        let Some(song) = self.queue.current().cloned() else {
            self.end();
            return vec![Order::Stop];
        };
        self.current = self.next_ticket();
        self.arrive();
        self.has_ended = false;
        let heard = if self.is_paused {
            Order::Pause
        } else {
            Order::Play
        };
        vec![Order::Open(song, self.current), heard, self.follow()]
    }

    /// Forgets the place in the song before.
    fn arrive(&mut self) {
        self.position = 0.0;
        self.is_open = false;
        self.awaited = None;
        self.resumed = None;
    }

    fn follow(&mut self) -> Order<T> {
        let next = self.queue.after().cloned();
        let next = next.map(|song| (song, self.next_ticket()));
        self.following = next.as_ref().map(|&(_, ticket)| ticket);
        Order::FollowWith(next)
    }

    /// Whether this ticket is that of the current song.
    pub fn is_at(&self, ticket: Ticket) -> bool {
        ticket == self.current
    }

    /// Nothing plays any more. The listener is back where the songs began to fail, to
    /// go on from there once the drive or the server is back.
    fn end(&mut self) {
        self.has_ended = true;
        self.following = None;
        self.arrive();
        if let Some((place, position)) = self.lost.take() {
            self.queue.come_back(place);
            self.position = position;
        }
    }

    fn next_ticket(&mut self) -> Ticket {
        self.ticket += 1;
        self.ticket
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(songs: &[u32]) -> Playback<u32> {
        let mut playback = Playback::default();
        let orders = playback.play(Queue::new(songs.to_vec(), 0));
        assert!(matches!(orders[0], Order::Open(_, 1)));
        playback.take(Report::Started(1));
        playback
    }

    fn current(playback: &Playback<u32>) -> Option<u32> {
        playback.queue().current().copied()
    }

    #[test]
    fn each_song_is_followed_by_the_next_before_it_ends() {
        let mut playback = Playback::default();
        let orders = playback.play(Queue::new(vec![10, 20], 0));
        let follow = Order::FollowWith(Some((20, 2)));
        assert_eq!(orders, [Order::Open(10, 1), Order::Play, follow]);
        assert_eq!(playback.take(Report::Started(1)), []);
        playback.take(Report::Reached(1, 9.0));
        let orders = playback.take(Report::Started(2));
        assert_eq!(orders, [Order::FollowWith(None)]);
        assert_eq!((current(&playback), playback.position()), (Some(20), 0.0));
        playback.take(Report::Ended(2));
        assert!(!playback.is_playing());
        let orders = playback.toggle();
        assert_eq!(orders[0], Order::Open(20, 3));
    }

    #[test]
    fn a_queue_changed_as_the_song_ends_is_obeyed() {
        let mut playback = playing(&[10, 20]);
        let orders = playback.insert_next(vec![15]);
        assert_eq!(orders, [Order::FollowWith(Some((15, 3)))]);
        // The player had already gone on.
        let orders = playback.take(Report::Started(2));
        assert_eq!(orders[0], Order::Open(15, 4));
        assert_eq!(current(&playback), Some(15));
    }

    #[test]
    fn songs_that_are_added_play_at_once_when_nothing_does() {
        for add in [Playback::insert_next, Playback::extend] {
            let mut playback = playing(&[10]);
            playback.take(Report::Ended(1));
            let orders = add(&mut playback, vec![20, 30]);
            assert_eq!(orders[0], Order::Open(20, 2));
            assert_eq!(playback.queue().songs(), [20, 30]);
            add(&mut playback, vec![40]);
            assert_eq!(playback.queue().len(), 3);
        }
    }

    #[test]
    fn a_song_that_ends_before_the_next_is_given_still_leads_to_it() {
        let mut playback = playing(&[10]);
        playback.toggle();
        playback.extend(vec![20]);
        let orders = playback.take(Report::Ended(1));
        let expected = [Order::Open(20, 3), Order::Pause, Order::FollowWith(None)];
        assert_eq!(orders, expected);
    }

    #[test]
    fn what_was_said_of_a_song_already_left_changes_nothing() {
        let mut playback = playing(&[10, 20, 30]);
        playback.skip();
        playback.skip();
        for report in [
            Report::Started(3),
            Report::Reached(3, 50.0),
            Report::Failed(3),
            Report::Ended(3),
        ] {
            assert_eq!(playback.take(report), []);
        }
        assert_eq!((current(&playback), playback.position()), (Some(30), 0.0));
        assert!(playback.is_playing());
        assert_eq!(playback.skip(), []);
    }

    #[test]
    fn going_back_starts_a_song_again_unless_it_has_just_started() {
        let mut playback = playing(&[10, 20]);
        playback.take(Report::Started(2));
        playback.take(Report::Reached(2, 30.0));
        assert_eq!(playback.go_back(), [Order::Seek(0.0)]);
        playback.take(Report::Reached(2, 1.0));
        assert!(matches!(playback.go_back()[0], Order::Open(10, _)));
        assert_eq!(playback.go_back(), []);
        assert_eq!(current(&playback), Some(10));
    }

    #[test]
    fn a_song_goes_to_a_place_chosen_before_it_is_open() {
        let mut playback = playing(&[10, 20]);
        assert_eq!(playback.seek(30.0), []);
        assert_eq!(playback.position(), 30.0);
        assert_eq!(playback.take(Report::Reached(1, 0.0)), [Order::Seek(30.0)]);
        assert_eq!(playback.position(), 30.0);
        assert_eq!(playback.seek(40.0), [Order::Seek(40.0)]);
        // Another song does not go there.
        let mut playback = playing(&[10, 20]);
        playback.seek(30.0);
        playback.skip();
        let ticket = playback.current;
        assert_eq!(playback.take(Report::Reached(ticket, 0.0)), []);
        assert_eq!(playback.position(), 0.0);
    }

    #[test]
    fn a_drive_that_is_gone_ends_the_music_even_when_it_repeats() {
        let mut playback = playing(&[10, 20]);
        playback.repeat(Repeat::All);
        let mut ticket = 1;
        for _ in 1..MOST_FAILURES {
            assert_eq!(playback.take(Report::Failed(ticket)), []);
            ticket = playback.following.unwrap_or_default();
            playback.take(Report::Started(ticket));
        }
        assert_eq!(playback.take(Report::Failed(ticket)), [Order::Stop]);
        // The player had already gone on.
        assert_eq!(playback.take(Report::Started(ticket + 1)), []);
        assert!(!playback.is_playing());
    }

    #[test]
    fn a_server_that_goes_away_leaves_the_listener_where_they_were() {
        let mut playback = playing(&[10, 20, 30, 40, 50, 60]);
        playback.take(Report::Reached(1, 80.0));
        let mut ticket = 1;
        for _ in 1..MOST_FAILURES {
            playback.take(Report::Failed(ticket));
            ticket = playback.following.unwrap_or_default();
            playback.take(Report::Started(ticket));
        }
        assert_eq!(playback.take(Report::Failed(ticket)), [Order::Stop]);
        playback.take(Report::Ended(ticket));
        assert_eq!((current(&playback), playback.position()), (Some(10), 80.0));
        assert!(!playback.is_playing());
        let orders = playback.toggle();
        assert!(matches!(orders[0], Order::Open(10, _)));
        let ticket = playback.current;
        let orders = playback.take(Report::Reached(ticket, 0.0));
        assert_eq!(orders, [Order::Seek(80.0)]);
    }

    #[test]
    fn a_song_that_fails_among_others_is_left_behind() {
        let mut playback = playing(&[10, 20]);
        playback.take(Report::Reached(1, 80.0));
        playback.take(Report::Failed(1));
        playback.take(Report::Started(2));
        playback.take(Report::Reached(2, 1.0));
        playback.take(Report::Ended(2));
        assert_eq!((current(&playback), playback.position()), (Some(20), 0.0));
        // The last one is cut.
        playback.toggle();
        let ticket = playback.current;
        playback.take(Report::Reached(ticket, 50.0));
        playback.take(Report::Failed(ticket));
        playback.take(Report::Ended(ticket));
        assert_eq!((current(&playback), playback.position()), (Some(20), 50.0));
    }

    #[test]
    fn a_song_shorter_than_it_says_plays_again_from_its_start() {
        let mut playback = playing(&[10]);
        playback.take(Report::Reached(1, 59.0));
        playback.take(Report::Failed(1));
        playback.take(Report::Ended(1));
        assert_eq!(playback.position(), 59.0);
        // The server is not back yet.
        playback.toggle();
        let ticket = playback.current;
        playback.take(Report::Failed(ticket));
        playback.take(Report::Ended(ticket));
        assert_eq!(playback.position(), 59.0);
        playback.toggle();
        let ticket = playback.current;
        assert_eq!(
            playback.take(Report::Reached(ticket, 0.0)),
            [Order::Seek(59.0)]
        );
        playback.take(Report::Reached(ticket, 59.6));
        playback.take(Report::Failed(ticket));
        playback.take(Report::Ended(ticket));
        assert_eq!((current(&playback), playback.position()), (Some(10), 0.0));
    }

    #[test]
    fn a_song_that_goes_on_and_is_cut_elsewhere_keeps_its_place() {
        let mut playback = playing(&[10]);
        playback.take(Report::Reached(1, 59.0));
        playback.take(Report::Failed(1));
        playback.take(Report::Ended(1));
        playback.toggle();
        let ticket = playback.current;
        playback.take(Report::Reached(ticket, 0.0));
        playback.seek(10.0);
        playback.take(Report::Reached(ticket, 30.0));
        playback.take(Report::Failed(ticket));
        playback.take(Report::Ended(ticket));
        assert_eq!(playback.position(), 30.0);
    }

    #[test]
    fn a_new_choice_plays_even_when_the_music_was_paused() {
        let mut playback = playing(&[10]);
        assert_eq!(playback.toggle(), [Order::Pause]);
        assert!(
            playback
                .play(Queue::new(vec![20], 0))
                .contains(&Order::Play)
        );
        assert!(playback.is_playing());
        assert_eq!(playback.play(Queue::default()), [Order::Stop]);
    }
}
