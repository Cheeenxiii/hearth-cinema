//! The parts of the server's answers that are read. Fields that a version of
//! the server leaves out are absent here too.

use std::collections::BTreeMap;

use jiff::Timestamp;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Items {
    pub items: Vec<Item>,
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
    pub date_created: Option<Timestamp>,
    #[serde(default)]
    pub user_data: UserData,
    #[serde(default)]
    pub image_tags: BTreeMap<String, String>,
    #[serde(default)]
    pub backdrop_image_tags: Vec<String>,
    pub series_id: Option<String>,
    /// The season.
    pub parent_index_number: Option<u32>,
    pub index_number: Option<u32>,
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
    pub last_played_date: Option<Timestamp>,
}
