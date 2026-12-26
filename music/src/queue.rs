//! The songs that play one after the other, and the order they play in.

use rand::seq::SliceRandom;
use rand::{Rng, RngExt};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

/// Always has a current song, unless it is empty.
#[derive(Debug, Clone)]
pub struct Queue<T> {
    /// As they were chosen.
    songs: Vec<T>,
    /// As they play: indices in `songs`.
    order: Vec<usize>,
    /// The current one, in `order`.
    at: usize,
    is_shuffled: bool,
    pub repeat: Repeat,
}

impl<T> Default for Queue<T> {
    fn default() -> Self {
        Self::new(Vec::new(), 0)
    }
}

impl<T> Queue<T> {
    /// Starts at the song of index `first`.
    pub fn new(songs: Vec<T>, first: usize) -> Self {
        Self {
            order: (0..songs.len()).collect(),
            at: first.min(songs.len().saturating_sub(1)),
            songs,
            is_shuffled: false,
            repeat: Repeat::Off,
        }
    }

    /// Starts at any of the songs, and mixes them all.
    pub fn mixed(songs: Vec<T>, rng: &mut impl Rng) -> Self {
        let first = rng.random_range(0..songs.len().max(1));
        let mut queue = Self::new(songs, first);
        queue.shuffle(true, rng);
        queue
    }

    pub fn current(&self) -> Option<&T> {
        self.order.get(self.at).map(|&song| &self.songs[song])
    }

    /// All of them, as they were chosen.
    pub fn songs(&self) -> &[T] {
        &self.songs
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// How many songs come before the current one.
    pub fn place(&self) -> usize {
        self.at
    }

    /// The songs after the current one, in the order they play.
    pub fn upcoming(&self) -> impl ExactSizeIterator<Item = &T> {
        let after = self.order.iter().skip(self.at + 1);
        after.map(|&song| &self.songs[song])
    }

    /// One of the [upcoming](Self::upcoming) songs.
    pub fn upcoming_at(&self, upcoming: usize) -> Option<&T> {
        let place = self.at.checked_add(1)?.checked_add(upcoming)?;
        self.order.get(place).map(|&song| &self.songs[song])
    }

    pub fn is_shuffled(&self) -> bool {
        self.is_shuffled
    }

    /// What plays once the current song ends.
    pub fn after(&self) -> Option<&T> {
        let next = match self.repeat {
            Repeat::One => Some(self.at),
            _ => self.next_place(),
        };
        next.and_then(|place| self.order.get(place))
            .map(|&song| &self.songs[song])
    }

    /// Goes on to what plays after the current song. False when nothing does.
    pub fn finish(&mut self) -> bool {
        self.repeat == Repeat::One || self.skip()
    }

    /// Goes to the next song, as the listener asked. False when there is none.
    pub fn skip(&mut self) -> bool {
        self.go_to(self.next_place())
    }

    /// False when there is none.
    pub fn go_back(&mut self) -> bool {
        let last = self.order.len().checked_sub(1);
        let wrapped = last.filter(|_| self.repeat == Repeat::All);
        self.go_to(self.at.checked_sub(1).or(wrapped))
    }

    /// Goes to one of the [upcoming](Self::upcoming) songs.
    pub fn jump(&mut self, upcoming: usize) -> bool {
        let place = self.at + 1 + upcoming;
        self.go_to((place < self.order.len()).then_some(place))
    }

    /// Goes to a [place](Self::place) where it was before.
    pub fn come_back(&mut self, place: usize) {
        self.go_to((place < self.order.len()).then_some(place));
    }

    /// Mixes all the songs but the current one, which becomes the first; or puts
    /// them back as they were chosen.
    pub fn shuffle(&mut self, is_shuffled: bool, rng: &mut impl Rng) {
        self.is_shuffled = is_shuffled;
        let Some(&current) = self.order.get(self.at) else {
            return;
        };
        if is_shuffled {
            self.order.swap(0, self.at);
            self.at = 0;
            self.order[1..].shuffle(rng);
        } else {
            self.order.sort_unstable();
            self.at = current;
        }
    }

    /// Plays these songs right after the current one.
    pub fn insert_next(&mut self, songs: Vec<T>) {
        let index = self.order.get(self.at).map_or(0, |&current| current + 1);
        for other in &mut self.order {
            if *other >= index {
                *other += songs.len();
            }
        }
        let place = (self.at + 1).min(self.order.len());
        self.order.splice(place..place, index..index + songs.len());
        self.songs.splice(index..index, songs);
    }

    /// Plays these songs after all the others.
    pub fn extend(&mut self, songs: Vec<T>) {
        let count = self.songs.len();
        self.order.extend(count..count + songs.len());
        self.songs.extend(songs);
    }

    /// Takes out one of the [upcoming](Self::upcoming) songs.
    pub fn remove(&mut self, upcoming: usize) -> Option<T> {
        let place = self.at + 1 + upcoming;
        if place >= self.order.len() {
            return None;
        }
        let index = self.order.remove(place);
        for other in &mut self.order {
            if *other > index {
                *other -= 1;
            }
        }
        Some(self.songs.remove(index))
    }

    fn next_place(&self) -> Option<usize> {
        let next = self.at + 1;
        if next < self.order.len() {
            Some(next)
        } else {
            (self.repeat == Repeat::All && !self.order.is_empty()).then_some(0)
        }
    }

    fn go_to(&mut self, place: Option<usize>) -> bool {
        if let Some(place) = place {
            self.at = place;
        }
        place.is_some()
    }
}

#[cfg(test)]
mod tests {
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    use super::*;

    fn upcoming(queue: &Queue<u32>) -> Vec<u32> {
        queue.upcoming().copied().collect()
    }

    #[test]
    fn an_empty_queue_has_nothing_to_play() {
        let mut queue = Queue::<u32> {
            repeat: Repeat::All,
            ..Queue::default()
        };
        queue.shuffle(true, &mut StdRng::seed_from_u64(1));
        assert!(!queue.skip() && !queue.go_back() && !queue.jump(0));
        assert_eq!((queue.current(), queue.after()), (None, None));
        queue.insert_next(vec![1]);
        queue.extend(vec![2]);
        assert_eq!((queue.current(), upcoming(&queue)), (Some(&1), vec![2]));
    }

    #[test]
    fn it_ends_after_the_last_song_unless_it_repeats() {
        let mut queue = Queue::new(vec![1, 2], 1);
        assert_eq!(queue.after(), None);
        assert!(!queue.finish());
        assert_eq!(queue.current(), Some(&2));
        queue.repeat = Repeat::All;
        assert_eq!(queue.after(), Some(&1));
        assert!(queue.finish() && queue.go_back());
        assert_eq!(queue.current(), Some(&2));
    }

    #[test]
    fn a_repeated_song_is_left_only_when_the_listener_asks() {
        let mut queue = Queue::new(vec![1, 2], 0);
        queue.repeat = Repeat::One;
        assert_eq!(queue.after(), Some(&1));
        assert!(queue.finish());
        assert_eq!(queue.current(), Some(&1));
        assert!(queue.skip());
        assert_eq!(queue.current(), Some(&2));
    }

    #[test]
    fn shuffling_keeps_the_current_song_and_every_other_once() {
        let mut queue = Queue::new((0..50).collect(), 20);
        queue.shuffle(true, &mut StdRng::seed_from_u64(1));
        assert_eq!(queue.current(), Some(&20));
        let mut others = upcoming(&queue);
        assert!(!others.is_sorted());
        others.sort_unstable();
        assert_eq!(others, (0..50).filter(|&it| it != 20).collect::<Vec<_>>());
        assert!(queue.jump(3));
        let current = queue.current().copied();
        queue.shuffle(false, &mut StdRng::seed_from_u64(1));
        assert_eq!(queue.current().copied(), current);
        let first = current.unwrap_or_default() + 1;
        assert_eq!(upcoming(&queue), (first..50).collect::<Vec<_>>());
    }

    #[test]
    fn songs_added_to_a_shuffled_queue_find_their_place_in_both_orders() {
        let mut queue = Queue::new(vec![1, 2, 3, 4], 1);
        queue.shuffle(true, &mut StdRng::seed_from_u64(3));
        queue.insert_next(vec![9, 8]);
        assert_eq!(upcoming(&queue)[..2], [9, 8]);
        assert_eq!(queue.remove(1), Some(8));
        assert_eq!(queue.remove(9), None);
        queue.shuffle(false, &mut StdRng::seed_from_u64(3));
        assert_eq!((queue.current(), upcoming(&queue)[0]), (Some(&2), 9));
    }
}
