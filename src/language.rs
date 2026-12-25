//! The languages of the interface, and those that the films speak.

use std::collections::BTreeMap;
use std::sync::Arc;

use icu_collator::options::CollatorOptions;
use icu_collator::{CollatorBorrowed, CollatorPreferences};
use icu_locale::subtags::{Script, language};
use icu_locale::{LanguageIdentifier, Locale, LocaleCanonicalizer, LocaleExpander};
use serde::{Deserialize, Serialize};
use tracing::error;

// `INTERFACES`, every language that the interface is translated into.
include!(concat!(env!("OUT_DIR"), "/interfaces.rs"));

use crate::tracks::List;

/// The languages that most films speak, or are translated into. A region stands
/// beside its language where the two have voices and subtitles of their own.
const OFFERED: [&str; 61] = [
    "af", "ar", "az", "bg", "bn", "bs", "ca", "cs", "da", "de", "el", "en", "es", "es-419", "et",
    "eu", "fa", "fi", "fil", "fr", "fr-CA", "gl", "he", "hi", "hr", "hu", "hy", "id", "is", "it",
    "ja", "ka", "kk", "km", "ko", "lt", "lv", "mk", "ml", "mr", "ms", "nl", "no", "pa", "pl", "pt",
    "pt-BR", "ro", "ru", "sk", "sl", "sq", "sr", "sv", "ta", "te", "th", "tr", "uk", "ur", "vi",
];
const SPOKEN: [&str; 2] = ["yue", "zh"];
const WRITTEN: [&str; 2] = ["zh-Hans", "zh-Hant"];

/// The language of the source text.
const SOURCE: &str = "en";

pub struct Interface {
    pub language: &'static str,
    /// In the form that QTranslator loads.
    pub translation: &'static [u8],
    /// The names of the languages, as the CLDR gives them.
    names: &'static [u8],
}

/// The first of these languages that the interface speaks.
pub fn interface(preferred: &[String]) -> &'static Interface {
    preferred
        .iter()
        .map(|tag| tag.split('-').next().unwrap_or(tag))
        .chain([SOURCE])
        .find_map(|language| INTERFACES.iter().find(|it| it.language == language))
        .unwrap_or(&INTERFACES[0])
}

/// The languages that a viewer can prefer.
pub fn offered(list: List) -> Vec<Language> {
    let more = match list {
        List::Voices => SPOKEN,
        List::Subtitles | List::SecondSubtitles => WRITTEN,
    };
    OFFERED
        .into_iter()
        .chain(more)
        .filter_map(Language::read)
        .collect()
}

/// A language, with its region or its script when it is told: `fr`, `fr-CA`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Language(LanguageIdentifier);

#[derive(Debug, thiserror::Error)]
#[error("no such language: {0}")]
pub struct Unknown(String);

impl Language {
    /// Reads any of the codes that files and servers use: `fr`, `fre`, `fra` and
    /// `fr-FR`. `None` when no language is told.
    pub fn read(code: &str) -> Option<Self> {
        let mut locale = Locale::try_from_str(code.trim()).ok()?;
        LocaleCanonicalizer::new_extended().canonicalize(&mut locale);
        let mut language = locale.id;
        // The Norwegian of the films is Bokmål, whichever of the two is told.
        if language.language == language!("nb") {
            language.language = language!("no");
        }
        let code = language.language.as_str();
        // A longer one is a name, such as English. The others stand for a
        // language not determined, several at once, one without a code, and
        // none.
        let is_told = code.len() <= 3 && !matches!(code, "und" | "mul" | "mis" | "zxx");
        is_told.then_some(Self(language))
    }

    /// As the names of the locales write it, without its script: `fr`, `fr_FR`.
    pub fn locale(&self) -> String {
        let language = self.0.language;
        match self.0.region {
            Some(region) => format!("{language}_{region}"),
            None => language.to_string(),
        }
    }

    /// Whether those who speak one understand the other, wherever they live.
    pub fn is_spoken_as(&self, other: &Self) -> bool {
        self.0.language == other.0.language
    }

    /// Whether those who read one read the other as well.
    pub fn is_read_as(&self, other: &Self) -> bool {
        self.is_spoken_as(other) && self.script() == other.script()
    }

    /// Without its region or its script.
    pub fn spoken(&self) -> Self {
        Self(self.0.language.into())
    }

    /// How well one stands for the other, the least the best: the same, then one
    /// that tells no region, that of another region, and one in another script.
    pub fn distance(&self, other: &Self) -> u8 {
        if self == other {
            0
        } else if self.script() != other.script() {
            3
        } else if self.0.region.is_none() || other.0.region.is_none() {
            1
        } else {
            2
        }
    }

    /// The closest of the languages [`offered`], or this one.
    pub fn offered_as(&self, list: List) -> Self {
        offered(list)
            .into_iter()
            .filter(|offered| offered.is_spoken_as(self))
            .min_by_key(|offered| offered.distance(self))
            .unwrap_or_else(|| self.clone())
    }

    /// The one it is written in, told or not: that of `zh-TW` is `Hant`.
    fn script(&self) -> Option<Script> {
        let mut whole = self.0.clone();
        LocaleExpander::new_extended().maximize(&mut whole);
        whole.script
    }
}

impl TryFrom<String> for Language {
    type Error = Unknown;

    fn try_from(code: String) -> Result<Self, Unknown> {
        Self::read(&code).ok_or(Unknown(code))
    }
}

impl From<Language> for String {
    fn from(language: Language) -> Self {
        language.0.to_string()
    }
}

/// What the interface calls each language, as in the middle of a sentence.
#[derive(Debug, Clone, Default)]
pub struct Names {
    /// How their language is sorted.
    order: CollatorPreferences,
    names: Arc<BTreeMap<String, String>>,
}

impl Names {
    pub fn of(interface: &Interface) -> Self {
        #[derive(Deserialize)]
        struct Cldr {
            main: BTreeMap<String, Main>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Main {
            locale_display_names: Display,
        }
        #[derive(Deserialize)]
        struct Display {
            languages: BTreeMap<String, String>,
        }
        let names = serde_json::from_slice::<Cldr>(interface.names)
            .inspect_err(|error| error!(%error, "the languages have no names"))
            .ok()
            .and_then(|cldr| cldr.main.into_values().next())
            .map(|locale| locale.locale_display_names.languages)
            .unwrap_or_default();
        Self {
            order: Locale::try_from_str(interface.language).map_or_else(
                |_| CollatorPreferences::default(),
                |locale| (&locale).into(),
            ),
            names: Arc::new(names),
        }
    }

    /// The code of a language that has no name.
    pub fn name(&self, language: &Language) -> String {
        let code = language.0.to_string();
        let spoken = language.0.language;
        let written = language.script().map(|script| format!("{spoken}-{script}"));
        self.names
            .get(&code)
            .or_else(|| self.names.get(&written?))
            .or_else(|| self.names.get(spoken.as_str()))
            .cloned()
            .unwrap_or(code)
    }

    /// Puts languages in the alphabetical order of their names.
    pub fn sort(&self, languages: &mut [Language]) {
        match CollatorBorrowed::try_new(self.order, CollatorOptions::default()) {
            Ok(collator) => {
                languages.sort_by(|a, b| collator.compare(&self.name(a), &self.name(b)));
            }
            Err(error) => error!(%error, "the languages are not sorted"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(code: &str) -> Result<Language, Unknown> {
        Language::try_from(code.to_owned())
    }

    #[test]
    fn a_locale_has_no_script() -> Result<(), Unknown> {
        for (code, locale) in [("fr", "fr"), ("fr-CA", "fr_CA"), ("fr-Latn-FR", "fr_FR")] {
            assert_eq!(read(code)?.locale(), locale);
        }
        Ok(())
    }

    #[test]
    fn the_interface_speaks_the_first_language_that_it_knows() {
        let speaks = |preferred: &[&str]| {
            let preferred: Vec<_> = preferred.iter().map(ToString::to_string).collect();
            interface(&preferred).language
        };
        assert_eq!(speaks(&["fr-CA", "en-US"]), "fr");
        assert_eq!(speaks(&["tlh", "fr"]), "fr");
        assert_eq!(speaks(&["tlh"]), "en");
        assert!(!interface(&[]).translation.is_empty());
    }

    #[test]
    fn every_code_of_a_language_is_the_same() -> Result<(), Unknown> {
        for (code, same) in [
            ("fre", "fr"),
            ("fra", "fr"),
            ("ger", "de"),
            ("deu", "de"),
            ("chi", "zh"),
            ("jpn", "ja"),
            ("eng", "en"),
            ("cze", "cs"),
            ("dut", "nl"),
            ("rum", "ro"),
            ("may", "ms"),
        ] {
            assert_eq!(read(code)?, read(same)?, "{code}");
        }
        assert!(read("fr-CA")?.is_spoken_as(&read("fre")?));
        assert_ne!(read("fr-CA")?, read("fre")?);
        for code in ["", "und", "mul", "zxx", "English", "a language"] {
            assert!(read(code).is_err(), "{code}");
        }
        Ok(())
    }

    #[test]
    fn every_language_offered_is_known_and_named() {
        for list in [List::Voices, List::Subtitles] {
            let offered = offered(list);
            assert_eq!(offered.len(), OFFERED.len() + 2);
            for interface in INTERFACES {
                let names = Names::of(interface);
                for language in &offered {
                    assert_ne!(names.name(language), String::from(language.clone()));
                }
            }
        }
    }

    #[test]
    fn a_language_is_offered_as_the_closest() -> Result<(), Unknown> {
        for (list, code, closest) in [
            (List::Voices, "fr-FR", "fr"),
            (List::Voices, "fr-CA", "fr-CA"),
            (List::Voices, "nb", "no"),
            (List::Voices, "zh-TW", "zh"),
            (List::Subtitles, "zh-TW", "zh-Hant"),
            (List::Subtitles, "zh", "zh-Hans"),
            (List::Subtitles, "br", "br"),
        ] {
            assert_eq!(read(code)?.offered_as(list), read(closest)?, "{code}");
        }
        Ok(())
    }

    #[test]
    fn every_interface_names_the_languages() -> Result<(), Unknown> {
        for interface in INTERFACES {
            assert_ne!(Names::of(interface).name(&read("ja")?), "ja");
        }
        let names = Names::of(interface(&["fr".to_owned()]));
        assert_eq!(names.name(&read("fre")?), "français");
        assert_eq!(names.name(&read("fr-CA")?), "français canadien");
        assert_eq!(names.name(&read("fr-BE")?), "français");
        assert_eq!(names.name(&read("zh-TW")?), "chinois traditionnel");
        assert_eq!(names.name(&read("chi")?), "chinois");
        assert_eq!(names.name(&read("qaa")?), "qaa");
        Ok(())
    }
}
