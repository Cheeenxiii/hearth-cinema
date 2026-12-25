//! What a server has not been told yet of where its users are, because it was
//! away.
//!
//! Somebody may have gone on elsewhere in the meantime. The clocks of two
//! devices do not tell who was last, so none is read: the server gives a mark
//! with each place, which is another one once the place has changed.

use std::collections::HashMap;
use std::io;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::notes::Notes;

/// A place that a server is owed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Debt<P, M> {
    #[serde(flatten)]
    pub place: P,
    /// The marks that the server gave with the places that this one comes after;
    /// none when it had none, or when they are not known.
    #[serde(default = "Vec::new")]
    pub since: Vec<M>,
    /// The server has another place since: the user is to choose.
    #[serde(default)]
    pub elsewhere: bool,
}

impl<P, M: PartialEq> Debt<P, M> {
    /// Whether nobody went on elsewhere, for a server that gives this mark now.
    pub fn is_last(&self, mark: Option<&M>) -> bool {
        mark.is_none_or(|mark| self.since.contains(mark))
    }
}

/// When something was done, among what this run of the application does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Turn(u64);

/// The debts by the names of what they are about.
pub struct Owed<P, M> {
    debts: Notes<Debt<P, M>>,
    turn: Turn,
    /// Of the last place of each that was noted or told.
    turns: HashMap<String, Turn>,
    /// The marks that the server gave during this run.
    heard: HashMap<String, M>,
}

impl<P, M> Owed<P, M>
where
    P: Clone + PartialEq + Serialize + DeserializeOwned,
    M: Clone + PartialEq + Serialize + DeserializeOwned,
{
    pub fn new(debts: Notes<Debt<P, M>>) -> Self {
        Self {
            debts,
            turn: Turn::default(),
            turns: HashMap::new(),
            heard: HashMap::new(),
        }
    }

    /// For the place that the user is at now.
    pub fn turn(&mut self) -> Turn {
        self.turn.0 += 1;
        self.turn
    }

    pub fn of(&self, name: &str) -> Option<Debt<P, M>> {
        self.debts.of(name)
    }

    /// The names of what can be told, which the user has nothing to choose for.
    pub fn due(&self) -> impl Iterator<Item = &str> {
        let due = self.debts.iter().filter(|(_, debt)| !debt.elsewhere);
        due.map(|(name, _)| name)
    }

    /// Remembers a place on the disk, unless a later one is known. `since` is
    /// the mark that the server gave with the one before.
    pub fn note(&mut self, name: &str, place: P, since: Option<M>, turn: Turn) -> io::Result<()> {
        if !self.is_later(name, turn) {
            return Ok(());
        }
        let heard = self.heard.get(name).cloned();
        let debt = match self.debts.of(name) {
            Some(before) => Debt { place, ..before },
            None => Debt {
                place,
                since: since.into_iter().chain(heard).collect(),
                elsewhere: false,
            },
        };
        self.debts.keep(name, debt)
    }

    /// The server knows of the place of this turn; the user may be at another
    /// one since.
    pub fn settle(&mut self, name: &str, turn: Turn) -> io::Result<()> {
        if self.is_later(name, turn) && self.debts.of(name).is_some() {
            return self.debts.forget(name);
        }
        Ok(())
    }

    /// The server gave this mark after what it was told.
    pub fn hear(&mut self, name: &str, mark: M) -> io::Result<()> {
        self.heard.insert(name.to_owned(), mark.clone());
        // What is owed since comes after it too.
        match self.debts.of(name) {
            Some(mut debt) if !debt.elsewhere && !debt.since.contains(&mark) => {
                debt.since = vec![mark];
                self.debts.keep(name, debt)
            }
            _ => Ok(()),
        }
    }

    /// The server has another place since: it stays, and the user chooses.
    pub fn leave(&mut self, name: &str) -> io::Result<()> {
        match self.debts.of(name) {
            Some(debt) => {
                let elsewhere = true;
                self.debts.keep(name, Debt { elsewhere, ..debt })
            }
            None => Ok(()),
        }
    }

    /// Nothing is owed any more, whatever was noted.
    pub fn forget(&mut self, name: &str) -> io::Result<()> {
        if self.debts.of(name).is_none() {
            return Ok(());
        }
        self.debts.forget(name)
    }

    /// Nothing is owed any more for the names that start like this, nor known.
    pub fn forget_all(&mut self, start: &str) -> io::Result<()> {
        self.heard.retain(|name, _| !name.starts_with(start));
        self.debts.forget_all(start)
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

    fn owed() -> io::Result<(tempfile::TempDir, Owed<Page, u32>)> {
        let directory = tempfile::tempdir()?;
        let debts = Notes::open(directory.path().join("owed.json"))?;
        Ok((directory, Owed::new(debts)))
    }

    #[test]
    fn a_place_left_while_the_server_is_told_comes_after_what_it_hears() -> io::Result<()> {
        let (_directory, mut owed) = owed()?;
        let first = owed.turn();
        owed.note("book", Page { page: 1 }, Some(10), first)?;
        let second = owed.turn();
        owed.note("book", Page { page: 2 }, Some(10), second)?;
        owed.hear("book", 11)?;
        let debt = owed.of("book");
        assert!(debt.as_ref().is_some_and(|debt| debt.is_last(Some(&11))));
        assert!(debt.is_some_and(|debt| !debt.is_last(Some(&12))));

        // The next one too, although the user only saw the mark before.
        owed.settle("book", second)?;
        let third = owed.turn();
        owed.note("book", Page { page: 3 }, Some(10), third)?;
        let debt = owed.of("book");
        assert!(debt.is_some_and(|debt| debt.is_last(Some(&11))));
        Ok(())
    }

    #[test]
    fn what_was_owed_without_a_mark_is_not_known_to_be_the_last() -> Result<(), serde_json::Error> {
        let debt: Debt<Page, u32> = serde_json::from_str(r#"{"page":4}"#)?;
        assert_eq!(debt.place, Page { page: 4 });
        assert!(debt.is_last(None));
        assert!(!debt.is_last(Some(&1)));
        Ok(())
    }
}
