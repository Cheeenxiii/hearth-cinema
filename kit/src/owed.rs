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
    /// The mark that the server gave with the last place that was known of it;
    /// `None` when it had none, or when it is not known.
    #[serde(default = "Option::default")]
    pub since: Option<M>,
    /// The server has another place since: the user is to choose.
    #[serde(default)]
    pub elsewhere: bool,
}

impl<P, M: PartialEq> Debt<P, M> {
    /// Whether nobody went on elsewhere, for a server that gives this mark now.
    pub fn is_last(&self, mark: Option<&M>) -> bool {
        mark.is_none() || mark == self.since.as_ref()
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
    heard: HashMap<String, Option<M>>,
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
    /// the mark that the server gave before this run.
    pub fn note(&mut self, name: &str, place: P, since: Option<M>, turn: Turn) -> io::Result<()> {
        if !self.is_later(name, turn) {
            return Ok(());
        }
        let debt = match self.debts.of(name) {
            Some(before) => Debt { place, ..before },
            None => Debt {
                place,
                since: self.heard.get(name).cloned().unwrap_or(since),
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
    pub fn hear(&mut self, name: &str, mark: Option<M>) {
        self.heard.insert(name.to_owned(), mark);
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

    fn is_later(&mut self, name: &str, turn: Turn) -> bool {
        let last = self.turns.entry(name.to_owned()).or_default();
        if turn < *last {
            return false;
        }
        *last = turn;
        true
    }
}
