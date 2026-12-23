//! Who the viewer is, and the voices and the subtitles that they like.

use serde::Deserialize;
use serde_json::{Map, Value, json};
use ureq::http::header::AUTHORIZATION;

use super::answers::{Configuration, Culture, SubtitleMode, User};
use super::{Result, Server, Session};
use crate::language::Language;
use crate::library::Viewer;
use crate::tracks::{Taste, TastedSubtitles};

/// Stands for the language of each film, among those of the voices.
const ORIGINAL: &str = "OriginalLanguage";

/// The preferences of a viewer, those that nothing here reads too.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Preferences {
    configuration: Map<String, Value>,
}

impl Server {
    pub(super) fn viewer(&self, session: &Session) -> Result<Viewer> {
        let user: User = self.get("Users/Me", &[], Some(&session.token))?;
        Ok(Viewer {
            id: session.viewer.clone(),
            name: user.name,
            picture: user.primary_image_tag,
            taste: taste(&user.configuration),
        })
    }

    /// Changes what the viewer likes, on all their devices. `console` is the
    /// language that they understand. Gives what the server has kept of it.
    pub fn prefer(
        &self,
        session: &Session,
        taste: &Taste,
        console: Option<&Language>,
    ) -> Result<Taste> {
        let token = Some(session.token.as_str());
        // What is left out would be reset.
        let Preferences { mut configuration } = self.get("Users/Me", &[], token)?;
        let cultures: Vec<Culture> = self.get("Localization/Cultures", &[], token)?;
        let mut set = |name: &str, value| configuration.insert(name.to_owned(), value);
        set(
            "AudioLanguagePreference",
            json!(match &taste.voices {
                Some(language) => code(language, &cultures),
                None => ORIGINAL.to_owned(),
            }),
        );
        set("PlayDefaultAudioTrack", json!(false));
        let subtitles = match &taste.subtitles {
            TastedSubtitles::None => None,
            TastedSubtitles::Console => console,
            TastedSubtitles::In(language) => Some(language),
        };
        if let Some(language) = subtitles {
            set(
                "SubtitleLanguagePreference",
                json!(code(language, &cultures)),
            );
        }
        set(
            "SubtitleMode",
            json!(match subtitles {
                None => "OnlyForced",
                // Hidden when the voices speak it.
                Some(language) if console.is_some_and(|it| it.is_spoken_as(language)) => "Smart",
                Some(_) => "Always",
            }),
        );
        self.agent
            .post(self.url("Users/Configuration"))
            .query("userId", &session.viewer)
            .header(AUTHORIZATION, self.authorization(token))
            .send_json(configuration)?;
        Ok(self.viewer(session)?.taste)
    }
}

fn taste(liked: &Configuration) -> Taste {
    let language = |code: &Option<String>| Language::read(code.as_ref()?);
    Taste {
        // `ORIGINAL` is not a language either.
        voices: language(&liked.audio_language_preference),
        subtitles: match liked.subtitle_mode {
            SubtitleMode::None | SubtitleMode::OnlyForced => TastedSubtitles::None,
            SubtitleMode::Whole => language(&liked.subtitle_language_preference)
                .map_or(TastedSubtitles::Console, TastedSubtitles::In),
        },
    }
}

/// How the server writes a language in the preferences: without its region,
/// which it takes for another language.
fn code(language: &Language, cultures: &[Culture]) -> String {
    let spoken = language.spoken();
    cultures
        .iter()
        .find(|culture| Language::read(&culture.short_name) == Some(spoken.clone()))
        .and_then(|culture| culture.name.clone())
        .unwrap_or_else(|| spoken.into())
}
