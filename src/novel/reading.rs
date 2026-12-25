//! What the reader of a novel sees and does, without Qt nor the text itself: the
//! pages on the screen, the way through them, and what is over them.

use hearth_controller::buttons::{Button, Repeat};
use hearth_design::navigation::Direction;
use hearth_novel::epub::Entry;
use hearth_novel::place::Lengths;
use jiff::Timestamp;

use super::text::{Setting, Sheets, Text};
use super::{Outline, PAGES, Part, Sight};
use crate::reading::{Beside, Paged, Wish};
use crate::shelf::{Book, Progress, Spot};
use crate::state::Request;

/// How many times the pages can be turned back from where a book is opened.
const MIDDLE: usize = 1 << 24;
/// How many spreads a direction held for long goes through at once, and how many
/// entries of the contents.
const LONG_STEP: usize = 5;
/// What the text settings take of a wide screen.
const PANEL: f64 = 1.0 / 3.0;

/// What the controls hold, from the first to the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// Where the reader is in the book, over the others.
    Position,
    Previous,
    Next,
    Contents,
    Text,
}

/// What is over the pages, with what has the focus in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Over {
    Controls(Control),
    Contents(usize),
    Text(Setting),
    /// The last page is turned.
    End,
}

/// Where the pages are to be opened once they are laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Goal {
    /// One of [`PAGES`].
    Share(usize),
    Spot(Spot),
    /// An entry of the contents.
    Entry(usize),
    LastPage(usize),
}

/// A page that is seen, by its side of the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    pub sight: Sight,
    pub x: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug)]
pub struct Novel {
    pub book: Book,
    outline: Outline,
    text: Text,
    /// Whether two pages may be side by side.
    pairs: bool,
    has_previous: bool,
    has_next: bool,
    screen: (f64, f64),
    /// How many pixels of the screen there are in each of the view.
    density: f64,
    sheets: Sheets,
    /// That of the last pages that were asked for.
    layout: Request,
    parts: Vec<Option<Part>>,
    /// What was seen before other pages were asked for, until they are there.
    before: Vec<Seen>,
    /// The part that is read, and the first character that is seen.
    part: usize,
    character: usize,
    goal: Option<Goal>,
    /// Changes by one for each spread that is turned.
    turned: usize,
    over: Option<Over>,
    /// Where the reader is was kept before it was known how much of the book it is.
    is_owed: bool,
    wishes: Vec<Wish>,
}

impl Novel {
    /// Opens a book where it was left; at its start once it is finished.
    pub fn new(
        book: Book,
        outline: Outline,
        text: Text,
        pairs: bool,
        (screen, density): ((f64, f64), f64),
    ) -> Self {
        let goal = match book.progress {
            Progress { finished: true, .. } => None,
            Progress {
                spot: Some(spot), ..
            } => Some(Goal::Spot(spot)),
            Progress { page: 0, .. } => None,
            Progress { page, .. } => Some(Goal::Share(page)),
        };
        let mut novel = Self {
            book,
            outline,
            text,
            pairs,
            has_previous: false,
            has_next: false,
            screen,
            density,
            sheets: Sheets::default(),
            layout: 0,
            parts: Vec::new(),
            before: Vec::new(),
            part: 0,
            character: 0,
            goal,
            turned: MIDDLE,
            over: None,
            is_owed: false,
            wishes: Vec::new(),
        };
        if let Some(Goal::Spot(spot)) = novel.goal {
            novel.part = novel.known_part(spot.part);
        }
        novel.arrange();
        novel
    }

    fn known_part(&self, part: u32) -> usize {
        let part = usize::try_from(part).unwrap_or(usize::MAX);
        part.min(self.outline.parts.saturating_sub(1))
    }

    /// That of the part of the screen where the pages are.
    fn view_width(&self) -> f64 {
        let has_panel = self.is_text_beside() && matches!(self.over, Some(Over::Text(_)));
        self.screen.0 * if has_panel { 1.0 - PANEL } else { 1.0 }
    }

    /// Asks for the pages anew, if they change.
    fn arrange(&mut self) {
        let view = (self.view_width(), self.screen.1);
        let sheets = Sheets::new(&self.text, view, self.density, self.pairs);
        if sheets != self.sheets {
            self.lay_on(sheets);
        }
    }

    /// Has all the pages laid out again, as after a drive came back.
    pub fn lay(&mut self) {
        self.lay_on(self.sheets);
    }

    fn lay_on(&mut self, sheets: Sheets) {
        self.before = self.seen(self.turned);
        self.sheets = sheets;
        self.parts = vec![None; self.outline.parts];
        self.wishes.push(Wish::Lay(sheets, self.part));
    }

    /// Whether all the pages are known.
    pub fn is_whole(&self) -> bool {
        self.parts.iter().all(Option::is_some)
    }

    /// The number of the layout that was asked for last.
    pub fn expect(&mut self, layout: Request) {
        self.layout = layout;
    }

    pub fn learn(&mut self, layout: Request, part: usize, told: Part) {
        if layout != self.layout {
            return;
        }
        if let Some(known) = self.parts.get_mut(part) {
            *known = Some(told);
        }
        self.settle();
        if self.spread().is_some() {
            self.before.clear();
        }
        if self.is_owed && self.is_whole() {
            self.mark();
        }
    }

    /// Goes where the reader wants to be, once it is known.
    fn settle(&mut self) {
        let place = match self.goal {
            None => return,
            Some(Goal::Share(page)) => {
                let share = page as f64 / (PAGES - 1) as f64;
                self.lengths().map(|lengths| lengths.at(share))
            }
            Some(Goal::Spot(spot)) => {
                let part = self.known_part(spot.part);
                self.known(part).map(|it| (part, spot.character(it.length)))
            }
            Some(Goal::Entry(entry)) => self.place_of(entry),
            Some(Goal::LastPage(part)) => {
                let last = self.known(part).and_then(|it| it.starts.last());
                last.map(|last| (part, *last))
            }
        };
        if let Some((part, character)) = place {
            let is_moved = matches!(self.goal, Some(Goal::Entry(_) | Goal::LastPage(_)));
            self.goal = None;
            (self.part, self.character) = (part, character);
            if is_moved {
                self.mark();
            }
        }
    }

    fn known(&self, part: usize) -> Option<&Part> {
        self.parts.get(part)?.as_ref()
    }

    /// How long each part is, once the book is counted.
    fn lengths(&self) -> Option<Lengths> {
        let lengths = self.parts.iter().map(|part| Some(part.as_ref()?.length));
        lengths.collect::<Option<_>>().map(Lengths)
    }

    /// The part and the character where an entry of the contents leads.
    fn place_of(&self, entry: usize) -> Option<(usize, usize)> {
        let part = self.outline.contents.get(entry)?.part;
        let mut entries = self.known(part)?.entries.iter();
        let (_, character) = entries.find(|(index, _)| *index == entry)?;
        Some((part, *character))
    }

    /// The page that a character is on, in its part.
    fn page_of(&self, part: usize, character: usize) -> Option<usize> {
        let starts = &self.known(part)?.starts;
        let after = starts.partition_point(|start| *start <= character);
        Some(after.saturating_sub(1))
    }

    /// The number of a page of a part in the whole book, from 0.
    fn number(&self, part: usize, page: usize) -> Option<usize> {
        let before = self.parts.get(..part)?.iter();
        let before = before.map(|part| Some(part.as_ref()?.starts.len()));
        Some(before.sum::<Option<usize>>()? + page)
    }

    /// The spread that is seen: its part, and its first page there.
    fn spread(&self) -> Option<(usize, usize)> {
        if self.goal.is_some() {
            return None;
        }
        let page = self.page_of(self.part, self.character)?;
        Some((self.part, page - page % self.sheets.columns))
    }

    /// The spread before one, or after it, as far as it is known.
    fn beside(&self, (part, page): (usize, usize), forward: bool) -> Option<(usize, usize)> {
        let columns = self.sheets.columns;
        if forward {
            if page + columns < self.known(part)?.starts.len() {
                return Some((part, page + columns));
            }
            self.known(part + 1).map(|_| (part + 1, 0))
        } else if let Some(before) = page.checked_sub(columns) {
            Some((part, before))
        } else {
            let part = part.checked_sub(1)?;
            let last = self.known(part)?.starts.len().checked_sub(1)?;
            Some((part, last - last % columns))
        }
    }

    // What is seen.

    pub fn text(&self) -> &Text {
        &self.text
    }

    pub fn sheets(&self) -> &Sheets {
        &self.sheets
    }

    pub fn contents(&self) -> &[Entry] {
        &self.outline.contents
    }

    pub fn over(&self) -> Option<Over> {
        self.over
    }

    pub fn turned(&self) -> usize {
        self.turned
    }

    /// The pages of the spread that is seen, or of the one before or after it, by
    /// the times that the pages were turned.
    pub fn seen(&self, turned: usize) -> Vec<Seen> {
        let spread = self.spread().and_then(|spread| {
            if turned == self.turned {
                Some(spread)
            } else if turned == self.turned + 1 {
                self.beside(spread, true)
            } else if turned + 1 == self.turned {
                self.beside(spread, false)
            } else {
                None
            }
        });
        let Some((part, first)) = spread else {
            return if turned == self.turned {
                self.before.clone()
            } else {
                Vec::new()
            };
        };
        let count = self.known(part).map_or(0, |it| it.starts.len());
        // One that is alone, as a cover, is at the middle.
        let x = if count == 1 {
            (self.view_width() - self.sheets.width) / 2.0
        } else {
            self.sheets.x
        };
        let pages = (first..count).take(self.sheets.columns).enumerate();
        let pages = pages.map(|(column, page)| Seen {
            sight: Sight {
                layout: self.layout,
                part,
                page,
            },
            x: x.round() + column as f64 * self.sheets.width,
            width: self.sheets.width,
            height: self.sheets.height,
        });
        pages.collect()
    }

    /// The first page that is seen, the last, and how many there are, from 1, once
    /// the book is counted.
    pub fn numbers(&self) -> Option<(usize, usize, usize)> {
        let (part, page) = self.spread()?;
        let count = self.parts.iter().map(|it| Some(it.as_ref()?.starts.len()));
        let count = count.sum::<Option<usize>>()?;
        let first = self.number(part, page)?;
        let left = self.known(part)?.starts.len() - page;
        Some((first + 1, first + left.min(self.sheets.columns), count))
    }

    /// The entry of the contents that the reader is in.
    pub fn chapter(&self) -> Option<usize> {
        let (part, page) = self.spread()?;
        let last = page + self.sheets.columns - 1;
        let is_before = |entry: &usize| {
            let place = self.place_of(*entry);
            place.is_some_and(|(its_part, character)| {
                let page = self.page_of(its_part, character);
                its_part < part || its_part == part && page.is_some_and(|page| page <= last)
            })
        };
        (0..self.outline.contents.len()).rev().find(is_before)
    }

    /// The number of the page where an entry of the contents is, from 1.
    pub fn page_of_entry(&self, entry: usize) -> Option<usize> {
        let (part, character) = self.place_of(entry)?;
        Some(self.number(part, self.page_of(part, character)?)? + 1)
    }

    /// How many pages of the chapter come after those that are seen.
    pub fn pages_left(&self) -> Option<usize> {
        let (_, last, count) = self.numbers()?;
        let after = self.page_of_entry(self.chapter()? + 1);
        Some(after.unwrap_or(count + 1).saturating_sub(last + 1))
    }

    /// The controls that have something to do, but the first, in their order.
    pub fn buttons(&self) -> Vec<Control> {
        [
            (Control::Previous, self.has_previous),
            (Control::Next, self.has_next),
            (Control::Contents, !self.outline.contents.is_empty()),
            (Control::Text, true),
        ]
        .into_iter()
        .filter_map(|(control, is_there)| is_there.then_some(control))
        .collect()
    }

    /// Whether the settings of the text are beside it, and not over it.
    pub fn is_text_beside(&self) -> bool {
        self.screen.0 > self.screen.1
    }

    // What the reader does.

    fn mark(&mut self) {
        let Some((part, page)) = self.spread() else {
            return;
        };
        let length = self.known(part).map_or(0, |it| it.length);
        let is_last = part + 1 == self.outline.parts && self.beside((part, page), true).is_none();
        let lengths = self.lengths();
        self.is_owed = lengths.is_none();
        let share = lengths.map(|lengths| lengths.fraction(part, self.character));
        self.book.progress = Progress {
            page: match share {
                _ if is_last => PAGES - 1,
                Some(share) => (share * (PAGES - 1) as f64) as usize,
                None => self.book.progress.page,
            },
            finished: is_last,
            at: Some(Timestamp::now()),
            spot: Some(Spot::new(part, self.character, length)),
        };
        self.wishes.push(Wish::Mark(self.book.progress));
    }

    fn show(&mut self, (part, page): (usize, usize)) {
        let start = self.known(part).and_then(|it| it.starts.get(page));
        if let Some(start) = start.copied() {
            (self.part, self.character) = (part, start);
            self.mark();
        }
    }

    fn open_controls(&mut self) {
        self.over = Some(Over::Controls(Control::Position));
    }

    /// Closes what is over the pages.
    fn uncover(&mut self) {
        self.over = None;
        self.arrange();
    }

    /// Opens an entry of the contents.
    fn go_to(&mut self, entry: usize) {
        if entry < self.outline.contents.len() {
            self.goal = Some(Goal::Entry(entry));
            self.before.clear();
            // Far from where it was: the pages do not slide.
            self.turned += LONG_STEP;
            self.uncover();
            self.settle();
        }
    }

    fn change(&mut self, setting: Setting, forward: bool, turns: bool) {
        let before = self.text;
        self.text.change(setting, forward, turns);
        if self.text != before {
            self.wishes.push(Wish::KeepText(self.text));
            self.arrange();
        }
    }

    fn act(&mut self, control: Control) {
        match control {
            Control::Position => self.uncover(),
            Control::Previous => self.wishes.push(Wish::Open(Beside::Previous)),
            Control::Next => self.wishes.push(Wish::Open(Beside::Next)),
            Control::Contents => {
                self.over = Some(Over::Contents(self.chapter().unwrap_or_default()));
            }
            Control::Text => {
                self.over = Some(Over::Text(Setting::Size));
                self.arrange();
            }
        }
    }

    /// How many spreads there are, and which one is seen, once the book is counted:
    /// each part starts on a new one.
    pub fn spreads(&self) -> Option<(usize, usize)> {
        let (part, page) = self.spread()?;
        let columns = self.sheets.columns;
        let counts = self.parts.iter();
        let counts = counts.map(|it| Some(it.as_ref()?.starts.len().div_ceil(columns)));
        let counts = counts.collect::<Option<Vec<usize>>>()?;
        let before: usize = counts.iter().take(part).sum();
        Some((before + page / columns, counts.iter().sum()))
    }

    /// The numbers, from 1, of the first page of a spread.
    pub fn number_of_spread(&self, spread: usize) -> Option<usize> {
        let (part, page) = self.at_spread(spread)?;
        Some(self.number(part, page)? + 1)
    }

    fn at_spread(&self, mut spread: usize) -> Option<(usize, usize)> {
        for (index, part) in self.parts.iter().enumerate() {
            let count = part.as_ref()?.starts.len().div_ceil(self.sheets.columns);
            if spread < count {
                return Some((index, spread * self.sheets.columns));
            }
            spread -= count;
        }
        None
    }

    fn seek(&mut self, forward: bool, step: usize) {
        if let Some((spread, count)) = self.spreads() {
            self.seek_to(if forward {
                (spread + step).min(count - 1)
            } else {
                spread.saturating_sub(step)
            });
        }
    }

    fn press_pages(&mut self, button: Button) {
        match button {
            Button::Back => self.wishes.push(Wish::Leave),
            Button::Menu | Button::Context | Button::Action | Button::Up | Button::Down => {
                self.open_controls();
            }
            Button::Confirm | Button::Next | Button::Right => self.turn(true),
            Button::Previous | Button::Left => self.turn(false),
            Button::LeftTrigger => self.change(Setting::Size, false, false),
            Button::RightTrigger => self.change(Setting::Size, true, false),
        }
    }

    fn press_end(&mut self, button: Button) {
        match button {
            Button::Confirm | Button::Next => self.go_on(),
            Button::Back => self.wishes.push(Wish::Leave),
            Button::Up | Button::Previous | Button::Left => self.come_back(),
            _ => {}
        }
    }

    fn press_controls(&mut self, control: Control, button: Button, step: usize) {
        let buttons = self.buttons();
        let index = buttons.iter().position(|it| *it == control);
        match (button, index) {
            (Button::Back | Button::Menu | Button::Context | Button::Action, _) => self.uncover(),
            (Button::Down, None) => {
                // On what every novel has.
                self.over = Some(Over::Controls(Control::Text));
            }
            (Button::Up, Some(_)) => self.open_controls(),
            (Button::Up | Button::Down, _) => self.uncover(),
            (Button::Left | Button::Right, None) => self.seek(button == Button::Right, step),
            (Button::Left | Button::Right, Some(index)) => {
                let next = if button == Button::Right {
                    index.checked_add(1)
                } else {
                    index.checked_sub(1)
                };
                if let Some(next) = next.and_then(|next| buttons.get(next)) {
                    self.over = Some(Over::Controls(*next));
                }
            }
            (Button::Next, _) => self.seek(true, LONG_STEP),
            (Button::Previous, _) => self.seek(false, LONG_STEP),
            (Button::Confirm, _) => self.act(control),
            (Button::LeftTrigger | Button::RightTrigger, _) => {}
        }
    }

    fn press_contents(&mut self, focus: usize, button: Button) {
        let last = self.outline.contents.len().saturating_sub(1);
        let next = match button {
            Button::Back | Button::Menu | Button::Context | Button::Action => {
                return self.uncover();
            }
            Button::Confirm => return self.go_to(focus),
            Button::Up => focus.checked_sub(1),
            Button::Down => Some(focus + 1).filter(|next| *next <= last),
            Button::Previous => (focus > 0).then(|| focus.saturating_sub(LONG_STEP)),
            Button::Next => (focus < last).then(|| (focus + LONG_STEP).min(last)),
            _ => return,
        };
        match next {
            Some(next) => self.over = Some(Over::Contents(next)),
            None => self.wishes.push(Wish::Nudge(
                if matches!(button, Button::Up | Button::Previous) {
                    Direction::Up
                } else {
                    Direction::Down
                },
            )),
        }
    }

    fn press_text(&mut self, setting: Setting, button: Button) {
        let at = Setting::ALL.iter().position(|it| *it == setting);
        let at = at.unwrap_or_default();
        let next = match button {
            Button::Back | Button::Menu | Button::Context | Button::Action => {
                return self.uncover();
            }
            Button::Confirm => return self.change(setting, true, true),
            Button::Left | Button::Right => {
                return self.change(setting, button == Button::Right, false);
            }
            Button::Up => at.checked_sub(1),
            Button::Down => at.checked_add(1),
            _ => return,
        };
        match next.and_then(|next| Setting::ALL.get(next)) {
            Some(next) => self.over = Some(Over::Text(*next)),
            None => self.wishes.push(Wish::Nudge(if button == Button::Up {
                Direction::Up
            } else {
                Direction::Down
            })),
        }
    }
}

impl Paged for Novel {
    fn book(&self) -> &Book {
        &self.book
    }

    fn link(&mut self, has_previous: bool, has_next: bool) {
        (self.has_previous, self.has_next) = (has_previous, has_next);
    }

    fn take_wishes(&mut self) -> Vec<Wish> {
        std::mem::take(&mut self.wishes)
    }

    fn press(&mut self, button: Button) {
        match self.over {
            None => self.press_pages(button),
            Some(Over::End) => self.press_end(button),
            Some(Over::Controls(control)) => self.press_controls(control, button, 1),
            Some(Over::Contents(focus)) => self.press_contents(focus, button),
            Some(Over::Text(setting)) => self.press_text(setting, button),
        }
    }

    fn repeat(&mut self, Repeat { button, long }: Repeat) {
        match self.over {
            // Another book is only opened by a button that is pressed for it.
            Some(Over::End) => {}
            Some(Over::Controls(control)) => {
                self.press_controls(control, button, if long { LONG_STEP } else { 1 });
            }
            _ => self.press(button),
        }
    }

    fn release(&mut self, _: Button) {}

    fn resize(&mut self, screen: (f64, f64), density: f64) {
        (self.screen, self.density) = (screen, density);
        self.arrange();
    }

    /// The buttons of the controls by their column; an entry of the contents, or a
    /// setting of the text, by its column too, which the row 1 takes back by a step.
    fn choose(&mut self, row: usize, column: usize) {
        match self.over {
            None => {}
            Some(Over::End) if column == 0 => self.go_on(),
            Some(Over::End) => self.leave(),
            Some(Over::Controls(_)) => {
                if let Some(control) = self.buttons().get(column).copied() {
                    self.act(control);
                }
            }
            Some(Over::Contents(_)) => self.go_to(column),
            Some(Over::Text(_)) => {
                if let Some(setting) = Setting::ALL.get(column).copied() {
                    self.over = Some(Over::Text(setting));
                    self.change(setting, row == 0, true);
                }
            }
        }
    }

    fn go_aside(&mut self, right: bool) {
        self.turn(right);
    }

    fn turn(&mut self, forward: bool) {
        let Some(spread) = self.spread() else {
            return;
        };
        let (part, _) = spread;
        if let Some(next) = self.beside(spread, forward) {
            if forward {
                self.turned += 1;
            } else {
                self.turned -= 1;
            }
            self.show(next);
        } else if forward && part + 1 >= self.outline.parts {
            self.over = Some(Over::End);
        } else if forward {
            // It is laid out in a moment.
            (self.part, self.character) = (part + 1, 0);
            self.turned += 1;
        } else if part == 0 {
            self.wishes.push(Wish::Nudge(Direction::Left));
        } else {
            self.goal = Some(Goal::LastPage(part - 1));
            self.turned -= 1;
        }
    }

    fn toggle_controls(&mut self) {
        match self.over {
            None => self.open_controls(),
            Some(Over::End) => {}
            Some(_) => self.uncover(),
        }
    }

    fn seek_to(&mut self, spread: usize) {
        let before = self.spread();
        if let Some(place) = self.at_spread(spread)
            && before != Some(place)
        {
            self.turned += LONG_STEP;
            self.show(place);
        }
    }

    fn come_back(&mut self) {
        self.over = None;
    }

    fn leave(&mut self) {
        match self.over {
            None => {}
            Some(Over::Contents(_) | Over::Text(_)) => self.uncover(),
            Some(Over::Controls(_) | Over::End) => self.wishes.push(Wish::Leave),
        }
    }

    fn go_on(&mut self) {
        self.wishes.push(if self.has_next {
            Wish::Open(Beside::Next)
        } else {
            Wish::Leave
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::naming::Name;
    use crate::shelf::Key;

    const TELEVISION: (f64, f64) = (1920.0, 1080.0);

    fn novel(progress: Progress) -> Novel {
        let key = Key {
            shelf: 0,
            id: "book".to_owned(),
        };
        let book = Book {
            series: key.clone(),
            key,
            series_title: String::new(),
            name: Name::default(),
            pages: PAGES,
            progress,
        };
        let entry = |title: &str, part, anchor: Option<&str>| Entry {
            title: title.to_owned(),
            part,
            anchor: anchor.map(str::to_owned),
            depth: 0,
        };
        let outline = Outline {
            parts: 3,
            contents: vec![
                entry("One", 0, None),
                entry("Two", 1, None),
                entry("Three", 1, Some("three")),
                entry("Four", 2, None),
            ],
        };
        let mut novel = Novel::new(book, outline, Text::default(), true, (TELEVISION, 1.0));
        novel.expect(1);
        novel
    }

    /// Three parts of 1, 5 and 2 pages, of 100 characters each.
    fn part(index: usize) -> Part {
        let pages = [1, 5, 2][index];
        Part {
            starts: (0..pages).map(|page| page * 100).collect(),
            length: pages * 100,
            entries: match index {
                1 => vec![(1, 0), (2, 230)],
                0 => vec![(0, 0)],
                _ => vec![(3, 0)],
            },
        }
    }

    fn laid(progress: Progress) -> Novel {
        let mut novel = novel(progress);
        for index in 0..3 {
            novel.learn(1, index, part(index));
        }
        novel
    }

    fn pages(novel: &Novel, turned: usize) -> Vec<(usize, usize)> {
        let seen = novel.seen(turned).into_iter();
        seen.map(|it| (it.sight.part, it.sight.page)).collect()
    }

    fn marks(novel: &mut Novel) -> Vec<Progress> {
        let wishes = novel.take_wishes().into_iter();
        wishes
            .filter_map(|wish| match wish {
                Wish::Mark(progress) => Some(progress),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_pages_follow_one_another_from_a_part_to_the_next() {
        let mut novel = laid(Progress::default());
        assert!(marks(&mut novel).is_empty());
        assert_eq!(novel.numbers(), Some((1, 1, 8)));
        let mut seen = Vec::new();
        while novel.over().is_none() {
            let now = novel.turned();
            let next = pages(&novel, now + 1);
            seen.push(pages(&novel, now));
            novel.turn(true);
            if novel.over().is_none() {
                assert_eq!(pages(&novel, novel.turned()), next);
            }
        }
        assert_eq!(
            seen,
            [
                vec![(0, 0)],
                vec![(1, 0), (1, 1)],
                vec![(1, 2), (1, 3)],
                vec![(1, 4)],
                vec![(2, 0), (2, 1)],
            ]
        );
        let marks = marks(&mut novel);
        assert_eq!(
            marks.iter().map(|it| it.page).collect::<Vec<_>>(),
            [125, 375, 625, PAGES - 1]
        );
        assert!(marks.last().is_some_and(|last| last.finished));
        novel.come_back();
        novel.turn(false);
        assert_eq!(pages(&novel, novel.turned()), [(1, 4)]);
    }

    #[test]
    fn a_book_is_opened_where_it_was_left() {
        let spot = Some(Spot::new(1, 200, 500));
        let left = Progress {
            page: 375,
            spot,
            ..Progress::default()
        };
        let mut novel = novel(left);
        assert_eq!(novel.take_wishes(), [Wish::Lay(*novel.sheets(), 1)]);
        assert!(novel.seen(novel.turned()).is_empty());
        novel.learn(1, 1, part(1));
        // It can be read before the rest is counted.
        assert_eq!(pages(&novel, novel.turned()), [(1, 2), (1, 3)]);
        assert_eq!(novel.numbers(), None);
        novel.turn(true);
        assert_eq!(marks(&mut novel).last().map(|it| it.page), Some(375));
        // The next part is waited for.
        novel.turn(true);
        assert!(pages(&novel, novel.turned()).is_empty());
        novel.learn(1, 2, part(2));
        assert_eq!(pages(&novel, novel.turned()), [(2, 0), (2, 1)]);
        novel.learn(1, 0, part(0));
        assert_eq!(novel.numbers(), Some((7, 8, 8)));

        // A server that only tells how far it is.
        let told = Progress { spot: None, ..left };
        let novel = laid(told);
        assert_eq!(pages(&novel, novel.turned()), [(1, 2), (1, 3)]);
    }

    #[test]
    fn other_settings_keep_the_place() {
        let mut novel = laid(Progress::default());
        novel.go_to(2);
        assert_eq!(pages(&novel, novel.turned()), [(1, 2), (1, 3)]);
        novel.take_wishes();
        novel.press(Button::RightTrigger);
        let wishes = novel.take_wishes();
        assert!(matches!(wishes[..], [Wish::KeepText(_), Wish::Lay(_, 1)]));
        novel.expect(2);
        // From the layout before.
        novel.learn(1, 1, part(1));
        // It stays to be seen until then.
        let seen = novel.seen(novel.turned());
        assert!(!seen.is_empty() && seen.iter().all(|it| it.sight.layout == 1));
        let starts = (0..10).map(|page| page * 50).collect();
        let larger = Part { starts, ..part(1) };
        novel.learn(2, 1, larger);
        assert_eq!(pages(&novel, novel.turned()), [(1, 4), (1, 5)]);
    }

    #[test]
    fn the_contents_tell_where_the_reader_is() {
        let mut novel = laid(Progress::default());
        assert_eq!((novel.chapter(), novel.pages_left()), (Some(0), Some(0)));
        novel.turn(true);
        assert_eq!((novel.chapter(), novel.pages_left()), (Some(1), Some(0)));
        novel.turn(true);
        assert_eq!((novel.chapter(), novel.pages_left()), (Some(2), Some(1)));
        assert_eq!(novel.page_of_entry(3), Some(7));
        assert_eq!(novel.spreads(), Some((2, 5)));
        assert_eq!(novel.number_of_spread(4), Some(7));
        novel.press(Button::Menu);
        novel.press(Button::Down);
        novel.press(Button::Left);
        novel.press(Button::Confirm);
        assert_eq!(novel.over(), Some(Over::Contents(2)));
        novel.press(Button::Down);
        novel.press(Button::Confirm);
        assert_eq!(novel.over(), None);
        assert_eq!(pages(&novel, novel.turned()), [(2, 0), (2, 1)]);
    }

    #[test]
    fn a_finger_only_leaves_a_book_from_what_is_over_it() {
        let mut novel = laid(Progress::default());
        novel.take_wishes();
        novel.leave();
        novel.choose(0, 0);
        assert!(novel.take_wishes().is_empty());
        novel.toggle_controls();
        novel.leave();
        assert_eq!(novel.take_wishes(), [Wish::Leave]);
        novel.choose(0, 1);
        assert_eq!(novel.over(), Some(Over::Text(Setting::Size)));
        novel.take_wishes();
        novel.leave();
        assert!(novel.over().is_none());
        assert!(!novel.take_wishes().contains(&Wish::Leave));
    }
}
