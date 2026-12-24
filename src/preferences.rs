//! What the viewer likes in every film, set here or on the server.

use std::collections::BTreeMap;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::language::Language;
use crate::library::{Library, Started};
use crate::tracks::{Taste, TastedSubtitles};
use crate::twins::Twins;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Preferences {
    pub taste: Taste,
    pub subtitles_size: Size,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
}

impl Size {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    /// How large the letters are, beside the medium ones.
    pub fn scale(self) -> f64 {
        match self {
            Self::Small => 0.8,
            Self::Medium => 1.0,
            Self::Large => 1.25,
        }
    }
}

/// Something that the viewer chose here, for the server to know.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// As [`Taste::voices`].
    Voices(Option<Language>),
    Subtitles(TastedSubtitles),
    /// As [`Taste::stops`].
    Stops(bool),
}

/// What this console keeps of the preferences of a viewer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    subtitles_size: Size,
    voices: Option<Chosen<Option<Language>>>,
    subtitles: Option<Chosen<TastedSubtitles>>,
    stops: Option<Chosen<bool>>,
    /// The titles put in the list, or taken off, that the server does not know
    /// of yet.
    listed: BTreeMap<String, Listing>,
    /// The titles that the viewer does not want to be reminded of, since when.
    /// They come back once watched again, here or elsewhere.
    set_aside: BTreeMap<String, Timestamp>,
    /// Counts the changes made to the list.
    listings: u64,
}

/// Whether a title is in the list, since this change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listing {
    pub is_listed: bool,
    change: u64,
}

/// A choice made here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Chosen<T> {
    choice: T,
    /// What the server made of it, which may tell less. Until it knows, the
    /// choice goes before all that the server tells.
    on_server: Option<T>,
}

impl<T: Clone + PartialEq> Chosen<T> {
    fn new(choice: T) -> Self {
        Self {
            choice,
            on_server: None,
        }
    }

    /// The choice, unless the viewer has made another elsewhere since.
    fn or(chosen: Option<&Self>, on_server: &T) -> T {
        chosen
            .filter(|chosen| chosen.on_server.as_ref().is_none_or(|it| it == on_server))
            .map_or(on_server, |chosen| &chosen.choice)
            .clone()
    }

    fn untold(chosen: Option<&Self>) -> Option<T> {
        let chosen = chosen.filter(|chosen| chosen.on_server.is_none())?;
        Some(chosen.choice.clone())
    }

    /// The server knows this choice, which may not be the last any more.
    fn told(chosen: Option<&mut Self>, choice: &T, on_server: &T) {
        if let Some(chosen) = chosen.filter(|chosen| chosen.choice == *choice) {
            chosen.on_server = Some(on_server.clone());
        }
    }
}

impl Kept {
    /// The preferences, given the taste that the server knows.
    pub fn preferences(&self, on_server: &Taste) -> Preferences {
        Preferences {
            taste: Taste {
                voices: Chosen::or(self.voices.as_ref(), &on_server.voices),
                subtitles: Chosen::or(self.subtitles.as_ref(), &on_server.subtitles),
                stops: Chosen::or(self.stops.as_ref(), &on_server.stops),
            },
            subtitles_size: self.subtitles_size,
        }
    }

    pub fn choose(&mut self, preferences: Preferences, on_server: &Taste) {
        let before = self.preferences(on_server).taste;
        let Taste {
            voices,
            subtitles,
            stops,
        } = preferences.taste;
        if voices != before.voices {
            self.voices = Some(Chosen::new(voices));
        }
        if subtitles != before.subtitles {
            self.subtitles = Some(Chosen::new(subtitles));
        }
        if stops != before.stops {
            self.stops = Some(Chosen::new(stops));
        }
        self.subtitles_size = preferences.subtitles_size;
    }

    /// What the viewer did with the copies of the films of the server is for these
    /// from now on. False when there was nothing.
    pub fn follow_twins(&mut self, twins: &Twins) -> bool {
        let mut has_changed = false;
        for (copy, film) in twins {
            if let Some(listing) = self.listed.remove(copy) {
                has_changed = true;
                if listing.is_listed {
                    self.listed.entry(film.clone()).or_insert(listing);
                }
            }
            if let Some(since) = self.set_aside.remove(copy) {
                has_changed = true;
                let latest = self.set_aside.entry(film.clone()).or_insert(since);
                *latest = since.max(*latest);
            }
        }
        has_changed
    }

    /// Follows what the viewer did with their list, which goes before what the
    /// server tells.
    pub fn list_in(&self, library: &mut Library) {
        for (title, listing) in &self.listed {
            library.list(title, listing.is_listed);
        }
    }

    pub fn list(&mut self, title: String, is_listed: bool) -> Listing {
        self.listings += 1;
        let listing = Listing {
            is_listed,
            change: self.listings,
        };
        self.listed.insert(title, listing);
        listing
    }

    /// The viewer does not want to be reminded of this title, `now`. They have
    /// watched it before, whatever the clock of the server says.
    pub fn set_aside(&mut self, title: String, library: &Library, now: Timestamp) {
        let started = library.started.iter().find(|it| it.title == title);
        let watched = started.and_then(|started| started.date);
        self.set_aside
            .insert(title, watched.map_or(now, |date| date.max(now)));
    }

    pub fn set_aside_in(&self, library: &mut Library) {
        let is_aside = |started: &&Started| {
            let since = self.set_aside.get(&started.title);
            since.is_some_and(|since| started.date.is_none_or(|date| date <= *since))
        };
        let aside = library.started.iter().filter(is_aside);
        library.set_aside = aside.map(|started| started.title.clone()).collect();
    }

    /// What of the list the server does not know yet.
    pub fn untold_list(&self) -> &BTreeMap<String, Listing> {
        &self.listed
    }

    /// The server knows it, unless the viewer has changed their mind since.
    pub fn told_list(&mut self, title: &str, listing: Listing) {
        if self.listed.get(title) == Some(&listing) {
            self.listed.remove(title);
        }
    }

    /// What the server does not know yet.
    pub fn untold(&self) -> Vec<Change> {
        let voices = Chosen::untold(self.voices.as_ref()).map(Change::Voices);
        let subtitles = Chosen::untold(self.subtitles.as_ref()).map(Change::Subtitles);
        let stops = Chosen::untold(self.stops.as_ref()).map(Change::Stops);
        voices.into_iter().chain(subtitles).chain(stops).collect()
    }

    /// The server knows these changes, and now has this taste.
    pub fn told(&mut self, changes: &[Change], on_server: &Taste) {
        for change in changes {
            match change {
                Change::Voices(voices) => {
                    Chosen::told(self.voices.as_mut(), voices, &on_server.voices);
                }
                Change::Subtitles(subtitles) => {
                    Chosen::told(self.subtitles.as_mut(), subtitles, &on_server.subtitles);
                }
                Change::Stops(stops) => {
                    Chosen::told(self.stops.as_mut(), stops, &on_server.stops);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::Unknown;

    fn speaking(code: &str) -> Result<Preferences, Unknown> {
        Ok(Preferences {
            taste: Taste {
                voices: Some(Language::try_from(code.to_owned())?),
                ..Taste::default()
            },
            ..Preferences::default()
        })
    }

    #[test]
    fn what_was_done_with_a_copy_is_for_the_film() {
        let mut kept = Kept::default();
        for copy in ["listed", "aside"] {
            kept.list(copy.to_owned(), copy == "listed");
        }
        let now = Timestamp::UNIX_EPOCH;
        kept.set_aside("aside".to_owned(), &Library::default(), now);
        let films = [("listed", "film"), ("aside", "other")];
        let twins = films.map(|(copy, film)| (copy.to_owned(), film.to_owned()));
        assert!(kept.follow_twins(&twins.clone().into()));
        assert!(kept.untold_list()["film"].is_listed);
        assert_eq!(kept.untold_list().len(), 1);
        assert_eq!(kept.set_aside, [("other".to_owned(), now)].into());
        assert!(!kept.follow_twins(&twins.into()));
    }

    #[test]
    fn a_choice_lasts_until_the_viewer_makes_another_elsewhere() -> Result<(), Unknown> {
        let before = Taste::default();
        let canadian = speaking("fr-CA")?;
        let french = speaking("fr")?;
        let mut kept = Kept::default();
        kept.choose(canadian.clone(), &before);
        assert_eq!(kept.preferences(&before), canadian);
        let changes = kept.untold();
        assert_eq!(changes, [Change::Voices(canadian.taste.voices.clone())]);

        // The server leaves the region out.
        kept.told(&changes, &french.taste);
        assert_eq!(kept.untold(), []);
        assert_eq!(kept.preferences(&french.taste), canadian);

        let german = speaking("de")?;
        assert_eq!(kept.preferences(&german.taste), german);
        Ok(())
    }

    #[test]
    fn an_answer_about_an_earlier_choice_is_out_of_date() -> Result<(), Unknown> {
        let (french, german) = (speaking("fr")?, speaking("de")?);
        let mut kept = Kept::default();
        kept.choose(french.clone(), &Taste::default());
        let changes = kept.untold();
        kept.choose(german.clone(), &Taste::default());
        kept.told(&changes, &french.taste);
        assert_eq!(kept.untold(), [Change::Voices(german.taste.voices)]);
        Ok(())
    }

    #[test]
    fn what_ends_an_episode_is_told_alone() {
        let mut kept = Kept::default();
        let waiting = Preferences {
            taste: Taste {
                stops: true,
                ..Taste::default()
            },
            ..Preferences::default()
        };
        kept.choose(waiting.clone(), &Taste::default());
        assert_eq!(kept.untold(), [Change::Stops(true)]);
        kept.told(&[Change::Stops(true)], &waiting.taste);
        assert_eq!(kept.untold(), []);
        assert_eq!(kept.preferences(&Taste::default()), Preferences::default());
    }

    #[test]
    fn the_list_goes_before_the_server_until_it_is_told() {
        let mut kept = Kept::default();
        let [first, second, last] =
            [true, false, true].map(|is_listed| kept.list("film".to_owned(), is_listed));
        for told in [first, second] {
            kept.told_list("film", told);
            assert_eq!(kept.untold_list().get("film"), Some(&last));
        }
        kept.told_list("film", last);
        assert!(kept.untold_list().is_empty());
    }

    #[test]
    fn a_title_set_aside_comes_back_once_the_viewer_goes_on() -> Result<(), jiff::Error> {
        let watched_at = |date: Option<i64>| -> Result<_, jiff::Error> {
            Ok(Library {
                started: vec![Started {
                    title: "series".to_owned(),
                    video: "one".to_owned(),
                    episode: None,
                    position: 300.0,
                    length: None,
                    date: date.map(Timestamp::from_second).transpose()?,
                    on_drive: false,
                }],
                ..Library::default()
            })
        };
        let mut kept = Kept::default();
        let ahead = watched_at(Some(1000))?;
        kept.set_aside("series".to_owned(), &ahead, Timestamp::from_second(950)?);
        for (date, is_reminded) in [(None, false), (Some(1000), false), (Some(1100), true)] {
            let mut library = watched_at(date)?;
            kept.set_aside_in(&mut library);
            assert_eq!(library.reminds_of("series"), is_reminded);
        }
        Ok(())
    }

    #[test]
    fn the_size_stays_on_this_console() {
        let mut kept = Kept::default();
        let large = Preferences {
            subtitles_size: Size::Large,
            ..Preferences::default()
        };
        kept.choose(large.clone(), &Taste::default());
        assert_eq!(kept.untold(), []);
        assert_eq!(kept.preferences(&Taste::default()), large);
    }
}
