//! Where the viewer is among the titles: the pages of the menu, and the rows
//! of each. Directions only move the focus; the confirm button opens. The menu
//! at the top is reached by going back from anywhere on a page.

use std::time::Duration;

use jiff::Timestamp;

use crate::buttons::{Button, Buttons, Device};
use crate::home::{About, Row, rows};
use crate::library::{Kind, Library};

/// The entries of the menu, from left to right.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Home,
    Films,
    Series,
}

impl Page {
    pub const ALL: [Self; 3] = [Self::Home, Self::Films, Self::Series];

    fn only(self) -> Option<Kind> {
        match self {
            Self::Home => None,
            Self::Films => Some(Kind::Film),
            Self::Series => Some(Kind::Series),
        }
    }
}

/// What the viewer asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    /// The page of this title of the library.
    Open(usize),
    /// To go on with this one of [`Library::started`].
    GoOn(usize),
    Leave,
}

#[derive(Debug, Default)]
struct Rows {
    rows: Vec<Row>,
    row: usize,
    /// The title that has the focus in each row.
    columns: Vec<usize>,
}

#[derive(Debug, Default)]
pub struct Browse {
    library: Library,
    page: Page,
    /// The entry of the menu that the viewer went to.
    menu: Option<usize>,
    pages: [Rows; Page::ALL.len()],
    buttons: Buttons,
}

impl Browse {
    /// Shows a library, new or read again. The focus stays on its title, or
    /// near it when it is gone. `day` and `seed` are those of [`rows`].
    pub fn show(&mut self, library: Library, day: Timestamp, seed: u64) {
        for (page, shown) in Page::ALL.into_iter().zip(&mut self.pages) {
            let rows = rows(&library, page.only(), day, seed);
            let kept = |row: &Row| {
                let before = shown.rows.iter().position(|old| old.about == row.about)?;
                Some((before, shown.columns[before]))
            };
            let columns = rows
                .iter()
                .map(|row| {
                    let (before, column) = kept(row)?;
                    let title = id(&self.library, &shown.rows[before], column)?;
                    let same = (0..row.items.len())
                        .find(|&column| id(&library, row, column) == Some(title));
                    Some(same.unwrap_or(column.min(row.items.len() - 1)))
                })
                .map(Option::unwrap_or_default)
                .collect();
            let row = shown
                .rows
                .get(shown.row)
                .and_then(|focused| rows.iter().position(|row| row.about == focused.about))
                .unwrap_or(shown.row.min(rows.len().saturating_sub(1)));
            *shown = Rows { rows, row, columns };
        }
        self.library = library;
    }

    pub fn library(&self) -> &Library {
        &self.library
    }

    pub fn page(&self) -> Page {
        self.page
    }

    pub fn menu(&self) -> Option<Page> {
        self.entry().map(|entry| Page::ALL[entry])
    }

    /// The entry of the menu that has the focus: a page without a title leaves
    /// it there.
    fn entry(&self) -> Option<usize> {
        self.menu
            .or_else(|| self.rows().is_empty().then_some(self.page as usize))
    }

    pub fn rows(&self) -> &[Row] {
        &self.shown().rows
    }

    /// The row of the page that has the focus, or gets it back from the menu.
    pub fn row(&self) -> usize {
        self.shown().row
    }

    /// The title of a row that has the focus, or gets it back.
    pub fn column(&self, row: usize) -> usize {
        self.shown().columns.get(row).copied().unwrap_or_default()
    }

    fn shown(&self) -> &Rows {
        &self.pages[self.page as usize]
    }

    fn shown_mut(&mut self) -> &mut Rows {
        &mut self.pages[self.page as usize]
    }

    pub fn press(&mut self, device: Device, button: Button, now: Duration) -> Option<Wish> {
        if self.buttons.press(device, button, now) {
            self.act(device, button)
        } else {
            None
        }
    }

    pub fn release(&mut self, device: Device, button: Button, now: Duration) -> Option<Wish> {
        let acting = self.buttons.release(device, button, now)?;
        self.act(device, acting)
    }

    /// A button is up while something else has the focus.
    pub fn let_go(&mut self, device: Device, button: Button, now: Duration) {
        self.buttons.release(device, button, now);
    }

    /// Whether a direction is held: [`Self::tick`] is due.
    pub fn ticking(&self) -> bool {
        self.buttons.repeats()
    }

    /// Repeats a direction that is held, which never leaves the page.
    pub fn tick(&mut self, now: Duration) {
        while let Some(repeat) = self.buttons.due(now) {
            self.move_focus(repeat.button);
        }
    }

    fn act(&mut self, device: Device, button: Button) -> Option<Wish> {
        match (button, self.entry()) {
            (Button::Confirm, Some(entry)) => {
                self.page = Page::ALL[entry];
                self.menu = None;
                None
            }
            (Button::Confirm, None) => self.confirm(),
            (Button::Back, Some(_)) if self.page == Page::Home => Some(Wish::Leave),
            (Button::Back, Some(_)) => {
                self.page = Page::Home;
                self.menu = Some(Page::Home as usize);
                None
            }
            (Button::Back, None) => {
                self.menu = Some(self.page as usize);
                None
            }
            (Button::Up, None) if self.row() == 0 => {
                self.menu = Some(self.page as usize);
                None
            }
            (Button::Down, Some(_)) => {
                self.menu = None;
                None
            }
            (direction, _) => {
                self.move_focus(direction);
                self.buttons.repeat(device);
                None
            }
        }
    }

    fn confirm(&self) -> Option<Wish> {
        let row = self.rows().get(self.row())?;
        let item = *row.items.get(self.column(self.row()))?;
        Some(match row.about {
            About::Started => Wish::GoOn(item),
            _ => Wish::Open(item),
        })
    }

    fn move_focus(&mut self, button: Button) {
        if let Some(mut entry) = self.entry() {
            step(
                &mut entry,
                Page::ALL.len(),
                button,
                Button::Left,
                Button::Right,
            );
            self.menu = Some(entry);
            return;
        }
        let shown = self.shown_mut();
        step(
            &mut shown.row,
            shown.rows.len(),
            button,
            Button::Up,
            Button::Down,
        );
        if let (Some(row), Some(column)) =
            (shown.rows.get(shown.row), shown.columns.get_mut(shown.row))
        {
            step(column, row.items.len(), button, Button::Left, Button::Right);
        }
    }
}

fn step(place: &mut usize, count: usize, button: Button, back: Button, forth: Button) {
    if button == back {
        *place = place.saturating_sub(1);
    } else if button == forth && *place + 1 < count {
        *place += 1;
    }
}

/// The title at a place of a row, which outlives the library read again.
fn id<'a>(library: &'a Library, row: &Row, column: usize) -> Option<&'a str> {
    let item = *row.items.get(column)?;
    Some(match row.about {
        About::Started => &library.started.get(item)?.title,
        _ => &library.titles.get(item)?.id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{Pictures, Started, Title, Watched};

    const PAD: Device = Device::Controller(0);

    fn library(titles: usize) -> Library {
        Library {
            titles: (0..titles)
                .map(|index| Title {
                    id: index.to_string(),
                    kind: if index % 3 == 0 {
                        Kind::Series
                    } else {
                        Kind::Film
                    },
                    name: String::new(),
                    year: None,
                    synopsis: String::new(),
                    genres: vec![["Action", "Comedy"][index % 2].to_owned()],
                    length: None,
                    added: Some(Timestamp::UNIX_EPOCH),
                    watched: Watched::Never,
                    pictures: Pictures::default(),
                })
                .collect(),
            started: vec![Started {
                title: "1".to_owned(),
                video: "1".to_owned(),
                episode: None,
                position: 60.0,
                length: None,
            }],
        }
    }

    struct Viewer {
        browse: Browse,
        now: Duration,
    }

    impl Viewer {
        fn of(titles: usize) -> Self {
            let mut browse = Browse::default();
            browse.show(library(titles), Timestamp::UNIX_EPOCH, 1);
            Self {
                browse,
                now: Duration::ZERO,
            }
        }

        fn press(&mut self, button: Button) -> Option<Wish> {
            self.now += Duration::from_millis(200);
            let wish = self.browse.press(PAD, button, self.now);
            self.browse
                .release(PAD, button, self.now + Duration::from_millis(80));
            wish
        }
    }

    #[test]
    fn a_title_is_opened_and_a_film_under_way_goes_on() {
        let mut viewer = Viewer::of(30);
        assert_eq!(viewer.press(Button::Confirm), Some(Wish::GoOn(0)));
        viewer.press(Button::Down);
        viewer.press(Button::Right);
        let title = viewer.browse.rows()[1].items[1];
        assert_eq!(viewer.press(Button::Confirm), Some(Wish::Open(title)));
    }

    #[test]
    fn each_row_and_each_page_keeps_its_place() {
        let mut viewer = Viewer::of(30);
        viewer.press(Button::Down);
        viewer.press(Button::Right);
        viewer.press(Button::Right);
        viewer.press(Button::Down);
        assert_eq!(viewer.browse.column(2), 0);
        viewer.press(Button::Up);
        assert_eq!(viewer.browse.column(1), 2);

        viewer.press(Button::Back);
        assert_eq!(viewer.browse.menu(), Some(Page::Home));
        viewer.press(Button::Right);
        assert_eq!(viewer.browse.page(), Page::Home, "moving opens nothing");
        viewer.press(Button::Confirm);
        assert_eq!(viewer.browse.page(), Page::Films);
        assert_eq!((viewer.browse.menu(), viewer.browse.row()), (None, 0));

        viewer.press(Button::Up);
        viewer.press(Button::Back);
        assert_eq!(viewer.browse.page(), Page::Home);
        viewer.press(Button::Down);
        assert_eq!((viewer.browse.row(), viewer.browse.column(1)), (1, 2));
    }

    #[test]
    fn only_the_menu_of_the_home_leaves() {
        let mut viewer = Viewer::of(30);
        assert_eq!(viewer.press(Button::Back), None);
        viewer.press(Button::Right);
        viewer.press(Button::Confirm);
        assert_eq!(viewer.press(Button::Back), None);
        assert_eq!(viewer.press(Button::Back), None);
        assert_eq!(viewer.browse.page(), Page::Home);
        assert_eq!(viewer.press(Button::Back), Some(Wish::Leave));
    }

    #[test]
    fn a_direction_held_repeats_and_stops_at_the_first_row() {
        let mut viewer = Viewer::of(200);
        let now = viewer.now;
        viewer.browse.press(PAD, Button::Down, now);
        viewer.browse.tick(now + Duration::from_secs(1));
        assert!(viewer.browse.row() > 2);
        viewer.browse.release(PAD, Button::Down, now);
        viewer.browse.press(PAD, Button::Up, now);
        viewer.browse.tick(now + Duration::from_secs(10));
        assert_eq!((viewer.browse.row(), viewer.browse.menu()), (0, None));
    }

    #[test]
    fn the_focus_stays_on_its_title_when_the_library_is_read_again() {
        let mut viewer = Viewer::of(30);
        while viewer.browse.rows()[viewer.browse.row()].about != About::AllFilms {
            viewer.press(Button::Down);
        }
        viewer.press(Button::Right);
        viewer.press(Button::Right);
        let Some(Wish::Open(title)) = viewer.press(Button::Confirm) else {
            panic!("nothing is opened");
        };
        let mut library = library(30);
        library.started.clear();
        let removed = library.titles.remove(1);
        assert_ne!(removed.id, title.to_string());
        viewer.browse.show(library, Timestamp::UNIX_EPOCH, 2);
        assert_eq!(viewer.press(Button::Confirm), Some(Wish::Open(title - 1)));
    }

    #[test]
    fn the_focus_stays_on_its_row_when_two_are_like_a_title() {
        let watched = |day: i64| Watched::Whole(Timestamp::from_second(day * 86_400).ok());
        let day = Timestamp::from_second(10 * 86_400).unwrap_or_default();
        let mut kept = 0;
        for seed in 0..100 {
            let mut titles = library(200);
            titles.titles[4].watched = watched(8);
            titles.titles[5].watched = watched(9);
            let mut browse = Browse::default();
            browse.show(titles.clone(), day, seed);
            let is_like = |row: &Row| matches!(row.about, About::Like(_));
            let Some(row) = browse.rows().iter().position(is_like) else {
                continue;
            };
            for step in 0..row {
                let now = Duration::from_secs(step as u64);
                browse.press(PAD, Button::Down, now);
                browse.release(PAD, Button::Down, now + Duration::from_millis(80));
            }
            let about = browse.rows()[row].about.clone();
            let mut added = library(1).titles.remove(0);
            added.id = "new".to_owned();
            titles.titles.insert(0, added);
            browse.show(titles, day, seed);
            if browse.rows().iter().any(|row| row.about == about) {
                assert_eq!(browse.rows()[browse.row()].about, about);
                kept += 1;
            }
        }
        assert!(kept > 50, "{kept}");
    }

    #[test]
    fn a_page_without_a_title_leaves_the_menu_until_one_comes() {
        let mut viewer = Viewer::of(0);
        let empty = Library::default();
        viewer.browse.show(empty, Timestamp::UNIX_EPOCH, 1);
        assert_eq!(viewer.browse.menu(), Some(Page::Home));
        for button in [Button::Down, Button::Confirm] {
            assert_eq!(viewer.press(button), None);
            assert_eq!(viewer.browse.menu(), Some(Page::Home));
        }
        viewer.browse.show(library(30), Timestamp::UNIX_EPOCH, 1);
        assert_eq!(viewer.browse.menu(), None);
    }

    #[test]
    fn a_stuck_button_does_not_drive_the_page() {
        let mut viewer = Viewer::of(200);
        let now = viewer.now;
        viewer.browse.press(PAD, Button::Down, now);
        viewer.now += Duration::from_secs(5);
        let row = viewer.browse.row();
        for _ in 0..10 {
            for button in [Button::Confirm, Button::Back, Button::Right] {
                assert_eq!(viewer.press(button), None);
            }
        }
        assert_eq!((viewer.browse.row(), viewer.browse.menu()), (row, None));
        let other = Device::Controller(1);
        assert!(
            viewer
                .browse
                .press(other, Button::Confirm, viewer.now)
                .is_some()
        );
    }

    #[test]
    fn presses_at_random_keep_the_focus_on_something() {
        const BUTTONS: [Button; 6] = [
            Button::Up,
            Button::Down,
            Button::Left,
            Button::Right,
            Button::Confirm,
            Button::Back,
        ];
        let mut viewer = Viewer::of(60);
        let mut state = 1_u32;
        for _ in 0..20_000 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let draw = (state >> 16) as usize;
            let wish = viewer.press(BUTTONS[draw % BUTTONS.len()]);
            if draw.is_multiple_of(97) {
                let titles = draw % 61;
                viewer
                    .browse
                    .show(library(titles), Timestamp::UNIX_EPOCH, draw as u64);
            }
            let browse = &viewer.browse;
            match wish {
                Some(Wish::Open(_) | Wish::GoOn(_)) => assert_eq!(browse.menu(), None),
                Some(Wish::Leave) => assert_eq!(browse.page(), Page::Home),
                None => {}
            }
            if browse.menu().is_none() {
                let row = &browse.rows()[browse.row()];
                assert!(browse.column(browse.row()) < row.items.len());
            }
        }
    }
}
