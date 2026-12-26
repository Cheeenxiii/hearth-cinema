//! The parts of the server's answers that are read. The server leaves out the
//! fields that it has nothing for.

use std::collections::BTreeMap;

use jiff::Timestamp;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use tracing::warn;

use super::library::seconds;
use crate::owed::Mark;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Items {
    #[serde(deserialize_with = "readable")]
    pub items: Vec<Item>,
}

/// One item that makes no sense does not hide the others.
fn readable<'de, D: Deserializer<'de>>(answer: D) -> Result<Vec<Item>, D::Error> {
    let items = Vec::<Value>::deserialize(answer)?;
    Ok(items
        .into_iter()
        .filter_map(|item| {
            serde_json::from_value(item)
                .inspect_err(|error| warn!(%error, "a title of the server is not read"))
                .ok()
        })
        .collect())
}

/// The server leaves out the offset of some dates, which are in universal time.
fn date<'de, D: Deserializer<'de>>(answer: D) -> Result<Option<Timestamp>, D::Error> {
    let Some(date) = Option::<String>::deserialize(answer)? else {
        return Ok(None);
    };
    Ok(date
        .parse()
        .or_else(|_| format!("{date}Z").parse())
        .inspect_err(|error| warn!(%error, "a date of the server is not read"))
        .ok())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Segments {
    pub items: Vec<Segment>,
}

/// A part of a video.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Segment {
    #[serde(rename = "Type")]
    pub kind: String,
    pub start_ticks: i64,
    pub end_ticks: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Item {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(rename = "Type")]
    pub kind: ItemKind,
    pub production_year: Option<i16>,
    #[serde(default)]
    pub overview: String,
    #[serde(default)]
    pub genres: Vec<String>,
    pub run_time_ticks: Option<i64>,
    #[serde(default, deserialize_with = "date")]
    pub date_created: Option<Timestamp>,
    #[serde(default)]
    pub user_data: UserData,
    #[serde(default)]
    pub image_tags: BTreeMap<String, String>,
    #[serde(default)]
    pub backdrop_image_tags: Vec<String>,
    pub series_id: Option<String>,
    pub series_name: Option<String>,
    /// The versions of a film, each an item of its own.
    #[serde(default)]
    pub media_sources: Vec<Version>,
    /// The season.
    pub parent_index_number: Option<u32>,
    pub index_number: Option<u32>,
    /// Several can follow each other, separated by commas. Servers before 12
    /// do not tell it.
    pub original_language: Option<String>,
    #[serde(default)]
    pub media_streams: Vec<Stream>,
    /// Of a channel.
    pub channel_number: Option<String>,
    /// These are of a programme.
    pub channel_id: Option<String>,
    pub episode_title: Option<String>,
    #[serde(default, deserialize_with = "date")]
    pub start_date: Option<Timestamp>,
    #[serde(default, deserialize_with = "date")]
    pub end_date: Option<Timestamp>,
}

/// How a channel can be played.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Playable {
    #[serde(default)]
    pub media_sources: Vec<PlayableSource>,
    pub play_session_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct PlayableSource {
    pub id: String,
    /// How the server reads it.
    #[serde(default)]
    pub protocol: String,
    pub live_stream_id: Option<String>,
    /// Where the server gives it in another form.
    pub transcoding_url: Option<String>,
}

/// The picture, voices or subtitles of a video.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Stream {
    #[serde(rename = "Type")]
    pub kind: String,
    pub index: u32,
    pub codec: String,
    pub language: String,
    pub title: String,
    pub is_forced: bool,
    pub is_hearing_impaired: bool,
    /// In a file of its own.
    pub is_external: bool,
    pub is_text_subtitle_stream: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct User {
    #[serde(default)]
    pub name: String,
    pub primary_image_tag: Option<String>,
    #[serde(default)]
    pub configuration: Configuration,
}

/// What the viewer likes, on every device.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Configuration {
    pub audio_language_preference: Option<String>,
    pub subtitle_language_preference: Option<String>,
    pub subtitle_mode: SubtitleMode,
    pub enable_next_episode_auto_play: Option<bool>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub enum SubtitleMode {
    None,
    OnlyForced,
    /// Any of the modes that show whole subtitles.
    #[default]
    #[serde(other)]
    Whole,
}

/// A language that the server knows.
#[derive(Debug, Deserialize)]
pub struct Culture {
    /// Longer for one with a region, and empty for many.
    #[serde(rename = "TwoLetterISOLanguageName", default)]
    pub short_name: String,
    #[serde(rename = "ThreeLetterISOLanguageName")]
    pub name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Version {
    #[serde(default)]
    pub id: String,
    /// Of its file, in bytes.
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum ItemKind {
    Movie,
    Series,
    Episode,
    TvChannel,
    #[serde(other)]
    Other,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct UserData {
    pub playback_position_ticks: i64,
    pub played: bool,
    /// Of a film, or of the episodes of a series.
    pub played_percentage: f64,
    #[serde(deserialize_with = "date")]
    pub last_played_date: Option<Timestamp>,
    pub is_favorite: bool,
}

impl UserData {
    pub fn mark(&self) -> Option<Mark> {
        Mark::new(seconds(self.playback_position_ticks), self.played)
    }
}
