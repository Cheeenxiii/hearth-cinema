//! The languages of the interface, and those that the films speak.

use std::collections::BTreeMap;

use icu_locale::subtags::Script;
use icu_locale::{LanguageIdentifier, Locale, LocaleCanonicalizer, LocaleExpander};
use serde::{Deserialize, Serialize};
use tracing::error;

// `INTERFACES`, every language that the interface is translated into.
include!(concat!(env!("OUT_DIR"), "/interfaces.rs"));

/// The language of the source text.
const SOURCE: &str = "en";

pub struct Interface {
    language: &'static str,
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
        let language = locale.id;
        let code = language.language.as_str();
        // A longer one is a name, such as English. The others stand for a
        // language not determined, several at once, one without a code, and
        // none.
        let is_told = code.len() <= 3 && !matches!(code, "und" | "mul" | "mis" | "zxx");
        is_told.then_some(Self(language))
    }

    /// Whether those who speak one understand the other, wherever they live.
    pub fn is_spoken_as(&self, other: &Self) -> bool {
        self.0.language == other.0.language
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
}

impl Language {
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
#[derive(Debug, Default)]
pub struct Names(BTreeMap<String, String>);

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
        serde_json::from_slice::<Cldr>(interface.names)
            .inspect_err(|error| error!(%error, "the languages have no names"))
            .ok()
            .and_then(|cldr| cldr.main.into_values().next())
            .map(|locale| Self(locale.locale_display_names.languages))
            .unwrap_or_default()
    }

    /// The code of a language that has no name.
    pub fn name(&self, language: &Language) -> String {
        let code = language.0.to_string();
        let spoken = language.0.language;
        let written = language.script().map(|script| format!("{spoken}-{script}"));
        self.0
            .get(&code)
            .or_else(|| self.0.get(&written?))
            .or_else(|| self.0.get(spoken.as_str()))
            .cloned()
            .unwrap_or(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(code: &str) -> Result<Language, Unknown> {
        Language::try_from(code.to_owned())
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
