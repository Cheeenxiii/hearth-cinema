//! The voices and the subtitles of a film: which ones play, and the lists where
//! the viewer chooses others.
//!
//! The subtitles stay hidden while the voices speak the language of the
//! console. The passages in another language still have theirs, when the film
//! comes with them: these are the forced subtitles, which no list shows.

use serde::{Deserialize, Serialize};

use crate::language::{Language, Names};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Purpose {
    #[default]
    Everyone,
    /// Voices that describe the picture, or subtitles that describe the sounds.
    Impaired,
    Commentary,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    /// What libmpv calls it.
    pub id: i64,
    pub language: Option<Language>,
    /// As the film gives it, or empty.
    pub title: String,
    pub purpose: Purpose,
    pub is_forced: bool,
    /// The film asks for it when the viewer wants nothing else.
    pub is_default: bool,
    /// How many the sound has; 0 for subtitles.
    pub channels: u32,
    /// Subtitles that are pictures: they are always where the film puts them.
    pub is_drawn: bool,
    /// The path or the address of the file, when the film does not hold it.
    pub file: Option<String>,
}

/// Subtitles that a film comes with, in a file which does not describe them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubtitlesFile {
    /// A path or an address, as libmpv reads it.
    pub location: String,
    pub language: Option<Language>,
    pub title: String,
    pub purpose: Purpose,
    pub is_forced: bool,
}

impl SubtitlesFile {
    pub fn describe(&self, track: &mut Track) {
        track.language.clone_from(&self.language);
        track.title.clone_from(&self.title);
        track.purpose = self.purpose;
        track.is_forced = self.is_forced;
    }
}

/// What the title of a track tells of it, and whether it is forced: many films
/// have no other mark.
pub fn told_by(title: &str) -> (Purpose, bool) {
    let title = title.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| title.contains(word));
    let purpose = if has(&["commentary", "commentaire", "kommentar", "comentario"]) {
        Purpose::Commentary
    } else if has(&["sdh", "descri", "hearing impaired", "malentendant"]) {
        Purpose::Impaired
    } else {
        Purpose::Everyone
    };
    (purpose, has(&["forced", "forcé"]))
}

/// What the viewer likes, in every film and series.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Taste {
    /// `None` for the voices of the original.
    pub voices: Option<Language>,
    pub subtitles: TastedSubtitles,
    /// The next episode waits until they ask for it.
    #[serde(default)]
    pub stops: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub enum TastedSubtitles {
    None,
    /// Those in the language of the console.
    #[default]
    Console,
    In(Language),
}

/// A track that the viewer chose, to find the same in the next episode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pick {
    language: Option<Language>,
    title: String,
    purpose: Purpose,
}

/// What the viewer chose for a film or a series, where it goes before their
/// taste.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    voices: Option<Pick>,
    subtitles: Option<PickedSubtitles>,
    /// Those that show with them, for a viewer who reads another language.
    second: Option<Pick>,
    #[serde(default)]
    has_clear_voices: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum PickedSubtitles {
    None,
    Like(Pick),
}

/// What decides between the tracks of a film.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wishes {
    /// The language of the console, which its viewers understand.
    pub console: Option<Language>,
    /// The language in which the film was made, when it is known.
    pub original: Option<Language>,
    pub taste: Taste,
    pub choice: Choice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Subtitles,
    /// The subtitles that can show at the top of the picture with the others.
    SecondSubtitles,
    Voices,
}

/// A line of a list. The tracks are those of [`Tracks::track`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    NoSubtitles,
    Track(usize),
    /// Shows the languages that the list leaves out at first.
    AllLanguages,
    /// Opens [`List::SecondSubtitles`].
    SecondSubtitles,
    /// Raises the voices over the rest of the sound, or leaves it as it is.
    ClearVoices,
}

#[derive(Debug, Default)]
pub struct Tracks {
    wishes: Wishes,
    voices: Vec<Track>,
    subtitles: Vec<Track>,
    /// Those that play.
    voice: Option<usize>,
    shown: Option<usize>,
    second: Option<usize>,
}

impl Tracks {
    /// Those of a film, the languages closest to the viewer first.
    pub fn new(mut voices: Vec<Track>, mut subtitles: Vec<Track>, wishes: Wishes) -> Self {
        voices.sort_by_key(|track| (!wishes.is_original(track), track.purpose));
        subtitles.sort_by_key(|track| wishes.rank(track));
        let mut tracks = Self {
            wishes,
            voices,
            subtitles,
            voice: None,
            shown: None,
            second: None,
        };
        tracks.settle();
        tracks
    }

    pub fn choice(&self) -> &Choice {
        &self.wishes.choice
    }

    /// The voices that play.
    pub fn voice(&self) -> Option<&Track> {
        self.voices.get(self.voice?)
    }

    pub fn has_clear_voices(&self) -> bool {
        self.wishes.choice.has_clear_voices
    }

    /// The subtitles that show, by [`Track::id`].
    pub fn shown(&self) -> Option<i64> {
        Some(self.subtitles[self.shown?].id)
    }

    /// Those that show with them at the top of the picture, by the same.
    pub fn second(&self) -> Option<i64> {
        Some(self.second_track()?.id)
    }

    pub fn second_track(&self) -> Option<&Track> {
        self.subtitles.get(self.second?)
    }

    /// Whether the viewer has anything to choose in a list.
    pub fn has(&self, list: List) -> bool {
        match list {
            List::Voices => !self.voices.is_empty(),
            List::Subtitles => self.subtitles.iter().any(|track| !track.is_forced),
            List::SecondSubtitles => (0..self.subtitles.len()).any(|it| self.can_be_second(it)),
        }
    }

    /// Whether these subtitles can show with those that play, for a viewer who
    /// does not read them.
    fn can_be_second(&self, track: usize) -> bool {
        let Some(shown) = self.shown else {
            return false;
        };
        let (second, first) = (&self.subtitles[track], &self.subtitles[shown]);
        let has_same_language = second
            .language
            .as_ref()
            .zip(first.language.as_ref())
            .is_some_and(|(second, first)| second.is_read_as(first));
        track != shown
            && !first.is_forced
            && !second.is_forced
            && !second.is_drawn
            && !has_same_language
    }

    pub fn track(&self, list: List, track: usize) -> Option<&Track> {
        self.list(list).get(track)
    }

    pub fn is_original(&self, track: &Track) -> bool {
        self.wishes.is_original(track)
    }

    /// Whether the name of its language and its purpose do not tell a track from
    /// another of its list.
    pub fn has_a_twin(&self, list: List, track: &Track, names: &Names) -> bool {
        let name = |track: &Track| track.language.as_ref().map(|it| names.name(it));
        self.list(list).iter().any(|other| {
            other.id != track.id
                && !other.is_forced
                && name(other) == name(track)
                && other.purpose == track.purpose
        })
    }

    /// The language of the voices that the viewer chose or likes, when the film
    /// does not have it.
    pub fn missing_voices(&self) -> Option<&Language> {
        let Wishes { taste, choice, .. } = &self.wishes;
        let wanted = match &choice.voices {
            Some(pick) if pick.find(&self.voices, |_| true).is_some() => return None,
            Some(pick) => pick.language.as_ref().or(taste.voices.as_ref())?,
            None => taste.voices.as_ref()?,
        };
        // Voices in a language that is not told may well be in this one.
        let is_missing = !self.voices.is_empty()
            && self.voices.iter().all(|voice| voice.language.is_some())
            && spoken_in(&self.voices, wanted).is_none();
        is_missing.then_some(wanted)
    }

    /// `whole` to leave no language out.
    pub fn rows(&self, list: List, whole: bool) -> Vec<Row> {
        let tracks = self.list(list).iter().enumerate();
        if list == List::Voices {
            let voices = tracks.map(|(index, _)| Row::Track(index));
            return voices.chain([Row::ClearVoices]).collect();
        }
        let is_second = list == List::SecondSubtitles;
        let playing = if is_second { self.second } else { self.shown };
        let (close, others): (Vec<_>, Vec<_>) = tracks
            .filter(|(index, track)| {
                if is_second {
                    self.can_be_second(*index)
                } else {
                    !track.is_forced
                }
            })
            .partition(|(index, track)| {
                self.wishes.rank(track) < Wishes::OTHERS || playing == Some(*index)
            });
        // One more line would take the place of the language itself. A second
        // language is likely to be among the others.
        let is_whole = whole || is_second || others.len() < 2;
        let mut shown: Vec<_> = close.into_iter().map(|(index, _)| index).collect();
        if is_whole {
            shown.extend(others.into_iter().map(|(index, _)| index));
            shown.sort_unstable();
        }
        let mut rows = vec![Row::NoSubtitles];
        rows.extend(shown.into_iter().map(Row::Track));
        if !is_whole {
            rows.push(Row::AllLanguages);
        }
        if !is_second && self.has(List::SecondSubtitles) {
            rows.push(Row::SecondSubtitles);
        }
        rows
    }

    /// Whether this line is what plays.
    pub fn is_current(&self, list: List, row: Row) -> bool {
        let current = match list {
            List::Voices => self.voice,
            List::Subtitles => self.shown.filter(|shown| !self.subtitles[*shown].is_forced),
            List::SecondSubtitles => self.second,
        };
        match row {
            Row::NoSubtitles => current.is_none(),
            Row::Track(track) => current == Some(track),
            Row::AllLanguages | Row::SecondSubtitles | Row::ClearVoices => false,
        }
    }

    pub fn choose(&mut self, list: List, row: Row) {
        let pick = match row {
            Row::NoSubtitles => None,
            Row::Track(track) => self.track(list, track).map(Pick::of),
            Row::ClearVoices => {
                let is_clear = &mut self.wishes.choice.has_clear_voices;
                *is_clear = !*is_clear;
                return;
            }
            Row::AllLanguages | Row::SecondSubtitles => return,
        };
        let choice = &mut self.wishes.choice;
        match list {
            List::Voices => choice.voices = pick,
            List::SecondSubtitles => choice.second = pick,
            List::Subtitles => {
                if pick.is_none() {
                    choice.second = None;
                }
                choice.subtitles = Some(pick.map_or(PickedSubtitles::None, PickedSubtitles::Like));
            }
        }
        self.settle();
    }

    fn list(&self, list: List) -> &[Track] {
        match list {
            List::Voices => &self.voices,
            List::Subtitles | List::SecondSubtitles => &self.subtitles,
        }
    }

    fn settle(&mut self) {
        self.voice = self.best_voice();
        self.shown = self.best_subtitles();
        let second = self.wishes.choice.second.as_ref();
        self.second =
            second.and_then(|pick| pick.find(&self.subtitles, |track| self.can_be_second(track)));
    }

    fn best_voice(&self) -> Option<usize> {
        let voices = &self.voices;
        let Wishes {
            original,
            taste,
            choice,
            ..
        } = &self.wishes;
        choice
            .voices
            .as_ref()
            .and_then(|pick| pick.find(voices, |_| true))
            .or_else(|| spoken_in(voices, taste.voices.as_ref()?))
            .or_else(|| spoken_in(voices, original.as_ref()?))
            .or_else(|| {
                (0..voices.len()).min_by_key(|&voice| {
                    let voice = &voices[voice];
                    (voice.purpose, !voice.is_default)
                })
            })
    }

    fn best_subtitles(&self) -> Option<usize> {
        let subtitles = &self.subtitles;
        let Wishes {
            console,
            original,
            taste,
            choice,
        } = &self.wishes;
        let spoken = self
            .voice
            .and_then(|voice| self.voices[voice].language.as_ref())
            .or(original.as_ref());
        let forced = subtitles.iter().position(|track| {
            let language = track.language.as_ref();
            track.is_forced
                && spoken
                    .zip(language)
                    .is_some_and(|(spoken, language)| spoken.is_spoken_as(language))
        });
        match &choice.subtitles {
            Some(PickedSubtitles::None) => return forced,
            Some(PickedSubtitles::Like(pick)) => {
                if let Some(found) = pick.find(subtitles, |_| true) {
                    return Some(found);
                }
            }
            None => {}
        }
        let is_understood = spoken
            .zip(console.as_ref())
            .is_some_and(|(spoken, console)| spoken.is_spoken_as(console));
        if is_understood {
            return forced;
        }
        let liked = match &taste.subtitles {
            TastedSubtitles::None if self.missing_voices().is_none() => return forced,
            TastedSubtitles::None | TastedSubtitles::Console => None,
            TastedSubtitles::In(language) => Some(language),
        };
        [liked, console.as_ref()]
            .into_iter()
            .flatten()
            .find_map(|language| spoken_in(subtitles, language))
            .or(forced)
    }
}

impl Wishes {
    /// The [`Wishes::rank`] of the languages that the viewer has nothing to do
    /// with.
    const OTHERS: u8 = 3;

    fn is_original(&self, track: &Track) -> bool {
        self.original
            .as_ref()
            .is_some_and(|original| track.is_spoken_as(original))
    }

    /// How close the language of subtitles is to the viewer, the least first.
    fn rank(&self, track: &Track) -> u8 {
        let liked = match &self.taste.subtitles {
            TastedSubtitles::In(language) => Some(language),
            TastedSubtitles::None | TastedSubtitles::Console => None,
        };
        [self.console.as_ref(), liked, self.original.as_ref()]
            .into_iter()
            .zip(0..)
            .find(|(language, _)| language.is_some_and(|language| track.is_spoken_as(language)))
            .map_or(Self::OTHERS, |(_, rank)| rank)
    }
}

impl Track {
    /// Whether it can be played to a viewer who did not ask for it.
    fn suits_all(&self) -> bool {
        match self.purpose {
            Purpose::Everyone => true,
            // Subtitles that also describe the sounds are better than none.
            Purpose::Impaired => self.channels == 0,
            Purpose::Commentary => false,
        }
    }

    fn is_spoken_as(&self, language: &Language) -> bool {
        self.language
            .as_ref()
            .is_some_and(|spoken| spoken.is_spoken_as(language))
    }
}

/// The track of a language to play when nobody chose one. A commentary, or what
/// describes the picture, is never forced on the viewer.
fn spoken_in(tracks: &[Track], language: &Language) -> Option<usize> {
    let distance = |track: &Track| {
        let spoken = track.language.as_ref()?;
        spoken
            .is_spoken_as(language)
            .then(|| spoken.distance(language))
    };
    tracks
        .iter()
        .enumerate()
        .filter(|(_, track)| !track.is_forced && track.suits_all())
        .filter_map(|(index, track)| {
            let distance = distance(track)?;
            Some((track.purpose, distance, !track.is_default, index))
        })
        .min()
        .map(|(.., index)| index)
}

impl Pick {
    fn of(track: &Track) -> Self {
        Self {
            language: track.language.clone(),
            title: track.title.clone(),
            purpose: track.purpose,
        }
    }

    /// The same track in another film, or the closest, among those that fit.
    fn find(&self, tracks: &[Track], fits: impl Fn(usize) -> bool) -> Option<usize> {
        // `None` in another language.
        let distance = |track: &Track| match (&self.language, &track.language) {
            (None, None) => Some(0),
            (Some(picked), Some(spoken)) => {
                picked.is_spoken_as(spoken).then(|| picked.distance(spoken))
            }
            _ => None,
        };
        tracks
            .iter()
            .enumerate()
            .filter(|(index, track)| !track.is_forced && fits(*index))
            .filter(|(_, track)| track.purpose == self.purpose || track.suits_all())
            .filter_map(|(index, track)| {
                let has_another_purpose = track.purpose != self.purpose;
                let has_another_title = track.title != self.title;
                let distance = distance(track)?;
                Some((
                    has_another_purpose,
                    track.purpose,
                    distance,
                    has_another_title,
                    index,
                ))
            })
            .min()
            .map(|(.., index)| index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn language(code: &str) -> Option<Language> {
        Language::read(code)
    }

    fn voice(id: i64, code: &str) -> Track {
        Track {
            id,
            language: language(code),
            title: String::new(),
            purpose: Purpose::Everyone,
            is_forced: false,
            is_default: false,
            channels: 2,
            is_drawn: false,
            file: None,
        }
    }

    fn subtitles(id: i64, code: &str) -> Track {
        Track {
            channels: 0,
            ..voice(id, code)
        }
    }

    fn forced(id: i64, code: &str) -> Track {
        Track {
            is_forced: true,
            ..subtitles(id, code)
        }
    }

    /// A Japanese film on a French console.
    fn wishes(voices: &str, subtitles: TastedSubtitles) -> Wishes {
        Wishes {
            console: language("fr-FR"),
            original: language("ja"),
            taste: Taste {
                voices: language(voices),
                subtitles,
                ..Taste::default()
            },
            choice: Choice::default(),
        }
    }

    fn film(wishes: Wishes) -> Tracks {
        Tracks::new(
            vec![voice(1, "fr"), voice(2, "ja"), voice(3, "en")],
            vec![
                forced(1, "fr"),
                subtitles(2, "en"),
                subtitles(3, "fr"),
                subtitles(4, "de"),
                subtitles(5, "es"),
            ],
            wishes,
        )
    }

    fn playing(tracks: &Tracks) -> (Option<i64>, Option<i64>) {
        (tracks.voice().map(|voice| voice.id), tracks.shown())
    }

    #[test]
    fn each_viewer_has_the_voices_and_the_subtitles_they_like() {
        let english = TastedSubtitles::In(language("en").unwrap_or_else(|| unreachable!()));
        for (voices, subtitles, expected) in [
            ("", TastedSubtitles::Console, (Some(2), Some(3))),
            ("", english.clone(), (Some(2), Some(2))),
            ("", TastedSubtitles::None, (Some(2), None)),
            ("fr", TastedSubtitles::None, (Some(1), Some(1))),
            // Hidden: the voices speak the language of the console.
            ("fr", english.clone(), (Some(1), Some(1))),
            // Voices and subtitles in the same foreign language.
            ("en", english, (Some(3), Some(2))),
        ] {
            assert_eq!(playing(&film(wishes(voices, subtitles))), expected);
        }
    }

    #[test]
    fn voices_that_are_missing_leave_the_original_with_subtitles() {
        let tracks = film(wishes("it", TastedSubtitles::None));
        assert_eq!(playing(&tracks), (Some(2), Some(3)));
        assert_eq!(tracks.missing_voices(), language("it").as_ref());
        let tracks = film(wishes("en", TastedSubtitles::None));
        assert_eq!(playing(&tracks), (Some(3), None));
        assert_eq!(tracks.missing_voices(), None);
        // A commentary does not replace them.
        let commentary = Track {
            purpose: Purpose::Commentary,
            ..voice(2, "it")
        };
        let tracks = Tracks::new(
            vec![voice(1, "ja"), commentary],
            vec![subtitles(1, "fr")],
            wishes("it", TastedSubtitles::None),
        );
        assert_eq!(playing(&tracks), (Some(1), Some(1)));
        assert_eq!(tracks.missing_voices(), language("it").as_ref());
        // They may be Italian.
        let unknown = vec![voice(1, "")];
        let tracks = Tracks::new(unknown, Vec::new(), wishes("it", TastedSubtitles::None));
        assert_eq!(tracks.missing_voices(), None);
    }

    #[test]
    fn subtitles_that_are_missing_leave_those_of_the_console() {
        let italian = TastedSubtitles::In(language("it").unwrap_or_else(|| unreachable!()));
        assert_eq!(playing(&film(wishes("", italian))), (Some(2), Some(3)));
    }

    #[test]
    fn a_film_whose_original_is_unknown_plays_as_it_asks() {
        let mut second = voice(2, "en");
        second.is_default = true;
        let tracks = Tracks::new(vec![voice(1, "fr"), second], Vec::new(), Wishes::default());
        assert_eq!(playing(&tracks), (Some(2), None));
        assert_eq!(playing(&Tracks::default()), (None, None));
    }

    #[test]
    fn a_commentary_and_a_description_are_only_played_when_chosen() {
        let with = |id, code, purpose| Track {
            purpose,
            ..voice(id, code)
        };
        let mut tracks = Tracks::new(
            vec![
                with(1, "ja", Purpose::Commentary),
                with(2, "ja", Purpose::Impaired),
                voice(3, "ja"),
            ],
            Vec::new(),
            wishes("", TastedSubtitles::Console),
        );
        assert_eq!(playing(&tracks).0, Some(3));
        // The last of the list.
        tracks.choose(List::Voices, Row::Track(2));
        assert_eq!(playing(&tracks).0, Some(1));
    }

    #[test]
    fn a_title_tells_what_a_track_is_for() {
        for (title, expected) in [
            ("", (Purpose::Everyone, false)),
            ("VFF 5.1", (Purpose::Everyone, false)),
            ("Director's Commentary", (Purpose::Commentary, false)),
            ("Audiodescription", (Purpose::Impaired, false)),
            ("English [SDH]", (Purpose::Impaired, false)),
            ("Français (Forcés)", (Purpose::Everyone, true)),
        ] {
            assert_eq!(told_by(title), expected, "{title}");
        }
    }

    #[test]
    fn the_nearest_region_is_played() {
        let canadian = [voice(1, "fr-CA"), voice(2, "fr"), voice(3, "fr-FR")];
        let french = language("fr-FR").unwrap_or_else(|| unreachable!());
        assert_eq!(spoken_in(&canadian, &french), Some(2));
        assert_eq!(spoken_in(&canadian[..2], &french), Some(1));
        assert_eq!(spoken_in(&canadian[..1], &french), Some(0));
        let chinese = [subtitles(1, "zh-CN"), subtitles(2, "zh-Hant")];
        let traditional = language("zh-TW").unwrap_or_else(|| unreachable!());
        assert_eq!(spoken_in(&chinese, &traditional), Some(1));
    }

    #[test]
    fn subtitles_follow_the_voices_until_they_are_chosen() {
        let mut tracks = film(wishes("", TastedSubtitles::Console));
        let row = |tracks: &Tracks, list, id| {
            tracks
                .rows(list, true)
                .into_iter()
                .find(|row| match row {
                    Row::Track(track) => tracks.track(list, *track).is_some_and(|it| it.id == id),
                    _ => false,
                })
                .unwrap_or(Row::NoSubtitles)
        };
        let french = row(&tracks, List::Voices, 1);
        let original = row(&tracks, List::Voices, 2);
        tracks.choose(List::Voices, french);
        assert_eq!(playing(&tracks), (Some(1), Some(1)));
        assert!(tracks.is_current(List::Subtitles, Row::NoSubtitles));
        tracks.choose(List::Voices, original);
        assert_eq!(playing(&tracks), (Some(2), Some(3)));

        let german = row(&tracks, List::Subtitles, 4);
        tracks.choose(List::Subtitles, german);
        tracks.choose(List::Voices, french);
        assert_eq!(playing(&tracks), (Some(1), Some(4)));
        tracks.choose(List::Subtitles, Row::NoSubtitles);
        assert_eq!(playing(&tracks), (Some(1), Some(1)));
    }

    #[test]
    fn a_choice_holds_for_the_next_episode() -> serde_json::Result<()> {
        let mut tracks = film(wishes("", TastedSubtitles::Console));
        tracks.choose(List::Subtitles, Row::NoSubtitles);
        let voices = tracks.rows(List::Voices, false);
        tracks.choose(List::Voices, voices[2]);
        let kept = serde_json::to_string(tracks.choice())?;

        let mut wishes = wishes("", TastedSubtitles::Console);
        wishes.choice = serde_json::from_str(&kept)?;
        assert_eq!(playing(&film(wishes.clone())), (Some(3), None));
        // Another episode tells the region, or describes the picture too.
        let described = Track {
            purpose: Purpose::Impaired,
            ..voice(8, "en")
        };
        let voices = vec![voice(7, "ja"), described, voice(9, "en-US")];
        let other = Tracks::new(voices, Vec::new(), wishes.clone());
        assert_eq!((playing(&other).0, other.missing_voices()), (Some(9), None));
        // An episode without them goes by the taste of the viewer.
        let other = Tracks::new(vec![voice(1, "fr"), voice(7, "ja")], Vec::new(), wishes);
        assert_eq!(playing(&other), (Some(7), None));
        assert_eq!(other.missing_voices(), language("en").as_ref());
        Ok(())
    }

    #[test]
    fn the_list_of_subtitles_starts_with_the_languages_of_the_viewer() {
        let ids = |tracks: &Tracks, whole| -> Vec<_> {
            tracks
                .rows(List::Subtitles, whole)
                .into_iter()
                .map(|row| match row {
                    Row::NoSubtitles => 0,
                    Row::Track(track) => tracks
                        .track(List::Subtitles, track)
                        .map_or(-2, |track| track.id),
                    Row::AllLanguages => -1,
                    Row::SecondSubtitles => -3,
                    Row::ClearVoices => -4,
                })
                .collect()
        };
        let mut tracks = film(wishes("", TastedSubtitles::Console));
        assert_eq!(ids(&tracks, false), [0, 3, -1, -3]);
        assert_eq!(ids(&tracks, true), [0, 3, 2, 4, 5, -3]);
        tracks.choose(List::Subtitles, tracks.rows(List::Subtitles, true)[3]);
        assert_eq!(ids(&tracks, false), [0, 3, 4, -1, -3]);
    }

    /// The row of the subtitles with this [`Track::id`].
    fn row(tracks: &Tracks, id: i64) -> Row {
        let place = tracks.subtitles.iter().position(|track| track.id == id);
        Row::Track(place.unwrap_or(usize::MAX))
    }

    #[test]
    fn two_viewers_each_read_their_language() {
        let mut tracks = film(wishes("", TastedSubtitles::Console));
        assert_eq!((tracks.shown(), tracks.second()), (Some(3), None));
        tracks.choose(List::SecondSubtitles, row(&tracks, 2));
        assert_eq!((tracks.shown(), tracks.second()), (Some(3), Some(2)));

        // The next episode has the same.
        let next = film(Wishes {
            choice: tracks.choice().clone(),
            ..wishes("", TastedSubtitles::Console)
        });
        assert_eq!((next.shown(), next.second()), (Some(3), Some(2)));

        // The same language is not written twice.
        tracks.choose(List::Subtitles, row(&tracks, 2));
        assert_eq!((tracks.shown(), tracks.second()), (Some(2), None));
        tracks.choose(List::Subtitles, row(&tracks, 4));
        assert_eq!((tracks.shown(), tracks.second()), (Some(4), Some(2)));

        tracks.choose(List::Subtitles, Row::NoSubtitles);
        assert_eq!((tracks.shown(), tracks.second()), (None, None));
        tracks.choose(List::Subtitles, row(&tracks, 3));
        assert_eq!(tracks.second(), None);
    }

    #[test]
    fn subtitles_for_the_hard_of_hearing_are_no_second_language() {
        let described = |id, code| Track {
            purpose: Purpose::Impaired,
            ..subtitles(id, code)
        };
        let mut tracks = Tracks::new(
            vec![voice(1, "ja")],
            vec![subtitles(1, "fr"), subtitles(2, "en"), described(3, "en")],
            wishes("", TastedSubtitles::Console),
        );
        tracks.choose(List::SecondSubtitles, row(&tracks, 2));
        assert_eq!((tracks.shown(), tracks.second()), (Some(1), Some(2)));
        tracks.choose(List::Subtitles, row(&tracks, 2));
        assert_eq!((tracks.shown(), tracks.second()), (Some(2), None));

        // Those who read one of the Chinese scripts may not read the other.
        let mut tracks = Tracks::new(
            vec![voice(1, "ja")],
            vec![subtitles(1, "zh-Hans"), subtitles(2, "zh-Hant")],
            wishes("", TastedSubtitles::Console),
        );
        tracks.choose(List::Subtitles, row(&tracks, 1));
        assert!(tracks.has(List::SecondSubtitles));
    }

    #[test]
    fn clear_voices_stay_from_an_episode_to_the_next() -> serde_json::Result<()> {
        let episode = |choice| {
            let wishes = Wishes {
                choice,
                ..wishes("", TastedSubtitles::Console)
            };
            Tracks::new(vec![voice(1, "ja")], Vec::new(), wishes)
        };
        let mut tracks = episode(Choice::default());
        assert!(tracks.has(List::Voices));
        assert!(!tracks.has_clear_voices());
        tracks.choose(List::Voices, Row::ClearVoices);

        let kept = serde_json::to_string(tracks.choice())?;
        assert!(episode(serde_json::from_str(&kept)?).has_clear_voices());
        Ok(())
    }

    #[test]
    fn a_choice_kept_by_an_earlier_version_is_read() -> serde_json::Result<()> {
        let kept = r#"{"voices":null,"subtitles":{"Like":{"language":"en","title":"","purpose":"Everyone"}}}"#;
        let tracks = film(Wishes {
            choice: serde_json::from_str(kept)?,
            ..wishes("", TastedSubtitles::Console)
        });
        assert_eq!((tracks.shown(), tracks.second()), (Some(2), None));
        assert!(!tracks.has_clear_voices());
        Ok(())
    }

    #[test]
    fn a_second_language_needs_a_first_and_a_text() {
        let has_second = |tracks: &Tracks| {
            let rows = tracks.rows(List::Subtitles, true);
            rows.contains(&Row::SecondSubtitles)
        };
        let mut tracks = film(wishes("", TastedSubtitles::None));
        assert!(!has_second(&tracks));
        tracks.choose(List::Subtitles, row(&tracks, 3));
        assert!(has_second(&tracks));

        let drawn = Track {
            is_drawn: true,
            ..subtitles(1, "en")
        };
        let tracks = Tracks::new(
            vec![voice(1, "ja")],
            vec![drawn.clone(), subtitles(2, "fr")],
            wishes("", TastedSubtitles::Console),
        );
        assert!(!has_second(&tracks));

        // The one that is text is found, whichever comes first.
        let mut tracks = Tracks::new(
            vec![voice(1, "ja")],
            vec![drawn, subtitles(2, "fr"), subtitles(3, "en")],
            wishes("", TastedSubtitles::Console),
        );
        tracks.choose(List::SecondSubtitles, row(&tracks, 3));
        assert_eq!(tracks.second(), Some(3));
    }
}
