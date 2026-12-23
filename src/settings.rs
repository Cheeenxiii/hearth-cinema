//! The settings of a viewer: what each one is set to, and the list where they
//! choose another value.

use hearth_controller::buttons::Button;

use crate::language::{self, Language, Names};
use crate::library::Library;
use crate::preferences::{Preferences, Size};
use crate::tracks::{List, TastedSubtitles};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Voices,
    Subtitles,
    SubtitlesSize,
}

impl Setting {
    /// From the top to the bottom of the page.
    pub const ALL: [Self; 3] = [Self::Voices, Self::Subtitles, Self::SubtitlesSize];
}

/// What the viewer has done on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Done {
    /// A preference has changed.
    Preferred,
    /// They want another account.
    LeftAccount,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// The voices in which the film was made.
    Original,
    NoSubtitles,
    Language(Language),
    Size(Size),
}

/// The values of a setting, as a list.
#[derive(Debug)]
pub struct Values {
    pub setting: Setting,
    pub values: Vec<Value>,
    /// How many are close to the viewer. They come first, and the others by
    /// name.
    pub close: usize,
    /// The one that has the focus.
    pub row: usize,
}

/// More would hide the other languages.
const MOST_CLOSE: usize = 4;

#[derive(Debug, Default)]
pub struct Settings {
    pub preferences: Preferences,
    /// The language of the console.
    console: Option<Language>,
    names: Names,
    row: usize,
    values: Option<Values>,
}

impl Settings {
    pub fn new(console: Option<Language>, names: Names) -> Self {
        Self {
            console,
            names,
            ..Self::default()
        }
    }

    pub fn console(&self) -> Option<&Language> {
        self.console.as_ref()
    }

    pub fn names(&self) -> &Names {
        &self.names
    }

    /// The setting that has the focus, in [`Setting::ALL`]. The line after them
    /// changes the account.
    pub fn row(&self) -> usize {
        self.row
    }

    /// The list that is open.
    pub fn values(&self) -> Option<&Values> {
        self.values.as_ref()
    }

    pub fn value(&self, setting: Setting) -> Value {
        let Preferences {
            taste,
            subtitles_size,
        } = &self.preferences;
        let named = |list, language: &Language| Value::Language(language.offered_as(list));
        match setting {
            Setting::Voices => taste
                .voices
                .as_ref()
                .map_or(Value::Original, |liked| named(List::Voices, liked)),
            Setting::Subtitles => match &taste.subtitles {
                TastedSubtitles::None => None,
                TastedSubtitles::Console => self.console(),
                TastedSubtitles::In(liked) => Some(liked),
            }
            .map_or(Value::NoSubtitles, |liked| named(List::Subtitles, liked)),
            Setting::SubtitlesSize => Value::Size(*subtitles_size),
        }
    }

    /// Opens the list of the setting that has the focus, or takes the value
    /// that has it there.
    pub fn confirm(&mut self, library: &Library) -> Option<Done> {
        let Some(mut list) = self.values.take() else {
            let Some(setting) = Setting::ALL.get(self.row) else {
                return Some(Done::LeftAccount);
            };
            // What they like is not known yet.
            if !library.viewer.id.is_empty() {
                self.values = Some(self.list(*setting, library));
            }
            return None;
        };
        let value = list.values.swap_remove(list.row);
        let is_new = value != self.value(list.setting);
        if is_new {
            self.set(list.setting, value);
        }
        is_new.then_some(Done::Preferred)
    }

    /// Closes the list; false when none is open.
    pub fn back(&mut self) -> bool {
        self.values.take().is_some()
    }

    pub fn move_focus(&mut self, button: Button) {
        let (row, count) = match &mut self.values {
            Some(list) => (&mut list.row, list.values.len()),
            None => (&mut self.row, Setting::ALL.len() + 1),
        };
        match button {
            Button::Up => *row = row.saturating_sub(1),
            Button::Down => *row = (*row + 1).min(count - 1),
            _ => {}
        }
    }

    fn set(&mut self, setting: Setting, value: Value) {
        let Preferences {
            taste,
            subtitles_size,
        } = &mut self.preferences;
        match (setting, value) {
            (Setting::Voices, Value::Language(language)) => taste.voices = Some(language),
            (Setting::Voices, _) => taste.voices = None,
            (Setting::Subtitles, Value::Language(language)) => {
                taste.subtitles = TastedSubtitles::In(language);
            }
            (Setting::Subtitles, _) => taste.subtitles = TastedSubtitles::None,
            (Setting::SubtitlesSize, Value::Size(size)) => *subtitles_size = size,
            (Setting::SubtitlesSize, _) => {}
        }
    }

    fn list(&self, setting: Setting, library: &Library) -> Values {
        let (values, close) = match setting {
            Setting::Voices => self.languages(setting, List::Voices, Value::Original, library),
            Setting::Subtitles => {
                self.languages(setting, List::Subtitles, Value::NoSubtitles, library)
            }
            Setting::SubtitlesSize => (Size::ALL.map(Value::Size).to_vec(), Size::ALL.len()),
        };
        let current = self.value(setting);
        Values {
            row: values
                .iter()
                .position(|value| *value == current)
                .unwrap_or_default(),
            setting,
            values,
            close,
        }
    }

    /// The value for no language, the languages close to the viewer, and the
    /// others; how many come before the others.
    fn languages(
        &self,
        setting: Setting,
        list: List,
        none: Value,
        library: &Library,
    ) -> (Vec<Value>, usize) {
        let current = match self.value(setting) {
            Value::Language(current) => Some(current),
            _ => None,
        };
        let console = self.console().map(|console| console.offered_as(list));
        let mut close = Vec::new();
        for language in console.into_iter().chain(originals(library, list)) {
            if !close.contains(&language) && close.len() < MOST_CLOSE {
                close.push(language);
            }
        }
        let mut others = language::offered(list);
        others.retain(|language| !close.contains(language));
        // One that nothing here offers was chosen elsewhere.
        close.extend(current.filter(|it| !close.contains(it) && !others.contains(it)));
        self.names.sort(&mut others);
        let first = close.len() + 1;
        let languages = close.into_iter().chain(others).map(Value::Language);
        ([none].into_iter().chain(languages).collect(), first)
    }
}

/// The languages in which the films and the series were made, those of the most
/// of them first.
fn originals(library: &Library, list: List) -> Vec<Language> {
    let mut counts: Vec<(Language, usize)> = Vec::new();
    let made_in = library
        .titles
        .iter()
        .filter_map(|title| title.original_language.as_ref())
        .map(|language| language.offered_as(list));
    for language in made_in {
        match counts.iter_mut().find(|(known, _)| *known == language) {
            Some((_, count)) => *count += 1,
            None => counts.push((language, 1)),
        }
    }
    counts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    counts.into_iter().map(|(language, _)| language).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{self, Unknown};
    use crate::library::{Kind, Pictures, Title, Viewer, Watched};

    fn language(code: &str) -> Result<Value, Unknown> {
        Language::try_from(code.to_owned()).map(Value::Language)
    }

    fn library(originals: &[&str]) -> Library {
        let titles = originals.iter().map(|code| Title {
            id: String::new(),
            kind: Kind::Film,
            name: String::new(),
            year: None,
            synopsis: String::new(),
            genres: Vec::new(),
            length: None,
            added: None,
            watched: Watched::Never,
            pictures: Pictures::default(),
            original_language: Language::read(code),
            is_listed: false,
            on_drive: false,
            is_downloaded: false,
        });
        Library {
            titles: titles.collect(),
            viewer: Viewer {
                id: "sam".to_owned(),
                ..Viewer::default()
            },
            ..Library::default()
        }
    }

    fn french() -> Settings {
        let interface = language::interface(&["fr".to_owned()]);
        Settings::new(Language::read("fr-FR"), Names::of(interface))
    }

    fn open(settings: &mut Settings, setting: Setting, library: &Library) {
        while Setting::ALL[settings.row()] != setting {
            settings.move_focus(Button::Down);
        }
        settings.confirm(library);
    }

    #[test]
    fn the_languages_of_the_viewer_come_before_the_others() -> Result<(), Unknown> {
        let library = library(&["ja", "en", "en", "fr", "zh", "zh", "zh"]);
        let mut settings = french();
        open(&mut settings, Setting::Subtitles, &library);
        let list = settings.values().map(|list| &list.values[..list.close]);
        let close = [
            Value::NoSubtitles,
            language("fr")?,
            language("zh-Hans")?,
            language("en")?,
            language("ja")?,
        ];
        assert_eq!(list, Some(&close[..]));
        Ok(())
    }

    #[test]
    fn the_others_are_sorted_as_the_viewer_reads_them() -> Result<(), Unknown> {
        let mut settings = french();
        open(&mut settings, Setting::Voices, &library(&[]));
        let list = settings.values().map(|list| list.values.as_slice());
        let place = |code| {
            let language = language(code)?;
            Ok(list.and_then(|list| list.iter().position(|value| *value == language)))
        };
        // Grec, hébreu, hindi.
        assert!(place("el")? < place("he")?);
        assert!(place("he")? < place("hi")?);
        Ok(())
    }

    #[test]
    fn a_language_chosen_elsewhere_is_in_the_list() -> Result<(), Unknown> {
        let mut settings = french();
        settings.preferences.taste.voices = Some(Language::try_from("br".to_owned())?);
        open(&mut settings, Setting::Voices, &library(&[]));
        let focused = settings.values().map(|list| list.values[list.row].clone());
        assert_eq!(focused, Some(language("br")?));
        Ok(())
    }

    #[test]
    fn a_value_is_taken_or_left() -> Result<(), Unknown> {
        let library = library(&["ja"]);
        let mut settings = french();
        assert_eq!(settings.value(Setting::Subtitles), language("fr")?);
        open(&mut settings, Setting::Voices, &library);
        settings.move_focus(Button::Down);
        settings.move_focus(Button::Down);
        assert!(settings.back());
        assert!(!settings.back());
        assert_eq!(settings.value(Setting::Voices), Value::Original);

        open(&mut settings, Setting::Voices, &library);
        assert_eq!(settings.confirm(&library), None, "it is what it was");
        open(&mut settings, Setting::Voices, &library);
        settings.move_focus(Button::Down);
        settings.move_focus(Button::Down);
        assert_eq!(settings.confirm(&library), Some(Done::Preferred));
        assert!(settings.values().is_none());
        assert_eq!(settings.value(Setting::Voices), language("ja")?);
        Ok(())
    }
}
