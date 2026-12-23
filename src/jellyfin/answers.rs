//! The parts of the server's answers that are read. The server leaves out the
//! fields that it has nothing for.

use std::collections::BTreeMap;

use jiff::Timestamp;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use tracing::warn;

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
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Version {
    #[serde(default)]
    pub id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum ItemKind {
    Movie,
    Series,
    Episode,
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
}
