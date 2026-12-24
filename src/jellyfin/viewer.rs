//! Who the viewer is, and the voices and the subtitles that they like.

use serde::Deserialize;
use serde_json::{Map, Value, json};
use ureq::http::header::AUTHORIZATION;

use super::answers::{Configuration, Culture, SubtitleMode, User};
use super::{Result, Server, Session};
use crate::language::Language;
use crate::library::Viewer;
use crate::preferences::Change;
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
        let user: User = self.common.get("Users/Me", &[], Some(session))?;
        Ok(Viewer {
            id: session.viewer.clone(),
            name: user.name,
            picture: user.primary_image_tag,
            taste: taste(&user.configuration),
        })
    }

    /// Changes what the viewer likes, on all their devices. `console` is the
    /// language that they understand. Gives what they like from now on.
    pub fn prefer(
        &self,
        session: &Session,
        changes: &[Change],
        console: Option<&Language>,
    ) -> Result<Taste> {
        // What is left out would be reset.
        let Preferences { mut configuration } = self.common.get("Users/Me", &[], Some(session))?;
        let cultures: Vec<Culture> =
            self.common
                .get("Localization/Cultures", &[], Some(session))?;
        let mut set = |name: &str, value| configuration.insert(name.to_owned(), value);
        for change in changes {
            match change {
                Change::Stops(stops) => {
                    set("EnableNextEpisodeAutoPlay", json!(!stops));
                }
                Change::Voices(voices) => {
                    let voices = voices.as_ref().map(|it| code(it, &cultures));
                    let voices = voices.unwrap_or_else(|| ORIGINAL.to_owned());
                    set("AudioLanguagePreference", json!(voices));
                    set("PlayDefaultAudioTrack", json!(false));
                }
                Change::Subtitles(subtitles) => {
                    let language = match subtitles {
                        TastedSubtitles::None => None,
                        TastedSubtitles::Console => console,
                        TastedSubtitles::In(language) => Some(language),
                    };
                    let mode = match language {
                        None => "OnlyForced",
                        // Hidden when the voices speak it.
                        Some(it) if console.is_some_and(|console| console.is_spoken_as(it)) => {
                            "Smart"
                        }
                        Some(_) => "Always",
                    };
                    set("SubtitleMode", json!(mode));
                    if let Some(language) = language {
                        let language = code(language, &cultures);
                        set("SubtitleLanguagePreference", json!(language));
                    }
                }
            }
        }
        self.common
            .agent()
            .post(self.common.url("Users/Configuration"))
            .query("userId", &session.viewer)
            .header(AUTHORIZATION, self.common.authorization(Some(session)))
            .send_json(configuration)?;
        Ok(self.viewer(session)?.taste)
    }

    /// Puts a title in the list of the viewer, on all their devices, or takes
    /// it off. The server has favourites, which are the same.
    pub fn list(&self, session: &Session, title: &str, is_listed: bool) -> Result<()> {
        let address = self.common.url(&format!("UserFavoriteItems/{title}"));
        let authorization = self.common.authorization(Some(session));
        if is_listed {
            let request = self
                .common
                .agent()
                .post(address)
                .query("userId", &session.viewer);
            request.header(AUTHORIZATION, authorization).send_empty()?;
        } else {
            let request = self
                .common
                .agent()
                .delete(address)
                .query("userId", &session.viewer);
            request.header(AUTHORIZATION, authorization).call()?;
        }
        Ok(())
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
        stops: liked.enable_next_episode_auto_play == Some(false),
    }
}

/// How the server writes a language in the preferences: without its region,
/// which it takes for another language.
fn code(language: &Language, cultures: &[Culture]) -> String {
    let spoken = String::from(language.spoken());
    cultures
        .iter()
        .find(|culture| culture.short_name == spoken)
        .and_then(|culture| culture.name.clone())
        .unwrap_or(spoken)
}
