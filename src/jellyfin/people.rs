//! Who made the films and the series, and who plays in them.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::{Result, Server, Session};
use crate::library::People;

/// As many as an address holds with ease.
pub const TITLES_PER_REQUEST: usize = 100;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Titles {
    items: Vec<Title>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Title {
    id: String,
    #[serde(default)]
    people: Vec<Person>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Person {
    #[serde(default)]
    name: String,
    #[serde(rename = "Type", default)]
    kind: String,
}

impl Server {
    /// The people of these titles, of which there are [`TITLES_PER_REQUEST`] at
    /// most; none for a title that the server knows nothing about.
    pub fn people(&self, session: &Session, titles: &[String]) -> Result<BTreeMap<String, People>> {
        let query = [
            ("userId", session.viewer.as_str()),
            ("ids", &titles.join(",")),
            ("fields", "People"),
            ("enableImages", "false"),
            ("enableUserData", "false"),
            ("enableTotalRecordCount", "false"),
        ];
        let answer: Titles = self.get("Items", &query, Some(&session.token))?;
        let told = answer.items.into_iter();
        let mut people: BTreeMap<_, _> = told.map(|it| (it.id, sort(&it.people))).collect();
        for title in titles {
            people.entry(title.clone()).or_default();
        }
        Ok(people)
    }
}

fn sort(people: &[Person]) -> People {
    People::new(people.iter().map(|it| (it.name.as_str(), it.kind.as_str())))
}
