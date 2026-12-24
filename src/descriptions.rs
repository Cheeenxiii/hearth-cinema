//! What the owner of a drive has beside the films to tell what they are: the
//! `.nfo` files that media centres write and read.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::File;
use std::io::{self, Read};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use roxmltree::{Document, Node};
use serde::{Deserialize, Serialize};
use tracing::debug;

use crate::artwork;
use crate::drive::Files;
use crate::library::{EpisodeVideo, Library, People, Title};

/// In bytes: they hold a page of text.
const LARGEST: u64 = 1 << 20;

/// Names in a list: more are of no use.
const MOST_NAMES: usize = 50;
/// The years of the films: some files have others for one that is not known.
const YEARS: RangeInclusive<i16> = 1870..=2200;

/// A file that tells what a video or a series is.
#[derive(Debug, Clone)]
pub struct Nfo {
    pub path: PathBuf,
    /// In bytes.
    pub size: u64,
    pub changed: Option<Timestamp>,
}

/// What a file tells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Description {
    pub of: Of,
    pub title: Option<String>,
    pub year: Option<i16>,
    pub synopsis: String,
    pub genres: Vec<String>,
    pub people: People,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Of {
    Film,
    Series,
    Episode,
}

/// Reads a file. `None` when it tells nothing that is understood: some only
/// hold the address of a page. An error comes from the drive.
pub fn read(file: &Path) -> io::Result<Option<Description>> {
    let mut bytes = Vec::new();
    File::open(file)?.take(LARGEST).read_to_end(&mut bytes)?;
    Ok(str::from_utf8(&bytes).ok().and_then(understand))
}

fn understand(text: &str) -> Option<Description> {
    let kinds = [
        ("</movie>", Of::Film),
        ("</tvshow>", Of::Series),
        ("</episodedetails>", Of::Episode),
    ];
    let (of, end) = kinds
        .into_iter()
        .find_map(|(end, of)| Some((of, text.find(end)? + end.len())))?;
    // An address can follow, or the other episodes of the video.
    let document = Document::parse(&text[text.find('<')?..end])
        .inspect_err(|error| debug!(%error, "a description is not understood"))
        .ok()?;
    let root = document.root_element();
    let mut genres = Vec::new();
    for genre in all(root, "genre").flat_map(|genres| genres.split(" / ")) {
        if genres.len() < MOST_NAMES && !genres.iter().any(|it| it == genre) {
            genres.push(genre.to_owned());
        }
    }
    let makers = all(root, "director").map(|name| (name, "Director"));
    let others = root.children().filter(|node| node.has_tag_name("actor"));
    let others = others.filter_map(|person| {
        let did = all(person, "type").next().unwrap_or("Actor");
        Some((all(person, "name").next()?, did))
    });
    Some(Description {
        of,
        title: all(root, "title").next().map(on_one_line),
        year: ["year", "premiered", "aired"]
            .into_iter()
            .flat_map(|name| all(root, name))
            .filter_map(|date| date.get(..4)?.parse().ok())
            .find(|year| YEARS.contains(year)),
        synopsis: all(root, "plot").next().unwrap_or_default().to_owned(),
        genres,
        people: People::new(makers.chain(others)),
    })
}

/// The texts of the elements of this name, without those that are empty.
fn all<'a>(parent: Node<'a, 'a>, name: &'a str) -> impl Iterator<Item = &'a str> {
    parent
        .children()
        .filter(move |node| node.has_tag_name(name))
        .filter_map(|node| node.text().map(str::trim))
        .filter(|text| !text.is_empty())
}

fn on_one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Gives their descriptions to the titles of a library, which still have the
/// names of their files. `told` gives what each file tells, once it is known.
pub fn describe<'a>(
    library: &mut Library,
    files: &Files,
    told: impl Fn(&Nfo) -> Option<&'a Description>,
) {
    let videos: HashMap<_, _> = files.videos.iter().map(|it| (it.id.as_str(), it)).collect();
    let of_video = |video: &str, of| {
        let descriptions = &videos.get(video)?.descriptions;
        descriptions.iter().filter_map(&told).find(|it| it.of == of)
    };
    let described = |episode: &EpisodeVideo| {
        let mut around = videos.get(episode.video.as_str())?.around();
        around.find(|directory| files.series.contains_key(*directory))
    };
    let mut series_in = HashMap::<_, BTreeSet<_>>::new();
    for (series, episodes) in &library.episodes {
        for directory in episodes.iter().filter_map(described) {
            series_in
                .entry(directory)
                .or_default()
                .insert(series.clone());
        }
    }
    // Among several series, it is told of the one that names the directory.
    let is_of = |directory: &Path, series: &Title| {
        series_in[directory].len() == 1 || artwork::is_of_series(directory, &series.name)
    };
    for title in &mut library.titles {
        let Some(episodes) = library.episodes.get_mut(&title.id) else {
            if let Some(description) = of_video(&title.id, Of::Film) {
                description.tell(title, &mut library.people);
            }
            continue;
        };
        let directory = episodes.iter().filter_map(described);
        let description = directory
            .filter(|directory| is_of(directory, title))
            .find_map(|directory| told(&files.series[directory]))
            .filter(|it| it.of == Of::Series);
        if let Some(description) = description {
            description.tell(title, &mut library.people);
        }
        for episode in episodes {
            if let Some(description) = of_video(&episode.video, Of::Episode) {
                if let Some(name) = &description.title {
                    episode.episode.name.clone_from(name);
                }
                episode.synopsis.clone_from(&description.synopsis);
            }
        }
    }
}

impl Description {
    fn tell(&self, title: &mut Title, people: &mut BTreeMap<String, People>) {
        if let Some(name) = &self.title {
            title.name.clone_from(name);
        }
        title.year = self.year.or(title.year);
        title.synopsis.clone_from(&self.synopsis);
        title.genres.clone_from(&self.genres);
        people.insert(title.id.clone(), self.people.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_is_described() -> Result<(), &'static str> {
        let film = understand(
            "\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>
            <movie>
                <title>L'Été
                    &amp; la mer</title>
                <year>0</year>
                <premiered>2012-06-01</premiered>
                <plot> Un été. </plot>
                <genre>Drame / Comédie</genre>
                <genre>Romance</genre>
                <genre>Drame</genre>
                <director>Ann Lee</director>
                <actor><name>Sam Roy</name><role>Lui</role></actor>
                <actor><name>Max Ray</name><type>Producer</type></actor>
                <actor><name>Eve Day</name><type>Creator</type></actor>
                <actor><name/></actor>
            </movie>
            https://films.example.org/1",
        )
        .ok_or("not understood")?;
        let expected = Description {
            of: Of::Film,
            title: Some("L'Été & la mer".to_owned()),
            year: Some(2012),
            synopsis: "Un été.".to_owned(),
            genres: ["Drame", "Comédie", "Romance"].map(str::to_owned).into(),
            people: People {
                makers: vec!["Ann Lee".to_owned(), "Eve Day".to_owned()],
                actors: vec!["Sam Roy".to_owned()],
            },
        };
        assert_eq!(film, expected);
        Ok(())
    }

    #[test]
    fn the_first_episode_of_a_video_names_it() {
        let text = ["One", "Two"]
            .map(|title| format!("<episodedetails><title>{title}</title></episodedetails>"));
        let episode = understand(&text.concat());
        assert_eq!(episode.and_then(|it| it.title).as_deref(), Some("One"));
    }

    #[test]
    fn what_is_no_description_is_left_out() {
        for text in [
            "",
            "https://films.example.org/1",
            "<movie><title>",
            "<html></html>",
        ] {
            assert_eq!(understand(text), None, "{text}");
        }
    }
}
