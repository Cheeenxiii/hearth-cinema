//! What a server has not been told yet of where its users are, because it was
//! away.
//!
//! Somebody may have gone on elsewhere in the meantime. The clocks of two
//! devices do not tell who was last, so none is read: the server is only told of
//! a place while it still has one that this one comes after. Those are known by
//! their marks, which the applications make from what their servers say.

use std::collections::HashMap;
use std::io;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::notes::Notes;

/// A place that a server is owed.
#[derive(Debug, Clone, PartialEq)]
pub struct Debt<P, M> {
    pub place: P,
    /// The marks of the places that it comes after; none when they are not known.
    pub since: Vec<M>,
}

impl<P, M: PartialEq> Debt<P, M> {
    /// Whether nobody went on elsewhere, for a server that has a place with this
    /// mark now, or none.
    pub fn is_last(&self, mark: Option<&M>) -> bool {
        mark.is_none_or(|mark| self.since.contains(mark))
    }
}

/// What is written of a thing that the user has a place in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Known<P, M> {
    /// `None` once the server knows it.
    #[serde(flatten)]
    place: Option<P>,
    #[serde(default = "Vec::new")]
    since: Vec<M>,
}

/// When something was done, among what this run of the application does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Turn(u64);

/// The debts by the names of what they are about.
pub struct Owed<P, M> {
    known: Notes<Known<P, M>>,
    turn: Turn,
    /// Of the last place of each that was noted or told.
    turns: HashMap<String, Turn>,
}

impl<P, M> Owed<P, M>
where
    P: Clone + PartialEq + Serialize + DeserializeOwned,
    M: Clone + PartialEq + Serialize + DeserializeOwned,
{
    pub fn new(known: Notes<Known<P, M>>) -> Self {
        Self {
            known,
            turn: Turn::default(),
            turns: HashMap::new(),
        }
    }

    /// For the place that the user is at now.
    pub fn turn(&mut self) -> Turn {
        self.turn.0 += 1;
        self.turn
    }

    pub fn of(&self, name: &str) -> Option<Debt<P, M>> {
        let Known { place, since } = self.known.of(name)?;
        place.map(|place| Debt { place, since })
    }

    /// Whether nobody went on elsewhere, for a server that has a place with this
    /// mark now, or none. `seen` is as in [`Self::note`].
    pub fn is_last(&self, name: &str, seen: Option<&M>, mark: Option<&M>) -> bool {
        let Some(mark) = mark else {
            return true;
        };
        match self.known.of(name) {
            Some(known) if known.since.contains(mark) => true,
            Some(known) if known.place.is_some() => false,
            _ => seen == Some(mark),
        }
    }

    /// The names of all that is owed.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        let owed = self.known.iter().filter(|(_, known)| known.place.is_some());
        owed.map(|(name, _)| name)
    }

    /// Remembers a place on the disk, unless a later one is known. `seen` is the
    /// mark of the place that the user went on from, as the server gave it.
    pub fn note(&mut self, name: &str, place: P, seen: Option<M>, turn: Turn) -> io::Result<()> {
        if !self.is_later(name, turn) {
            return Ok(());
        }
        let (is_owed, mut since) = match self.known.of(name) {
            Some(known) => (known.place.is_some(), known.since),
            None => (false, Vec::new()),
        };
        // One that is already owed does not come after what was seen since.
        since.extend(seen.filter(|seen| !is_owed && !since.contains(seen)));
        let place = Some(place);
        self.known.keep(name, Known { place, since })
    }

    /// The server may have taken this place, but its answer was lost.
    pub fn suspect(&mut self, name: &str, mark: M) -> io::Result<()> {
        match self.known.of(name) {
            Some(mut known) if !known.since.contains(&mark) => {
                known.since.push(mark);
                self.known.keep(name, known)
            }
            _ => Ok(()),
        }
    }

    /// The server knows of the place of this turn, and gives this mark; the user
    /// may be at another one since.
    pub fn settle(&mut self, name: &str, turn: Turn, mark: Option<M>) -> io::Result<()> {
        let place = self.known.of(name).and_then(|known| known.place);
        let left = place.filter(|_| !self.is_later(name, turn));
        self.keep(name, left, mark)
    }

    /// The server gives this mark after what it was told, which was no place.
    pub fn hear(&mut self, name: &str, mark: Option<M>) -> io::Result<()> {
        let place = self.known.of(name).and_then(|known| known.place);
        self.keep(name, place, mark)
    }

    /// The server knows of this place, and gives this mark.
    pub fn pay(&mut self, name: &str, told: &P, mark: Option<M>) -> io::Result<()> {
        let Some(Known { place, .. }) = self.known.of(name) else {
            return Ok(());
        };
        self.keep(name, place.filter(|place| place != told), mark)
    }

    /// The user has seen the place of the server, whose mark is `seen`, and wants
    /// this one; or that of the server, and nothing is owed any more.
    pub fn choose(&mut self, name: &str, place: Option<P>, seen: Option<M>) -> io::Result<()> {
        let turn = self.turn();
        self.turns.insert(name.to_owned(), turn);
        let known = self.known.of(name);
        let is_last = |known: &Known<P, M>| {
            known.place.is_none() || seen.as_ref().is_none_or(|seen| known.since.contains(seen))
        };
        // Without another place to choose from, the one before still counts: what
        // was seen may be older than what the server was told since.
        let mut since = known
            .filter(is_last)
            .map_or(Vec::new(), |known| known.since);
        since.extend(seen.filter(|seen| !since.contains(seen)));
        self.known.keep(name, Known { place, since })
    }

    /// Forgets those of these names of which nothing is owed.
    pub fn forget_paid(&mut self, is_over: impl Fn(&str) -> bool) -> io::Result<()> {
        self.known
            .forget_where(|name, known| known.place.is_none() && is_over(name))
    }

    /// Forgets all the names that start like this.
    pub fn forget_all(&mut self, start: &str) -> io::Result<()> {
        self.known.forget_all(start)
    }

    fn keep(&mut self, name: &str, place: Option<P>, mark: Option<M>) -> io::Result<()> {
        if place.is_none() && mark.is_none() {
            return match self.known.of(name) {
                Some(_) => self.known.forget(name),
                None => Ok(()),
            };
        }
        let since = mark.into_iter().collect();
        self.known.keep(name, Known { place, since })
    }

    fn is_later(&mut self, name: &str, turn: Turn) -> bool {
        let last = self.turns.entry(name.to_owned()).or_default();
        if turn < *last {
            return false;
        }
        *last = turn;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
    struct Page {
        page: u32,
    }

    fn owed(directory: &tempfile::TempDir) -> io::Result<Owed<Page, u32>> {
        let known = Notes::open(directory.path().join("owed.json"))?;
        Ok(Owed::new(known))
    }

    fn is_last(owed: &Owed<Page, u32>, mark: u32) -> Option<bool> {
        owed.of("book").map(|debt| debt.is_last(Some(&mark)))
    }

    #[test]
    fn a_place_comes_after_what_the_server_was_told_before() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let mut owed = owed(&directory)?;
        let first = owed.turn();
        owed.note("book", Page { page: 1 }, Some(10), first)?;
        let second = owed.turn();
        owed.note("book", Page { page: 2 }, Some(10), second)?;
        owed.settle("book", first, Some(11))?;
        assert_eq!(is_last(&owed, 11), Some(true));
        assert_eq!(is_last(&owed, 12), Some(false));
        owed.settle("book", second, Some(12))?;
        assert_eq!(owed.of("book"), None);
        assert_eq!(owed.names().count(), 0);

        // The next run too, although the user saw an older mark.
        let mut owed = self::owed(&directory)?;
        let third = owed.turn();
        assert!(owed.is_last("book", Some(&10), Some(&12)));
        assert!(owed.is_last("book", Some(&10), Some(&10)));
        assert!(!owed.is_last("book", Some(&10), Some(&13)));
        owed.note("book", Page { page: 3 }, Some(10), third)?;
        assert_eq!(is_last(&owed, 12), Some(true));
        Ok(())
    }

    #[test]
    fn a_place_whose_answer_was_lost_is_not_that_of_someone_else() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let mut owed = owed(&directory)?;
        for (page, mark) in [(1, 11), (2, 12)] {
            let turn = owed.turn();
            owed.note("book", Page { page }, Some(10), turn)?;
            owed.suspect("book", mark)?;
        }
        assert!([10, 11, 12].map(|mark| is_last(&owed, mark)) == [Some(true); 3]);
        assert_eq!(is_last(&owed, 13), Some(false));
        Ok(())
    }

    #[test]
    fn a_choice_comes_after_what_the_user_saw_and_nothing_else() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let mut owed = owed(&directory)?;
        let turn = owed.turn();
        owed.note("book", Page { page: 1 }, Some(10), turn)?;
        // What was seen later does not make it the last.
        let turn = owed.turn();
        owed.note("book", Page { page: 2 }, Some(20), turn)?;
        assert_eq!(is_last(&owed, 20), Some(false));
        owed.choose("book", Some(Page { page: 2 }), Some(20))?;
        assert_eq!(is_last(&owed, 20), Some(true));
        assert_eq!(is_last(&owed, 10), Some(false));
        // A late answer about the place before changes nothing of it.
        owed.settle("book", turn, Some(20))?;
        assert_eq!(owed.of("book").map(|debt| debt.place.page), Some(2));
        owed.choose("book", None, Some(20))?;
        assert_eq!(owed.of("book"), None);
        Ok(())
    }

    #[test]
    fn a_choice_that_is_changed_at_once_comes_after_the_first() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let mut owed = owed(&directory)?;
        for page in [1, 2] {
            // The user still sees what the server gave before the first one.
            owed.choose("book", Some(Page { page }), Some(10))?;
            assert_eq!(is_last(&owed, if page == 1 { 10 } else { 11 }), Some(true));
            owed.pay("book", &Page { page }, Some(11))?;
        }
        Ok(())
    }

    #[test]
    fn what_was_owed_without_a_mark_is_not_known_to_be_the_last() -> Result<(), serde_json::Error> {
        let known: Known<Page, u32> = serde_json::from_str(r#"{"page":4}"#)?;
        assert_eq!(known.place, Some(Page { page: 4 }));
        assert!(known.since.is_empty());
        Ok(())
    }
}
