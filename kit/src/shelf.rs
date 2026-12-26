//! What was downloaded, as one list: a film or a book alone is a line, and so are
//! all those of one set, which open as a list of their own.

/// A copy, as the list needs to know it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    /// What it is part of, such as a series.
    pub set: Option<String>,
    /// Among the others of its set.
    pub order: (u32, u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// The entry at this place of those that were given.
    One(usize),
    /// Those of a set, in their order.
    Set(Vec<usize>),
}

/// What is asked of the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chosen {
    /// To open this entry.
    Open(usize),
    /// To give up its copy, or to remove it.
    Discard(usize),
}

#[derive(Debug, Default)]
pub struct Shelf {
    entries: Vec<Entry>,
    /// The set whose list is open.
    open: Option<String>,
    place: usize,
    /// The focus is on what the line offers besides being opened.
    on_action: bool,
    /// Where the focus was among the lines, under the open set.
    under: usize,
}

impl Shelf {
    /// Takes the copies as they now are. The focus stays on its line.
    pub fn show(&mut self, entries: Vec<Entry>) {
        let focused = self.key(self.place);
        self.entries = entries;
        if self.open.as_ref().is_some_and(|set| !self.has(set)) {
            self.open = None;
            self.place = self.under;
        }
        let count = self.lines().len();
        let kept = (0..count).find(|&place| self.key(place) == focused);
        match kept {
            Some(place) => self.place = place,
            None => {
                self.place = self.place.min(count.saturating_sub(1));
                self.on_action = false;
            }
        }
    }

    /// The one that a [`Line`] or a [`Chosen`] tells the place of.
    pub fn entry(&self, place: usize) -> &Entry {
        &self.entries[place]
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The set whose list is open.
    pub fn open_set(&self) -> Option<&str> {
        self.open.as_deref()
    }

    /// Those that are listed now. The ones that came last are first.
    pub fn lines(&self) -> Vec<Line> {
        self.lines_of(self.open_set())
    }

    /// Those of a set, or with no set all of them, whichever is listed now.
    pub fn lines_of(&self, set: Option<&str>) -> Vec<Line> {
        if let Some(open) = set {
            return self.members(open).into_iter().map(Line::One).collect();
        }
        let mut lines = Vec::new();
        let mut listed: Vec<&str> = Vec::new();
        for (place, entry) in self.entries.iter().enumerate().rev() {
            match &entry.set {
                None => lines.push(Line::One(place)),
                Some(set) if !listed.contains(&set.as_str()) => {
                    listed.push(set);
                    lines.push(Line::Set(self.members(set)));
                }
                Some(_) => {}
            }
        }
        lines
    }

    pub fn place(&self) -> usize {
        self.place
    }

    pub fn on_action(&self) -> bool {
        self.on_action
    }

    pub fn is_at_top(&self) -> bool {
        self.place == 0
    }

    pub fn up(&mut self) {
        self.go(self.place.saturating_sub(1));
    }

    pub fn down(&mut self) {
        self.go(self.place + 1);
    }

    /// To what the line offers, which a set does not.
    pub fn right(&mut self) {
        self.on_action = matches!(self.lines().get(self.place), Some(Line::One(_)));
    }

    pub fn left(&mut self) {
        self.on_action = false;
    }

    /// The focus on the line at this place. Tells whether there is one.
    pub fn point(&mut self, place: usize, on_action: bool) -> bool {
        let lines = self.lines();
        let is_there = match lines.get(place) {
            Some(Line::One(_)) => true,
            Some(Line::Set(_)) => !on_action,
            None => false,
        };
        if is_there {
            (self.place, self.on_action) = (place, on_action);
        }
        is_there
    }

    pub fn confirm(&mut self) -> Option<Chosen> {
        match self.lines().get(self.place)? {
            &Line::One(entry) if self.on_action => Some(Chosen::Discard(entry)),
            &Line::One(entry) => Some(Chosen::Open(entry)),
            Line::Set(members) => {
                self.open = self.entries[*members.first()?].set.clone();
                (self.under, self.place) = (self.place, 0);
                None
            }
        }
    }

    /// Leaves the list of a set. Tells whether there was one.
    pub fn back(&mut self) -> bool {
        let Some(set) = self.open.take() else {
            return false;
        };
        // Its line may have moved among the others since it was opened.
        let line = (true, set);
        let mut places = 0..self.lines().len();
        let place = places.find(|&place| self.key(place).as_ref() == Some(&line));
        (self.place, self.on_action) = (place.unwrap_or(self.under), false);
        true
    }

    fn go(&mut self, place: usize) {
        let lines = self.lines();
        let Some(line) = lines.get(place) else {
            return;
        };
        self.place = place;
        self.on_action &= matches!(line, Line::One(_));
    }

    fn has(&self, set: &str) -> bool {
        self.entries.iter().any(|it| it.set.as_deref() == Some(set))
    }

    fn members(&self, set: &str) -> Vec<usize> {
        let entries = self.entries.iter().enumerate();
        let mut members: Vec<usize> = entries
            .filter(|(_, it)| it.set.as_deref() == Some(set))
            .map(|(place, _)| place)
            .collect();
        members.sort_by_key(|&it| self.entries[it].order);
        members
    }

    /// What tells the line at this place from the others.
    fn key(&self, place: usize) -> Option<(bool, String)> {
        match self.lines().get(place)? {
            &Line::One(entry) => Some((false, self.entries[entry].id.clone())),
            Line::Set(members) => {
                let set = self.entries[*members.first()?].set.clone()?;
                Some((true, set))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, set: Option<&str>, number: u32) -> Entry {
        Entry {
            id: id.to_owned(),
            set: set.map(ToOwned::to_owned),
            order: (1, number),
        }
    }

    fn shelf() -> Shelf {
        let mut shelf = Shelf::default();
        shelf.show(vec![
            entry("b", Some("series"), 2),
            entry("a", Some("series"), 1),
            entry("film", None, 0),
        ]);
        shelf
    }

    #[test]
    fn a_set_is_one_line_which_opens_in_its_order() {
        let mut shelf = shelf();
        assert_eq!(shelf.lines(), [Line::One(2), Line::Set(vec![1, 0])]);
        shelf.down();
        shelf.right();
        assert!(!shelf.on_action());
        assert_eq!(shelf.confirm(), None);
        assert_eq!(shelf.lines(), [Line::One(1), Line::One(0)]);
        assert_eq!(shelf.confirm(), Some(Chosen::Open(1)));
        assert!(shelf.back());
        assert_eq!(shelf.place(), 1);
        assert!(!shelf.back());
    }

    #[test]
    fn a_line_offers_to_discard_its_copy() {
        let mut shelf = shelf();
        shelf.right();
        assert_eq!(shelf.confirm(), Some(Chosen::Discard(2)));
    }

    #[test]
    fn the_focus_stays_on_its_line_as_copies_come_and_go() {
        let mut shelf = shelf();
        shelf.down();
        shelf.show(vec![
            entry("a", Some("series"), 1),
            entry("film", None, 0),
            entry("other", None, 0),
        ]);
        assert_eq!(shelf.place(), 2);
        shelf.confirm();
        shelf.show(vec![entry("film", None, 0)]);
        assert_eq!(shelf.open_set(), None);
        assert_eq!(shelf.place(), 0);
    }
}
