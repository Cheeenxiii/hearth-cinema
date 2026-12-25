//! Where the listener is among all that they have: the pages of the menu, and the
//! artist and the album that stand over them. It decides what each button does.

use hearth_controller::buttons::Button;
use hearth_kit::grid::{self, Step};

use crate::library::Album;
use hearth_design::navigation::Direction;

use crate::playing::{beside, direction_of};
use crate::queue::Queue;
use crate::records::Records;
use crate::track::Track;

/// The most albums that are remembered as played.
const REMEMBERED: usize = 100;

/// A page of the menu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Home,
    Albums,
    Artists,
}

/// What the menu has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Settings,
    Page(Section),
}

/// What browsing asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    /// There is nothing in this direction; `None` for a button that does nothing.
    Nudge(Option<Direction>),
    /// The listener leaves the application.
    Leave,
    /// They chose the server in the settings.
    Server,
    /// They want some music, as there is none.
    Fill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum About {
    Played,
    Added,
}

/// Albums side by side on the home, by their places in the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub about: About,
    /// One at least.
    pub albums: Vec<usize>,
    /// Where the focus is, or comes back to.
    pub column: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Listen,
    Shuffle,
}

const ACTIONS: [Action; 2] = [Action::Listen, Action::Shuffle];

/// What has the focus on the page of an album.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Action(Action),
    /// By its place in the album.
    Song(usize),
}

/// What stands over a page of the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leaf {
    Settings,
    /// The focus is on one of the albums of the artist.
    Artist {
        artist: usize,
        focus: usize,
    },
    Album {
        album: usize,
        spot: Spot,
    },
}

pub struct Browsing {
    records: Records,
    /// A song of each album that was played, the last first.
    played: Vec<String>,
    section: Section,
    /// The entry of the menu that has the focus.
    entry: Option<Entry>,
    rows: Vec<Row>,
    row: usize,
    /// Where the focus is in the grids of the albums and of the artists.
    album: usize,
    artist: usize,
    leaves: Vec<Leaf>,
    /// How many cards a line of a grid has.
    columns: usize,
    /// What the listener chose to play.
    chosen: Option<Queue<Track>>,
    signs: Vec<Sign>,
}

impl Default for Browsing {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl Browsing {
    /// With a song of each album that was played, the last first.
    pub fn new(played: Vec<String>) -> Self {
        Self {
            records: Records::default(),
            played,
            section: Section::Home,
            entry: None,
            rows: Vec::new(),
            row: 0,
            album: 0,
            artist: 0,
            leaves: Vec::new(),
            columns: 1,
            chosen: None,
            signs: Vec::new(),
        }
    }

    pub fn records(&self) -> &Records {
        &self.records
    }

    pub fn section(&self) -> Section {
        self.section
    }

    pub fn entry(&self) -> Option<Entry> {
        self.entry
    }

    /// Those of the menu; none without any music.
    pub fn pages(&self) -> &'static [Section] {
        if self.records.albums().is_empty() {
            &[]
        } else if self.records.artists().is_empty() {
            &[Section::Home, Section::Albums]
        } else {
            &[Section::Home, Section::Albums, Section::Artists]
        }
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The row of the home that has the focus, or gets it back.
    pub fn row(&self) -> usize {
        self.row
    }

    /// The one that is seen; `None` for the page of the menu.
    pub fn leaf(&self) -> Option<Leaf> {
        self.leaves.last().copied()
    }

    /// Where the focus is in the grid that is seen, or gets back.
    pub fn grid_focus(&self) -> usize {
        match (self.leaf(), self.section) {
            (Some(Leaf::Artist { focus, .. }), _) => focus,
            (_, Section::Artists) => self.artist,
            _ => self.album,
        }
    }

    /// The album that the home tells about.
    pub fn featured(&self) -> Option<&Album> {
        let row = self.rows.get(self.row)?;
        self.records.albums().get(*row.albums.get(row.column)?)
    }

    /// A song of each album that was played, the last first.
    pub fn played(&self) -> &[String] {
        &self.played
    }

    pub fn take_chosen(&mut self) -> Option<Queue<Track>> {
        self.chosen.take()
    }

    pub fn take_signs(&mut self) -> Vec<Sign> {
        std::mem::take(&mut self.signs)
    }

    pub fn set_columns(&mut self, columns: usize) {
        self.columns = columns.max(1);
    }

    /// Shows these records in place of the others, and leaves the focus where it
    /// is, as far as they have the same.
    pub fn renew(&mut self, records: Records) {
        let before = std::mem::replace(&mut self.records, records);
        let after = &self.records;
        // By any of its songs: the others may be gone.
        let album = |place: usize| {
            let mut songs = before.albums().get(place)?.songs.iter();
            songs.find_map(|song| after.album_of(&song.id))
        };
        let artist = |place: usize| {
            let name = &before.artists().get(place)?.name;
            after.artists().iter().position(|it| it.name == *name)
        };
        self.album = album(self.album).unwrap_or_default();
        self.artist = artist(self.artist).unwrap_or_default();
        for row in &mut self.rows {
            let held = row.albums.get(row.column);
            row.albums = held.and_then(|&held| album(held)).into_iter().collect();
            row.column = 0;
        }
        let leaves = std::mem::take(&mut self.leaves).into_iter();
        self.leaves = leaves
            .map_while(|leaf| match leaf {
                Leaf::Settings => Some(leaf),
                Leaf::Artist { artist: it, focus } => {
                    let held = before.artists().get(it)?.albums.get(focus);
                    let held = held.and_then(|&held| album(held));
                    let artist = artist(it)?;
                    let mut albums = after.artists().get(artist)?.albums.iter();
                    let focus = albums.position(|&it| Some(it) == held);
                    Some(Leaf::Artist {
                        artist,
                        focus: focus.unwrap_or_default(),
                    })
                }
                Leaf::Album { album: it, spot } => {
                    let album = album(it)?;
                    let songs = &after.albums().get(album)?.songs;
                    let spot = match spot {
                        Spot::Song(song) => {
                            let held = &before.albums().get(it)?.songs.get(song)?.id;
                            let song = songs.iter().position(|song| song.id == *held);
                            Spot::Song(song.unwrap_or_default())
                        }
                        Spot::Action(_) => spot,
                    };
                    Some(Leaf::Album { album, spot })
                }
            })
            .collect();
        let pages = self.pages();
        if !pages.contains(&self.section) {
            self.section = Section::Home;
        }
        self.entry = self.entry.filter(|entry| match entry {
            Entry::Settings => true,
            Entry::Page(page) => pages.contains(page),
        });
        self.arrange();
    }

    /// This song plays: the home shows its album first among those played.
    pub fn remember(&mut self, song: &Track) {
        let id = &song.song().id;
        let album = self.records.album_of(id);
        let is_other = |it: &String| {
            let other = self.records.album_of(it);
            // One that is not here now has no album.
            it != id && (other.is_none() || other != album)
        };
        let others = self.played.iter().filter(|it| is_other(it)).cloned();
        let played = std::iter::once(id.clone()).chain(others);
        self.played = played.take(REMEMBERED).collect();
        self.arrange();
    }

    /// Makes the rows of the home, and leaves the focus on the same album.
    fn arrange(&mut self) {
        let rows = [
            (About::Played, self.records.played(&self.played)),
            (About::Added, self.records.added().to_vec()),
        ];
        let about = self.rows.get(self.row).map(|row| row.about);
        let before = std::mem::take(&mut self.rows);
        self.rows = rows
            .into_iter()
            .filter(|(_, albums)| !albums.is_empty())
            .map(|(about, albums)| {
                let old = before.iter().find(|row| row.about == about);
                let held = old.and_then(|row| row.albums.get(row.column));
                let column = held.and_then(|held| albums.iter().position(|it| it == held));
                Row {
                    about,
                    column: column.unwrap_or_default(),
                    albums,
                }
            })
            .collect();
        let row = self.rows.iter().position(|row| Some(row.about) == about);
        self.row = row.unwrap_or_default();
    }

    pub fn press(&mut self, button: Button) {
        match (self.leaf(), self.entry) {
            (Some(Leaf::Settings), _) => self.press_on_settings(button),
            (Some(Leaf::Artist { artist, focus }), _) => {
                self.press_on_artist(artist, focus, button);
            }
            (Some(Leaf::Album { album, spot }), _) => self.press_on_album(album, spot, button),
            (None, Some(entry)) => self.press_in_menu(entry, button),
            (None, None) => self.press_on_page(button),
        }
    }

    /// Shows the home, with nothing over it.
    pub fn go_home(&mut self) {
        self.leaves.clear();
        self.section = Section::Home;
        self.entry = None;
        self.row = 0;
    }

    fn press_on_settings(&mut self, button: Button) {
        match button {
            Button::Back => {
                self.leaves.pop();
            }
            Button::Confirm => self.signs.push(Sign::Server),
            _ => self.nudge(button),
        }
    }

    fn press_in_menu(&mut self, entry: Entry, button: Button) {
        match button {
            Button::Left | Button::Right => {
                let pages = self.pages().iter().copied().map(Entry::Page);
                let entries: Vec<_> = std::iter::once(Entry::Settings).chain(pages).collect();
                match beside(&entries, &entry, button == Button::Right) {
                    Some(entry) => self.entry = Some(entry),
                    None => self.nudge(button),
                }
            }
            Button::Down => self.entry = None,
            Button::Confirm => match entry {
                Entry::Settings => self.leaves.push(Leaf::Settings),
                Entry::Page(page) => {
                    self.section = page;
                    self.entry = None;
                }
            },
            Button::Back if self.section == Section::Home => self.signs.push(Sign::Leave),
            Button::Back => {
                self.section = Section::Home;
                self.entry = Some(Entry::Page(Section::Home));
            }
            _ => self.nudge(button),
        }
    }

    fn press_on_page(&mut self, button: Button) {
        match (button, self.section) {
            _ if self.pages().is_empty() => match button {
                Button::Back => self.signs.push(Sign::Leave),
                Button::Confirm => self.signs.push(Sign::Fill),
                Button::Up => self.entry = Some(Entry::Settings),
                _ => self.nudge(button),
            },
            (Button::Back, section) => {
                self.entry = Some(Entry::Page(section));
                if section == Section::Home {
                    self.row = 0;
                }
            }
            (_, Section::Home) => self.press_on_home(button),
            (_, Section::Albums) => {
                let albums = self.records.albums().len();
                match button {
                    Button::Confirm => self.open_album(self.album),
                    _ => match walk(self.album, albums, self.columns, button) {
                        Some(album) => self.album = album,
                        None => self.leave_grid(self.album, button),
                    },
                }
            }
            (_, Section::Artists) => {
                let artists = self.records.artists().len();
                let artist = self.artist;
                match button {
                    Button::Confirm => self.leaves.push(Leaf::Artist { artist, focus: 0 }),
                    _ => match walk(artist, artists, self.columns, button) {
                        Some(artist) => self.artist = artist,
                        None => self.leave_grid(artist, button),
                    },
                }
            }
        }
    }

    /// The menu is above the grid of a page.
    fn leave_grid(&mut self, focus: usize, button: Button) {
        if button == Button::Up && focus < self.columns {
            self.entry = Some(Entry::Page(self.section));
        } else {
            self.nudge(button);
        }
    }

    fn press_on_home(&mut self, button: Button) {
        let last = self.rows.len().saturating_sub(1);
        let Some(row) = self.rows.get_mut(self.row) else {
            if button == Button::Up {
                self.entry = Some(Entry::Page(self.section));
            } else {
                self.nudge(button);
            }
            return;
        };
        match button {
            Button::Left if row.column > 0 => row.column -= 1,
            Button::Right if row.column + 1 < row.albums.len() => row.column += 1,
            Button::Up if self.row == 0 => self.entry = Some(Entry::Page(self.section)),
            Button::Up => self.row -= 1,
            Button::Down if self.row < last => self.row += 1,
            Button::Confirm => {
                let album = row.albums.get(row.column).copied();
                self.open_album(album.unwrap_or_default());
            }
            _ => self.nudge(button),
        }
    }

    fn press_on_artist(&mut self, artist: usize, focus: usize, button: Button) {
        let albums = self.records.artists().get(artist);
        let albums = albums.map_or(&[][..], |it| &it.albums);
        match button {
            Button::Back => {
                self.leaves.pop();
            }
            Button::Confirm => {
                if let Some(&album) = albums.get(focus) {
                    self.open_album(album);
                }
            }
            _ => match walk(focus, albums.len(), self.columns, button) {
                Some(focus) => self.turn(Leaf::Artist { artist, focus }),
                None => self.nudge(button),
            },
        }
    }

    fn press_on_album(&mut self, album: usize, spot: Spot, button: Button) {
        let songs = self.records.albums().get(album);
        let songs = songs.map_or(0, |it| it.songs.len());
        let next = match (button, spot) {
            (Button::Back, _) => {
                self.leaves.pop();
                return;
            }
            (Button::Confirm, _) => {
                self.play(album, spot);
                return;
            }
            (Button::Left | Button::Right, Spot::Action(action)) => {
                beside(&ACTIONS, &action, button == Button::Right).map(Spot::Action)
            }
            (Button::Down, Spot::Action(_)) => Some(Spot::Song(0)),
            (Button::Up, Spot::Song(0)) => Some(Spot::Action(Action::Listen)),
            (Button::Up, Spot::Song(song)) => Some(Spot::Song(song - 1)),
            (Button::Down, Spot::Song(song)) if song + 1 < songs => Some(Spot::Song(song + 1)),
            _ => None,
        };
        match next {
            Some(spot) => self.turn(Leaf::Album { album, spot }),
            None => self.nudge(button),
        }
    }

    fn play(&mut self, album: usize, spot: Spot) {
        let Some(album) = self.records.albums().get(album) else {
            return;
        };
        let tracks = self.records.tracks_of(album);
        self.chosen = Some(match spot {
            Spot::Song(song) => Queue::new(tracks, song),
            Spot::Action(Action::Listen) => Queue::new(tracks, 0),
            Spot::Action(Action::Shuffle) => Queue::mixed(tracks, &mut rand::rng()),
        });
    }

    fn open_album(&mut self, album: usize) {
        let spot = Spot::Action(Action::Listen);
        self.leaves.push(Leaf::Album { album, spot });
    }

    fn turn(&mut self, leaf: Leaf) {
        if let Some(last) = self.leaves.last_mut() {
            *last = leaf;
        }
    }

    fn nudge(&mut self, button: Button) {
        self.signs.push(Sign::Nudge(direction_of(button)));
    }
}

/// Where a button leads in a grid of `count` cards.
fn walk(focus: usize, count: usize, columns: usize, button: Button) -> Option<usize> {
    let step = match button {
        Button::Up => Step::Up,
        Button::Down => Step::Down,
        Button::Left => Step::Left,
        Button::Right => Step::Right,
        Button::Previous => Step::Previous,
        Button::Next => Step::Next,
        _ => return None,
    };
    grid::walk(focus, count, columns, step)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{Clue, Song};
    use crate::track::test::track;

    /// Three artists: Ada has two albums, and the others one. Each has two songs.
    fn records(albums: &[(&str, &str)]) -> Records {
        let songs = albums
            .iter()
            .zip(2000..)
            .flat_map(|((artist, album), year)| {
                [1, 2].map(|number| {
                    track(Song {
                        year: Some(year),
                        id: format!("{album} {number}"),
                        title: format!("{album} {number}"),
                        artist: Some((*artist).into()),
                        album: Some((*album).into()),
                        track: Some(number),
                        ..Song::default()
                    })
                })
            });
        let clues = albums
            .iter()
            .map(|(_, album)| Clue::Song(format!("{album} 1")));
        Records::new(songs.collect(), &clues.collect::<Vec<_>>())
    }

    const ALL: [(&str, &str); 4] = [
        ("Ada", "Dawn"),
        ("Bo", "Moon"),
        ("Ada", "Night"),
        ("Cy", "Sea"),
    ];

    fn browsing() -> Browsing {
        let mut browsing = Browsing::default();
        browsing.set_columns(3);
        browsing.renew(records(&ALL));
        browsing
    }

    fn press(browsing: &mut Browsing, buttons: &[Button]) {
        for button in buttons {
            browsing.press(*button);
        }
    }

    /// The titles of the current song, and of those after it.
    fn chosen(browsing: &mut Browsing) -> Vec<String> {
        let queue = browsing.take_chosen().unwrap_or_default();
        let songs = queue.current().into_iter().chain(queue.upcoming());
        songs.map(|track| track.song().title.clone()).collect()
    }

    #[test]
    fn an_album_plays_from_its_start_or_from_a_song() {
        let mut browsing = browsing();
        press(&mut browsing, &[Button::Right, Button::Confirm]);
        assert_eq!(chosen(&mut browsing), [""; 0]);
        press(&mut browsing, &[Button::Confirm]);
        assert_eq!(chosen(&mut browsing), ["Moon 1", "Moon 2"]);
        press(
            &mut browsing,
            &[Button::Down, Button::Down, Button::Confirm],
        );
        assert_eq!(chosen(&mut browsing), ["Moon 2"]);
        press(&mut browsing, &[Button::Up, Button::Up, Button::Right]);
        press(&mut browsing, &[Button::Confirm]);
        let mut mixed = chosen(&mut browsing);
        mixed.sort_unstable();
        assert_eq!(mixed, ["Moon 1", "Moon 2"]);
        press(&mut browsing, &[Button::Back]);
        assert_eq!(browsing.leaf(), None);
        assert_eq!(browsing.take_signs(), []);
    }

    #[test]
    fn back_goes_to_the_menu_then_to_the_home_and_then_out() {
        let mut browsing = browsing();
        press(&mut browsing, &[Button::Up, Button::Right, Button::Right]);
        press(&mut browsing, &[Button::Confirm]);
        assert_eq!(
            (browsing.section(), browsing.entry()),
            (Section::Artists, None)
        );
        press(&mut browsing, &[Button::Confirm, Button::Confirm]);
        assert!(matches!(browsing.leaf(), Some(Leaf::Album { .. })));
        press(&mut browsing, &[Button::Back, Button::Back]);
        assert_eq!((browsing.leaf(), browsing.entry()), (None, None));
        press(&mut browsing, &[Button::Back]);
        assert_eq!(browsing.entry(), Some(Entry::Page(Section::Artists)));
        press(&mut browsing, &[Button::Back]);
        assert_eq!(browsing.entry(), Some(Entry::Page(Section::Home)));
        assert_eq!(browsing.section(), Section::Home);
        assert_eq!(browsing.take_signs(), []);
        press(&mut browsing, &[Button::Back]);
        assert_eq!(browsing.take_signs(), [Sign::Leave]);
    }

    #[test]
    fn the_menu_is_above_the_first_line_of_a_grid() {
        let mut browsing = browsing();
        press(&mut browsing, &[Button::Up, Button::Right, Button::Confirm]);
        press(&mut browsing, &[Button::Right, Button::Down, Button::Down]);
        assert_eq!(browsing.grid_focus(), 3);
        let down = Sign::Nudge(direction_of(Button::Down));
        assert_eq!(browsing.take_signs(), [down]);
        press(&mut browsing, &[Button::Up, Button::Up]);
        assert_eq!(browsing.entry(), Some(Entry::Page(Section::Albums)));
        press(&mut browsing, &[Button::Down]);
        assert_eq!((browsing.entry(), browsing.grid_focus()), (None, 0));
    }

    #[test]
    fn the_album_that_plays_comes_first() {
        let mut browsing = browsing();
        press(&mut browsing, &[Button::Right]);
        for song in ["Sea 1", "Dawn 1", "Dawn 2", "Sea 2"] {
            let track = browsing.records().tracks().find(|it| it.song().id == song);
            let track = track.cloned();
            browsing.remember(&track.unwrap_or_else(|| track_of(song)));
        }
        assert_eq!(browsing.played(), ["Sea 2", "Dawn 2"]);
        assert_eq!(browsing.rows()[0].about, About::Played);
        assert_eq!(browsing.rows()[0].albums, [3, 0]);
        // The focus stays where it was.
        assert_eq!((browsing.row(), browsing.rows()[1].column), (1, 1));
        press(&mut browsing, &[Button::Back, Button::Down]);
        assert_eq!(browsing.row(), 0);
        // A drive is taken out: its songs are not forgotten.
        browsing.renew(records(&ALL[1..2]));
        assert_eq!(browsing.rows().len(), 1);
        browsing.remember(&track_of("Moon 1"));
        assert_eq!(browsing.played(), ["Moon 1", "Sea 2", "Dawn 2"]);
    }

    fn track_of(id: &str) -> Track {
        track(Song {
            id: id.into(),
            ..Song::default()
        })
    }

    #[test]
    fn the_listener_stays_on_what_is_still_there() {
        let mut browsing = browsing();
        press(
            &mut browsing,
            &[Button::Right, Button::Right, Button::Confirm],
        );
        press(&mut browsing, &[Button::Down, Button::Down]);
        browsing.renew(records(&ALL[2..]));
        let spot = Spot::Song(1);
        assert_eq!(browsing.leaf(), Some(Leaf::Album { album: 0, spot }));
        browsing.renew(records(&ALL[..2]));
        assert_eq!(browsing.leaf(), None);
        browsing.renew(Records::default());
        assert!(browsing.pages().is_empty() && browsing.rows().is_empty());
        press(&mut browsing, &[Button::Confirm, Button::Back]);
        assert_eq!(browsing.take_signs(), [Sign::Fill, Sign::Leave]);
        press(&mut browsing, &[Button::Up, Button::Confirm]);
        assert_eq!(browsing.leaf(), Some(Leaf::Settings));
    }

    #[test]
    fn the_focus_stays_on_its_album_when_the_artist_has_a_new_one() {
        let mut browsing = browsing();
        browsing.renew(records(&ALL[..3]));
        press(&mut browsing, &[Button::Up, Button::Right, Button::Right]);
        press(&mut browsing, &[Button::Confirm, Button::Confirm]);
        assert_eq!(browsing.grid_focus(), 0);
        // The latest comes first.
        browsing.renew(records(&[ALL[0], ALL[1], ALL[2], ("Ada", "Tide")]));
        assert_eq!(browsing.grid_focus(), 1);
    }
}
