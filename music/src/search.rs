//! The page where the listener looks for an artist, an album or a song by their
//! names: the letters on the left, and what is found on the right.

use hearth_controller::buttons::Button;
use hearth_kit::words::words_of;
use hearth_kit_ui::letter_pad::LetterPad;

use crate::records::Records;

/// What cards side by side are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The albums that were played last, and those that came last: what is shown
    /// before anything is typed.
    Played,
    Downloaded,
    Added,
    Artists,
    Albums,
}

/// Something found, by its place in the records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Artist(usize),
    Album(usize),
    /// By the place of its album, and its own there.
    Song(usize, usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Cards {
        kind: Kind,
        /// One at least.
        places: Vec<usize>,
        /// Where the focus is, or comes back to.
        column: usize,
    },
    Song {
        album: usize,
        song: usize,
    },
}

/// Where a button leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Done,
    /// The listener chose this.
    Open(Hit),
    /// Nothing on the page is there.
    Nowhere,
}

#[derive(Debug, Default)]
pub struct Search {
    pad: LetterPad,
    /// What is found is over the letters, and not beside them.
    pub is_upright: bool,
    /// What is shown before anything is typed.
    offered: Vec<Row>,
    rows: Vec<Row>,
    row: usize,
    /// The focus is on what is found.
    is_on_found: bool,
}

impl Search {
    pub fn pad(&self) -> &LetterPad {
        &self.pad
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The one that has the focus, or gets it back.
    pub fn row(&self) -> usize {
        self.row
    }

    pub fn is_on_found(&self) -> bool {
        self.is_on_found
    }

    /// Whether the key that has the focus acts again while it is held.
    pub fn repeats(&self) -> bool {
        !self.is_on_found && self.pad.repeats()
    }

    /// Shows these before anything is typed.
    pub fn offer(&mut self, offered: Vec<Row>, records: &Records) {
        self.offered = offered;
        if self.pad.text().is_empty() {
            self.look_again(records, records);
        }
    }

    /// The records were `before`, and were read again; so was what is offered.
    pub fn renew(&mut self, offered: Vec<Row>, before: &Records, records: &Records) {
        self.offered = offered;
        self.look_again(before, records);
    }

    /// Leaves the focus on what it is on, if that is still found.
    fn look_again(&mut self, before: &Records, records: &Records) {
        let kind = self.rows.get(self.row).and_then(Row::kind);
        let held = self.focus().and_then(|hit| same(hit, before, records));
        self.look(records);
        let place_in = |row: &Row| (0..row.len()).find(|&column| row.hit(column) == held);
        let mut found: Vec<_> = self.rows.iter().map(place_in).enumerate().collect();
        // An album can be in two rows.
        found.sort_by_key(|(row, _)| self.rows[*row].kind() != kind);
        let found = found
            .into_iter()
            .find_map(|(row, column)| Some((row, column?)));
        if let Some((row, column)) = found.filter(|_| held.is_some()) {
            self.row = row;
            self.rows[row].go_to(column);
        }
    }

    /// Puts the focus on a key. False when there is none.
    pub fn point_at_key(&mut self, key: usize) -> bool {
        self.is_on_found = false;
        self.pad.point(key)
    }

    /// Puts the focus on something that is found. False when it is not there.
    pub fn point_at_found(&mut self, row: usize, column: usize) -> bool {
        let is_there = self.rows.get(row).is_some_and(|it| column < it.len());
        if is_there {
            self.is_on_found = true;
            self.row = row;
            self.rows[row].go_to(column);
        }
        is_there
    }

    /// The keyboard of the system gives the whole text.
    pub fn retype(&mut self, text: &str, records: &Records) {
        self.is_on_found = false;
        self.pad.type_all(text);
        self.look(records);
    }

    pub fn press(&mut self, button: Button, records: &Records) -> Step {
        if self.is_on_found {
            return self.press_on_found(button);
        }
        match button {
            Button::Confirm => {
                let before = self.pad.text().to_owned();
                self.pad.press();
                if self.pad.text() == before {
                    return Step::Nowhere;
                }
                self.look(records);
            }
            _ if self.pad.move_focus(button) => {}
            Button::Right if !self.is_upright && !self.rows.is_empty() => self.is_on_found = true,
            Button::Up if self.is_upright && !self.rows.is_empty() => {
                self.is_on_found = true;
                self.row = self.rows.len() - 1;
            }
            _ => return Step::Nowhere,
        }
        Step::Done
    }

    fn press_on_found(&mut self, button: Button) -> Step {
        let last = self.rows.len().saturating_sub(1);
        let Some(row) = self.rows.get_mut(self.row) else {
            return Step::Nowhere;
        };
        let column = row.column();
        match button {
            Button::Confirm => return row.hit(column).map_or(Step::Nowhere, Step::Open),
            Button::Left if column > 0 => row.go_to(column - 1),
            Button::Left if !self.is_upright => self.is_on_found = false,
            Button::Right if column + 1 < row.len() => row.go_to(column + 1),
            Button::Up if self.row > 0 => self.row -= 1,
            Button::Down if self.row < last => self.row += 1,
            Button::Down if self.is_upright => {
                self.is_on_found = false;
                self.pad.go_to_first_line();
            }
            _ => return Step::Nowhere,
        }
        Step::Done
    }

    /// The one that has the focus, if it is not a key.
    pub fn found(&self) -> Option<Hit> {
        self.focus().filter(|_| self.is_on_found)
    }

    fn focus(&self) -> Option<Hit> {
        let row = self.rows.get(self.row)?;
        row.hit(row.column())
    }

    /// Finds what the text names, and goes to the first of it.
    fn look(&mut self, records: &Records) {
        let text = words_of(self.pad.text());
        self.rows = if text.is_empty() {
            self.offered.clone()
        } else {
            let names = records.names();
            let songs = names.songs(&text).into_iter();
            let mut rows = vec![
                Row::cards(Kind::Artists, names.artists(&text)),
                Row::cards(Kind::Albums, names.albums(&text)),
            ];
            rows.extend(songs.map(|(album, song)| Row::Song { album, song }));
            rows
        };
        self.rows.retain(|row| row.len() > 0);
        self.row = 0;
        self.is_on_found &= !self.rows.is_empty();
    }
}

impl Row {
    pub fn cards(kind: Kind, places: Vec<usize>) -> Self {
        Self::Cards {
            kind,
            places,
            column: 0,
        }
    }

    fn len(&self) -> usize {
        match self {
            Self::Cards { places, .. } => places.len(),
            Self::Song { .. } => 1,
        }
    }

    fn kind(&self) -> Option<Kind> {
        match self {
            Self::Cards { kind, .. } => Some(*kind),
            Self::Song { .. } => None,
        }
    }

    pub fn column(&self) -> usize {
        match self {
            Self::Cards { column, .. } => *column,
            Self::Song { .. } => 0,
        }
    }

    fn go_to(&mut self, place: usize) {
        if let Self::Cards { column, .. } = self {
            *column = place;
        }
    }

    pub fn hit(&self, column: usize) -> Option<Hit> {
        match self {
            Self::Cards { kind, places, .. } => {
                let place = *places.get(column)?;
                Some(match kind {
                    Kind::Artists => Hit::Artist(place),
                    Kind::Played | Kind::Downloaded | Kind::Added | Kind::Albums => {
                        Hit::Album(place)
                    }
                })
            }
            Self::Song { album, song } => Some(Hit::Song(*album, *song)),
        }
    }
}

/// The same in other records, if they still have it.
fn same(hit: Hit, before: &Records, after: &Records) -> Option<Hit> {
    Some(match hit {
        Hit::Artist(place) => Hit::Artist(after.artist_as_in(before, place)?),
        Hit::Album(place) => Hit::Album(after.album_as_in(before, place)?),
        Hit::Song(album, song) => {
            let id = &before.albums().get(album)?.songs.get(song)?.id;
            let id = after.song_as_in(before, id)?;
            let album = after.album_of(id)?;
            let mut songs = after.albums().get(album)?.songs.iter();
            Hit::Song(album, songs.position(|song| song.id == id)?)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Song;
    use crate::track::test::track;
    use hearth_kit_ui::letter_pad::Key;

    const ALL: [(&str, &str, &str); 5] = [
        ("Beyoncé", "Lemonade", "Hold Up"),
        ("AC/DC", "Back in Black", "Hells Bells"),
        ("Ada", "Été", "Black Sea"),
        ("Ada", "Night", "Sea"),
        ("Bo", "Black", "Dawn"),
    ];

    /// An artist, an album and a song each.
    fn records(songs: &[(&str, &str, &str)]) -> Records {
        let songs = songs.iter().map(|(artist, album, title)| {
            track(Song {
                id: (*title).to_owned(),
                title: (*title).to_owned(),
                artist: Some((*artist).to_owned()),
                album: Some((*album).to_owned()),
                ..Song::default()
            })
        });
        Records::new(songs.collect(), &[])
    }

    fn search(records: &Records, text: &str) -> Search {
        let mut search = Search::default();
        let offered = vec![Row::cards(Kind::Added, vec![1])];
        search.renew(offered, &Records::default(), records);
        type_text(&mut search, records, text);
        search
    }

    fn type_text(search: &mut Search, records: &Records, text: &str) {
        for letter in text.chars() {
            let key = match letter {
                ' ' => Key::Space,
                '<' => Key::Erase,
                letter => Key::Letter(letter),
            };
            let place = LetterPad::keys().position(|it| it == key);
            search.pad.point(place.unwrap_or_default());
            assert_eq!(search.press(Button::Confirm, records), Step::Done);
        }
    }

    /// The names of all that is found, row after row.
    fn found(search: &Search, records: &Records) -> Vec<Vec<String>> {
        let rows = search.rows().iter().map(|row| {
            let hits = (0..row.len()).filter_map(|column| row.hit(column));
            let names = hits.filter_map(|hit| match hit {
                Hit::Album(place) => records.albums()[place].title.clone(),
                Hit::Artist(place) => Some(records.artists()[place].name.clone()),
                Hit::Song(album, song) => Some(records.albums()[album].songs[song].title.clone()),
            });
            names.collect()
        });
        rows.collect()
    }

    #[test]
    fn artists_albums_and_songs_are_found_by_their_words() {
        let records = records(&ALL);
        let find = |text: &str| found(&search(&records, text), &records);
        assert_eq!(
            find("black"),
            [vec!["Black", "Back in Black"], vec!["Black Sea"]]
        );
        assert_eq!(find("sea"), [["Sea"], ["Black Sea"]]);
        assert_eq!(find("beyonce"), [["Beyoncé"], ["Lemonade"]]);
        assert_eq!(find("acdc"), find("ac dc"));
        assert_eq!(find("acdc"), [["AC/DC"], ["Back in Black"]]);
        assert_eq!(find("xyz"), [[""; 0]; 0]);
        // Nothing is typed any more.
        assert_eq!(find("e<"), [["Black"]]);
    }

    #[test]
    fn the_focus_goes_from_the_letters_to_what_is_found_and_back() {
        let records = records(&ALL);
        let mut search = search(&records, "black");
        search.pad.point(0);
        let mut press = |button| search.press(button, &records);
        assert_eq!(press(Button::Up), Step::Nowhere);
        assert_eq!(press(Button::Right), Step::Done);
        assert_eq!(press(Button::Right), Step::Done);
        assert_eq!(press(Button::Right), Step::Done);
        assert_eq!(press(Button::Right), Step::Nowhere);
        let place = records.album_of("Hells Bells").unwrap_or_default();
        assert_eq!(press(Button::Confirm), Step::Open(Hit::Album(place)));
        assert_eq!(press(Button::Down), Step::Done);
        let place = records.album_of("Black Sea").unwrap_or_default();
        assert_eq!(press(Button::Confirm), Step::Open(Hit::Song(place, 0)));
        assert_eq!(press(Button::Down), Step::Nowhere);
        assert_eq!(press(Button::Left), Step::Done);
        assert!(!search.is_on_found());
    }

    #[test]
    fn nothing_found_leaves_the_focus_on_the_letters() {
        let records = records(&ALL);
        let mut search = search(&records, "xyz");
        search.pad.point(1);
        assert!(search.repeats());
        assert_eq!(search.press(Button::Right, &records), Step::Nowhere);
    }

    #[test]
    fn the_focus_stays_on_what_it_is_on_when_more_is_there() {
        let few = records(&ALL[1..]);
        let mut search = search(&few, "black");
        search.pad.point(1);
        for button in [Button::Right, Button::Right] {
            search.press(button, &few);
        }
        let all = [&ALL[..], &[("Cy", "Black Album", "Dusk")]].concat();
        let all = records(&all);
        search.renew(Vec::new(), &few, &all);
        assert_eq!(found(&search, &all)[0].len(), 3);
        let place = all.album_of("Hells Bells").unwrap_or_default();
        assert_eq!(search.focus(), Some(Hit::Album(place)));
        // The drive that has them is gone.
        search.renew(Vec::new(), &all, &Records::default());
        assert!(!search.is_on_found());
    }

    #[test]
    fn the_focus_stays_in_its_row_when_another_has_the_same_album() {
        let records = records(&ALL);
        let mut search = Search::default();
        let offered = |played: &[usize]| {
            let played = Row::cards(Kind::Played, played.to_vec());
            vec![played, Row::cards(Kind::Added, vec![0, 1, 2])]
        };
        search.renew(offered(&[3]), &Records::default(), &records);
        for button in [Button::Right; 6] {
            search.press(button, &records);
        }
        search.press(Button::Down, &records);
        search.press(Button::Right, &records);
        search.offer(offered(&[1, 3]), &records);
        assert_eq!((search.row(), search.rows()[1].column()), (1, 1));
        // It is only in the other one.
        search.offer(vec![Row::cards(Kind::Played, vec![3, 1])], &records);
        assert_eq!((search.row(), search.rows()[0].column()), (0, 1));
    }

    #[test]
    fn an_album_that_gets_another_first_song_is_the_same() {
        let song = |id: &str, number| {
            track(Song {
                id: id.to_owned(),
                title: id.to_owned(),
                track: Some(number),
                album: Some("Moon".to_owned()),
                ..Song::default()
            })
        };
        let other = || {
            track(Song {
                id: "other".to_owned(),
                album: Some("Moan".to_owned()),
                ..Song::default()
            })
        };
        let before = Records::new(vec![other(), song("two", 2)], &[]);
        let mut search = search(&before, "mo");
        search.is_on_found = true;
        search.press(Button::Right, &before);
        let after = Records::new(vec![other(), song("one", 1), song("two", 2)], &[]);
        search.renew(Vec::new(), &before, &after);
        assert_eq!(search.focus(), Some(Hit::Album(1)));
        assert!(search.is_on_found());
    }

    #[test]
    fn a_key_that_changes_nothing_keeps_what_was_chosen() {
        let records = records(&ALL);
        let mut search = Search::default();
        let offered = vec![Row::cards(Kind::Added, vec![0, 1])];
        search.renew(offered, &Records::default(), &records);
        search.is_on_found = true;
        search.press(Button::Right, &records);
        search.is_on_found = false;
        for key in [Key::Erase, Key::Space] {
            let place = LetterPad::keys().position(|it| it == key);
            search.pad.point(place.unwrap_or_default());
            assert_eq!(search.press(Button::Confirm, &records), Step::Nowhere);
        }
        assert_eq!(search.focus(), Some(Hit::Album(1)));
    }

    #[test]
    fn what_is_found_is_over_the_letters_of_an_upright_window() {
        let records = records(&ALL);
        let mut search = search(&records, "sea");
        search.is_upright = true;
        search.point_at_key(0);
        assert_eq!(search.press(Button::Up, &records), Step::Done);
        assert!(search.is_on_found());
        assert_eq!(search.row(), search.rows().len() - 1);
        assert_eq!(search.press(Button::Left, &records), Step::Nowhere);
        assert_eq!(search.press(Button::Down, &records), Step::Done);
        assert!(!search.is_on_found());
    }

    #[test]
    fn the_keyboard_of_the_system_types_the_whole_text() {
        let records = records(&ALL);
        let mut search = search(&records, "ada");
        search.point_at_found(0, 0);
        search.retype("lem", &records);
        assert!(!search.is_on_found());
        assert_eq!(found(&search, &records), [["Lemonade"]]);
    }
}
