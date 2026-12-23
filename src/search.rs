//! The page where the viewer looks for a title by its name or its genre: the
//! keys on the left, with some genres below them, and what is found on the
//! right.

use std::collections::BTreeMap;

use icu_normalizer::DecomposingNormalizerBorrowed;

use crate::buttons::Button;
use crate::library::{Library, Title};

/// How many letters are side by side.
const KEY_COLUMNS: usize = 6;
const LETTERS: &str = "abcdefghijklmnopqrstuvwxyz1234567890";
/// How many titles are side by side.
pub const COLUMNS: usize = 4;
const MOST_IDEAS: usize = 5;
/// Longer than what helps to find a title, in letters.
const LONGEST: usize = 30;
/// A genre is looked for from its third letter: before, it hides the titles.
const LEAST_OF_A_GENRE: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Space,
    Erase,
    Letter(char),
}

/// Where the focus is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Part {
    #[default]
    Keys,
    Ideas,
    Found,
}

#[derive(Debug)]
pub struct Search {
    text: String,
    part: Part,
    /// In [`Self::keys`].
    key: usize,
    /// The genres that the most titles have.
    ideas: Vec<String>,
    idea: usize,
    /// The places in [`Library::titles`].
    found: Vec<usize>,
    /// The one of these that has the focus, or gets it back.
    place: usize,
}

impl Default for Search {
    fn default() -> Self {
        Self {
            text: String::new(),
            part: Part::Keys,
            // The first letter.
            key: 2,
            ideas: Vec::new(),
            idea: 0,
            found: Vec::new(),
            place: 0,
        }
    }
}

impl Search {
    /// From the first to the last: the two wide keys, then the letters.
    pub fn keys() -> impl Iterator<Item = Key> {
        [Key::Space, Key::Erase]
            .into_iter()
            .chain(LETTERS.chars().map(Key::Letter))
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn part(&self) -> Part {
        self.part
    }

    pub fn key(&self) -> usize {
        self.key
    }

    pub fn ideas(&self) -> &[String] {
        &self.ideas
    }

    pub fn idea(&self) -> usize {
        self.idea
    }

    pub fn found(&self) -> &[usize] {
        &self.found
    }

    pub fn place(&self) -> usize {
        self.place
    }

    /// The library was `before`, and was read again.
    pub fn renew(&mut self, before: &Library, library: &Library) {
        let focused = self.found.get(self.place);
        let focused = focused.and_then(|&item| Some(before.titles.get(item)?.id.clone()));
        self.ideas = common_genres(library);
        self.idea = self.idea.min(self.ideas.len().saturating_sub(1));
        self.found = find(library, &self.text);
        self.place = self
            .found
            .iter()
            .position(|&item| Some(&library.titles[item].id) == focused.as_ref())
            .unwrap_or(self.place.min(self.found.len().saturating_sub(1)));
        self.leave_what_is_empty();
    }

    /// Whether nothing on the page is above the focus.
    pub fn is_at_top(&self) -> bool {
        match self.part {
            Part::Keys => self.key < 2,
            Part::Ideas => false,
            Part::Found => self.place < COLUMNS,
        }
    }

    /// Whether the key that has the focus acts again while it is held.
    pub fn repeats(&self) -> bool {
        self.part == Part::Keys && Self::keys().nth(self.key) == Some(Key::Erase)
    }

    /// Types, or gives the title that has the focus, for its page to open.
    pub fn confirm(&mut self, library: &Library) -> Option<String> {
        match self.part {
            Part::Found => {
                let item = *self.found.get(self.place)?;
                return Some(library.titles.get(item)?.id.clone());
            }
            Part::Ideas => {
                self.text.clone_from(self.ideas.get(self.idea)?);
            }
            Part::Keys => match Self::keys().nth(self.key)? {
                Key::Erase => {
                    self.text.pop();
                }
                _ if self.text.chars().count() >= LONGEST => {}
                Key::Space if self.text.is_empty() || self.text.ends_with(' ') => {}
                Key::Space => self.text.push(' '),
                Key::Letter(letter) => self.text.push(letter),
            },
        }
        self.found = find(library, &self.text);
        self.place = 0;
        None
    }

    pub fn move_focus(&mut self, button: Button) {
        match self.part {
            Part::Keys => self.move_among_keys(button),
            Part::Ideas => match button {
                Button::Up if self.idea == 0 => {
                    self.part = Part::Keys;
                    self.key = Self::keys().count() - KEY_COLUMNS;
                }
                Button::Up => self.idea -= 1,
                Button::Down => self.idea = (self.idea + 1).min(self.ideas.len() - 1),
                Button::Right => self.part = Part::Found,
                _ => {}
            },
            Part::Found => match button {
                Button::Left if self.place.is_multiple_of(COLUMNS) => self.part = Part::Keys,
                Button::Left => self.place -= 1,
                Button::Right if self.place % COLUMNS + 1 < COLUMNS => {
                    self.place = (self.place + 1).min(self.found.len() - 1);
                }
                Button::Up => self.place = self.place.checked_sub(COLUMNS).unwrap_or(self.place),
                // The last line may be shorter.
                Button::Down if self.place / COLUMNS < (self.found.len() - 1) / COLUMNS => {
                    self.place = (self.place + COLUMNS).min(self.found.len() - 1);
                }
                _ => {}
            },
        }
        self.leave_what_is_empty();
    }

    /// The two wide keys are above the letters, half of them each.
    fn move_among_keys(&mut self, button: Button) {
        let count = Self::keys().count();
        let Some(letter) = self.key.checked_sub(2) else {
            match button {
                Button::Left => self.key = 0,
                Button::Right if self.key == 0 => self.key = 1,
                Button::Right => self.part = Part::Found,
                Button::Down => self.key = 2 + self.key * KEY_COLUMNS / 2,
                _ => {}
            }
            return;
        };
        let column = letter % KEY_COLUMNS;
        match button {
            Button::Left if column > 0 => self.key -= 1,
            Button::Right if column + 1 < KEY_COLUMNS => self.key += 1,
            Button::Right => self.part = Part::Found,
            Button::Up if letter < KEY_COLUMNS => self.key = column * 2 / KEY_COLUMNS,
            Button::Up => self.key -= KEY_COLUMNS,
            Button::Down if self.key + KEY_COLUMNS < count => self.key += KEY_COLUMNS,
            Button::Down => {
                self.part = Part::Ideas;
                self.idea = 0;
            }
            _ => {}
        }
    }

    fn leave_what_is_empty(&mut self) {
        let is_empty = match self.part {
            Part::Keys => false,
            Part::Ideas => self.ideas.is_empty(),
            Part::Found => self.found.is_empty(),
        };
        if is_empty {
            self.part = Part::Keys;
        }
    }
}

fn common_genres(library: &Library) -> Vec<String> {
    let mut carriers = BTreeMap::<&str, usize>::new();
    for genre in library.titles.iter().flat_map(|title| &title.genres) {
        *carriers.entry(genre).or_default() += 1;
    }
    let mut genres: Vec<_> = carriers.into_iter().collect();
    genres.sort_by_key(|(_, count)| usize::MAX - count);
    genres.truncate(MOST_IDEAS);
    genres
        .into_iter()
        .map(|(genre, _)| genre.to_owned())
        .collect()
}

/// The titles that have a word that starts as `text`, those whose name starts
/// so first, then those of such a genre. Without a text, all of them, the last
/// added first.
fn find(library: &Library, text: &str) -> Vec<usize> {
    let text = words(text);
    if text.is_empty() {
        let mut all: Vec<_> = (0..library.titles.len()).collect();
        all.sort_by_key(|&item| std::cmp::Reverse(library.titles[item].added));
        return all;
    }
    let joined = text.replace(' ', "");
    let rank = |title: &Title| {
        let name = words(&title.name);
        // "Spider-Man" is also written in one word.
        if name.starts_with(&text) || name.replace(' ', "").starts_with(&joined) {
            Some(0)
        } else if has_word(&name, &text) {
            Some(1)
        } else {
            let mut genres = title.genres.iter().map(|genre| words(genre));
            let found = joined.chars().count() >= LEAST_OF_A_GENRE
                && genres.any(|genre| has_word(&genre, &text));
            found.then_some(2)
        }
    };
    let mut found: Vec<_> = library
        .titles
        .iter()
        .enumerate()
        .filter_map(|(item, title)| Some((rank(title)?, words(&title.name), item)))
        .collect();
    found.sort();
    found.into_iter().map(|(.., item)| item).collect()
}

/// Whether `text` starts a word, and goes on to the words after it.
fn has_word(name: &str, text: &str) -> bool {
    name.match_indices(text)
        .any(|(at, _)| at == 0 || name[..at].ends_with(' '))
}

/// The letters and the digits alone, without accents nor capitals, and a space
/// between the words.
fn words(text: &str) -> String {
    let mut words = String::with_capacity(text.len());
    for letter in DecomposingNormalizerBorrowed::new_nfkd().normalize_iter(text.chars()) {
        match letter {
            // The accents, now on their own, and the apostrophes.
            '\u{300}'..='\u{36f}' | '\'' | '’' => {}
            'œ' | 'Œ' => words.push_str("oe"),
            'æ' | 'Æ' => words.push_str("ae"),
            'ß' => words.push_str("ss"),
            letter if letter.is_alphanumeric() => words.extend(letter.to_lowercase()),
            _ if words.is_empty() || words.ends_with(' ') => {}
            _ => words.push(' '),
        }
    }
    words.truncate(words.trim_end().len());
    words
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{Kind, Pictures, Watched};

    fn library(titles: &[(&str, &str)]) -> Library {
        Library {
            titles: titles
                .iter()
                .map(|(name, genre)| Title {
                    id: (*name).to_owned(),
                    kind: Kind::Film,
                    name: (*name).to_owned(),
                    year: None,
                    synopsis: String::new(),
                    genres: vec![(*genre).to_owned()],
                    length: None,
                    added: None,
                    watched: Watched::Never,
                    pictures: Pictures::default(),
                    original_language: None,
                })
                .collect(),
            ..Library::default()
        }
    }

    fn films() -> Library {
        library(&[
            ("L’Été dernier", "Drame"),
            ("Le Cœur des hommes", "Comédie"),
            ("Spider-Man", "Action"),
            ("La Dernière Vague", "Drame"),
            ("Vaisseau spatial", "Science-fiction"),
            ("Action Man", "Comédie"),
        ])
    }

    fn found(library: &Library, text: &str) -> Vec<String> {
        let found = find(library, text).into_iter();
        found
            .map(|item| library.titles[item].name.clone())
            .collect()
    }

    fn search(library: &Library) -> Search {
        let mut search = Search::default();
        search.renew(&Library::default(), library);
        search
    }

    fn type_text(search: &mut Search, library: &Library, text: &str) {
        for letter in text.chars() {
            let key = Search::keys().position(|key| {
                key == match letter {
                    ' ' => Key::Space,
                    letter => Key::Letter(letter),
                }
            });
            search.key = key.unwrap_or_default();
            assert_eq!(search.confirm(library), None);
        }
    }

    #[test]
    fn a_title_is_found_without_its_accents_nor_its_signs() {
        let films = films();
        assert_eq!(found(&films, "lete"), ["L’Été dernier"]);
        assert_eq!(found(&films, "coeur"), ["Le Cœur des hommes"]);
        for text in ["spider man", "spiderm", "man"] {
            assert!(found(&films, text).contains(&"Spider-Man".to_owned()));
        }
        assert_eq!(found(&films, "xyz"), [""; 0]);
    }

    #[test]
    fn the_names_come_before_the_words_and_the_genres() {
        assert_eq!(
            found(&films(), "der"),
            ["La Dernière Vague", "L’Été dernier"]
        );
        assert_eq!(found(&films(), "action"), ["Action Man", "Spider-Man"]);
        // Too short for the genres.
        assert_eq!(found(&films(), "ac"), ["Action Man"]);
        assert_eq!(found(&films(), "Science-fiction"), ["Vaisseau spatial"]);
    }

    #[test]
    fn what_is_typed_is_found_at_once_and_can_be_erased() {
        let films = films();
        let mut search = search(&films);
        assert_eq!(search.found().len(), films.titles.len());
        type_text(&mut search, &films, " la  d");
        assert_eq!(search.text(), "la d");
        assert_eq!(search.found(), [3]);
        search.key = 1;
        assert!(search.repeats());
        for _ in 0..9 {
            search.confirm(&films);
        }
        assert_eq!(search.text(), "");
        assert_eq!(search.found().len(), films.titles.len());
    }

    #[test]
    fn the_focus_goes_from_the_keys_to_what_is_found_and_back() {
        let films = films();
        let mut search = search(&films);
        assert!(!search.is_at_top());
        search.move_focus(Button::Up);
        assert!(search.is_at_top());
        search.move_focus(Button::Down);
        for _ in 0..KEY_COLUMNS {
            search.move_focus(Button::Right);
        }
        assert_eq!(search.part(), Part::Found);
        search.move_focus(Button::Down);
        search.move_focus(Button::Right);
        search.move_focus(Button::Right);
        // The last line has two titles.
        assert_eq!(search.place(), 5);
        let title = films.titles[search.found()[5]].id.clone();
        assert_eq!(search.confirm(&films), Some(title));
        search.move_focus(Button::Left);
        search.move_focus(Button::Left);
        assert_eq!(search.part(), Part::Keys);
        assert_eq!(search.key(), 1 + KEY_COLUMNS);
    }

    #[test]
    fn a_genre_is_chosen_under_the_keys() {
        let films = films();
        let mut search = search(&films);
        for _ in 0..KEY_COLUMNS {
            search.move_focus(Button::Down);
        }
        assert_eq!(search.part(), Part::Ideas);
        assert_eq!(search.ideas()[..2], ["Comédie", "Drame"]);
        search.confirm(&films);
        assert_eq!(search.found().len(), 2);
        search.move_focus(Button::Up);
        assert_eq!(search.part(), Part::Keys);
    }

    #[test]
    fn nothing_found_leaves_the_focus_on_the_keys() {
        let films = films();
        let mut search = search(&films);
        type_text(&mut search, &films, "xyz");
        search.move_focus(Button::Right);
        search.key = 1;
        search.move_focus(Button::Right);
        assert_eq!(search.part(), Part::Keys);
    }

    #[test]
    fn the_focus_stays_on_its_title_when_the_library_is_read_again() {
        let films = films();
        let mut search = search(&films);
        type_text(&mut search, &films, "la");
        search.part = Part::Found;
        let more = library(&[("La Belle Équipe", ""), ("La Dernière Vague", "")]);
        search.renew(&films, &more);
        assert_eq!(
            more.titles[search.found()[search.place()]].id,
            "La Dernière Vague"
        );
        search.renew(&more, &Library::default());
        assert_eq!(search.part(), Part::Keys);
    }
}
