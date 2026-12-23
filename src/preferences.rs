//! What the viewer likes in every film, set here or on the server.

use serde::{Deserialize, Serialize};

use crate::tracks::Taste;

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

/// What this console keeps of the preferences of a viewer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    subtitles_size: Size,
    taste: Option<Chosen>,
}

/// A taste that the viewer chose here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Chosen {
    taste: Taste,
    /// What the server made of it, which may tell less; `None` until it knows.
    on_server: Option<Taste>,
}

impl Kept {
    /// The preferences, given the taste that the server knows: it goes first
    /// once the viewer has changed it from elsewhere.
    pub fn preferences(&self, on_server: &Taste) -> Preferences {
        let chosen = self
            .taste
            .as_ref()
            .filter(|chosen| chosen.on_server.as_ref().is_none_or(|it| it == on_server));
        Preferences {
            taste: chosen.map_or(on_server, |chosen| &chosen.taste).clone(),
            subtitles_size: self.subtitles_size,
        }
    }

    pub fn choose(&mut self, preferences: Preferences, on_server: &Taste) {
        if self.preferences(on_server).taste != preferences.taste {
            self.taste = Some(Chosen {
                taste: preferences.taste,
                on_server: None,
            });
        }
        self.subtitles_size = preferences.subtitles_size;
    }

    /// The taste that the server does not know yet.
    pub fn untold(&self) -> Option<&Taste> {
        let chosen = self.taste.as_ref()?;
        chosen.on_server.is_none().then_some(&chosen.taste)
    }

    /// The server knows this taste, as `on_server`.
    pub fn told(&mut self, taste: &Taste, on_server: Taste) {
        if let Some(chosen) = &mut self.taste
            && chosen.taste == *taste
        {
            chosen.on_server = Some(on_server);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{Language, Unknown};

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
    fn a_choice_lasts_until_the_viewer_makes_another_elsewhere() -> Result<(), Unknown> {
        let before = Taste::default();
        let canadian = speaking("fr-CA")?;
        let french = speaking("fr")?;
        let mut kept = Kept::default();
        kept.choose(canadian.clone(), &before);
        assert_eq!(kept.preferences(&before), canadian);
        assert_eq!(kept.untold(), Some(&canadian.taste));

        // The server leaves the region out.
        kept.told(&canadian.taste, french.taste.clone());
        assert_eq!(kept.untold(), None);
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
        kept.choose(german.clone(), &Taste::default());
        kept.told(&french.taste, french.taste.clone());
        assert_eq!(kept.untold(), Some(&german.taste));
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
        assert_eq!(kept.untold(), None);
        assert_eq!(kept.preferences(&Taste::default()), large);
    }
}
