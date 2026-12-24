//! The films that are both on the server and on a drive. The viewer sees the one
//! of the server, and plays the one of the drive, as they would a download.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::mem;

use jiff::Timestamp;

use crate::artwork::Gallery;
use crate::library::{Kind, Library, Pictures, Started, Title, Watched};
use crate::pictures;
use crate::search;

/// How far apart the lengths of two copies are, at most, as a part of the
/// longer: another cut of a film, or a faster one, is another film.
const APART: f64 = 0.01;

/// The film of the server that each film of the drives is a copy of, by their
/// [`Title::id`].
pub type Twins = BTreeMap<String, String>;

pub fn find(on_server: &Library, on_drives: &Library) -> Twins {
    let mut copies = HashMap::<_, Vec<_>>::new();
    for film in films(on_drives) {
        let name = search::words(&film.name);
        if !name.is_empty() {
            copies.entry(name).or_default().push(film);
        }
    }
    if copies.is_empty() {
        return Twins::new();
    }
    let mut closest = HashMap::new();
    for film in films(on_server) {
        for copy in copies.get(&search::words(&film.name)).into_iter().flatten() {
            let Some(apart) = apart(film, copy) else {
                continue;
            };
            let (least, twin) = closest.entry(&copy.id).or_insert((apart, &film.id));
            if apart < *least {
                (*least, *twin) = (apart, &film.id);
            }
        }
    }
    let twins = closest.into_iter();
    twins
        .map(|(copy, (_, film))| (copy.clone(), film.clone()))
        .collect()
}

fn films(library: &Library) -> impl Iterator<Item = &Title> {
    library.titles.iter().filter(|it| it.kind == Kind::Film)
}

/// By how many years and by which part of their lengths two films with the same
/// name differ; `None` when they are not the same. The years can be those of
/// two releases.
fn apart(one: &Title, other: &Title) -> Option<(u16, f64)> {
    let years = one.year?.abs_diff(other.year?);
    let (one, other) = (one.length?, other.length?);
    let lengths = (one - other).abs() / one.max(other);
    (years <= 1 && lengths <= APART).then_some((years, lengths))
}

/// What a film of a drive adds to its twin.
struct Copy {
    film: Title,
    started: Option<Started>,
}

impl Copy {
    /// When the viewer last watched it.
    fn date(&self) -> Option<Timestamp> {
        last(&self.film, self.started.as_ref().and_then(|it| it.date))
    }
}

/// Puts the titles of the drives in a library, but for each twin only the film
/// of the server, even when the library is without those of the server. The
/// viewer goes on from where they were last in either.
pub fn unite(library: &mut Library, mut drives: Library, on_server: &Library, twins: Twins) {
    if twins.is_empty() {
        library.join(drives);
        return;
    }
    let copies = take_copies(&mut drives, &twins);
    let here: HashSet<_> = library.titles.iter().map(|it| it.id.clone()).collect();
    let is_missing = |id: &String| copies.contains_key(id) && !here.contains(id);
    let missing = on_server.titles.iter().filter(|it| is_missing(&it.id));
    let started = on_server.started.iter().filter(|it| is_missing(&it.title));
    library.join(Library {
        titles: missing.cloned().collect(),
        started: started.cloned().collect(),
        ..Library::default()
    });

    let dates: HashMap<_, _> = library
        .started
        .iter()
        .map(|it| (it.title.clone(), it.date))
        .collect();
    let mut watched_last = HashMap::new();
    for film in &mut library.titles {
        let date = last(film, dates.get(&film.id).copied().flatten());
        let Some(copy) = copies.get(&film.id) else {
            continue;
        };
        film.watched = film.watched.max(copy.film.watched);
        if copy.date() > date {
            watched_last.insert(film.id.clone(), copy.started.as_ref());
        }
    }
    library
        .started
        .retain(|it| !watched_last.contains_key(&it.title));
    let started = watched_last.into_iter().filter_map(|(film, started)| {
        Some(Started {
            title: film.clone(),
            video: film,
            ..started?.clone()
        })
    });
    library.started.extend(started);
    library.join(drives);
    library.twins = twins;
}

/// The pictures of the copies, in the place of those of the films of the server.
pub fn pictures(on_server: &Library, twins: &Twins, on_drives: &Gallery) -> Gallery {
    let films: HashMap<_, _> = on_server.titles.iter().map(|it| (&it.id, it)).collect();
    let mut pictures = Gallery::new();
    for (copy, film) in twins {
        let Some(film) = films.get(film) else {
            continue;
        };
        let Pictures {
            poster,
            backdrop,
            logo,
        } = &film.pictures;
        for (kind, version) in [
            (pictures::Kind::Poster, poster),
            (pictures::Kind::Backdrop, backdrop),
            (pictures::Kind::Logo, logo),
        ] {
            if let Some((art, version)) = on_drives.get(&(kind, copy.clone())).zip(version.clone())
            {
                pictures.insert((kind, film.id.clone()), art.clone().in_place_of(version));
            }
        }
    }
    pictures
}

/// Takes the twins off the titles of the drives, by the film of the server. Of
/// two copies, the one watched last stays.
fn take_copies(drives: &mut Library, twins: &Twins) -> HashMap<String, Copy> {
    let (started, others) = mem::take(&mut drives.started)
        .into_iter()
        .partition::<Vec<_>, _>(|started| twins.contains_key(&started.title));
    drives.started = others;
    let mut started: HashMap<_, _> = started
        .into_iter()
        .map(|it| (it.title.clone(), it))
        .collect();
    let mut copies = HashMap::<_, Copy>::new();
    for film in mem::take(&mut drives.titles) {
        let Some(twin) = twins.get(&film.id) else {
            drives.titles.push(film);
            continue;
        };
        drives.people.remove(&film.id);
        let copy = Copy {
            started: started.remove(&film.id),
            film,
        };
        if copies
            .get(twin)
            .is_none_or(|other| copy.date() > other.date())
        {
            copies.insert(twin.clone(), copy);
        }
    }
    copies
}

/// When the viewer last watched a film, which may be under way since `started`.
fn last(film: &Title, started: Option<Timestamp>) -> Option<Timestamp> {
    match film.watched {
        Watched::Whole(date) => date.max(started),
        Watched::Never | Watched::Partly => started,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artwork::Art;

    fn film(id: &str, name: &str, year: Option<i16>, minutes: u32) -> Title {
        Title {
            id: id.to_owned(),
            kind: Kind::Film,
            name: name.to_owned(),
            year,
            synopsis: String::new(),
            genres: Vec::new(),
            length: Some(f64::from(minutes) * 60.0),
            added: None,
            watched: Watched::Never,
            pictures: Pictures::default(),
            original_language: None,
            is_listed: false,
            on_drive: id.starts_with("drive"),
            is_downloaded: false,
        }
    }

    fn left(mut film: Title, position: f64, second: i64) -> Library {
        film.watched = Watched::Partly;
        Library {
            started: vec![Started {
                title: film.id.clone(),
                video: film.id.clone(),
                episode: None,
                position,
                length: film.length,
                date: Timestamp::from_second(second).ok(),
            }],
            titles: vec![film],
            ..Library::default()
        }
    }

    fn ids(library: &Library) -> Vec<&str> {
        library.titles.iter().map(|it| it.id.as_str()).collect()
    }

    fn places(library: &Library) -> Vec<(&str, &str, f64)> {
        let started = library.started.iter();
        started
            .map(|it| (it.title.as_str(), it.video.as_str(), it.position))
            .collect()
    }

    fn of(films: Vec<Title>) -> Library {
        Library {
            titles: films,
            ..Library::default()
        }
    }

    fn united(mut library: Library, drives: Library, on_server: &Library) -> Library {
        let twins = find(on_server, &drives);
        unite(&mut library, drives, on_server, twins);
        library
    }

    #[test]
    fn only_the_same_film_is_a_twin() {
        let mut unknown = film("server", "?", Some(2010), 100);
        for (name, year, minutes, is_twin) in [
            ("L’ete", Some(2010), 199, true),
            ("L'Été", Some(2011), 200, true),
            ("L'Été", None, 200, false),
            ("L'Été", Some(1990), 200, false),
            ("L'Été", Some(2010), 191, false),
            ("L'Été 2", Some(2010), 200, false),
        ] {
            let on_server = of(vec![film("server", "L'Été", Some(2010), 200)]);
            let twins = find(&on_server, &of(vec![film("drive", name, year, minutes)]));
            assert_eq!(!twins.is_empty(), is_twin, "{name} {year:?} {minutes}");
        }
        let nameless = of(vec![film("drive", "!", Some(2010), 100)]);
        assert!(find(&of(vec![unknown.clone()]), &nameless).is_empty());
        unknown.name = "!".to_owned();
        unknown.length = None;
        assert!(find(&of(vec![unknown]), &nameless).is_empty());
    }

    #[test]
    fn the_twin_is_the_closest_film() {
        let on_server = of(vec![
            film("before", "Carrie", Some(2012), 100),
            film("longer", "Carrie", Some(2013), 101),
            film("same", "Carrie", Some(2013), 100),
        ]);
        let twins = find(
            &on_server,
            &of(vec![film("drive", "Carrie", Some(2013), 100)]),
        );
        assert_eq!(twins["drive"], "same");
    }

    #[test]
    fn the_viewer_goes_on_from_the_copy_watched_last() {
        let on_server = left(film("server", "Dune", Some(2021), 100), 60.0, 10);
        for (second, position) in [(5, 60.0), (20, 90.0)] {
            let drives = left(film("drive", "Dune", Some(2021), 100), 90.0, second);
            // With the server, and while it is away.
            for library in [on_server.clone(), Library::default()] {
                let library = united(library, drives.clone(), &on_server);
                assert_eq!(ids(&library), ["server"]);
                assert_eq!(places(&library), [("server", "server", position)]);
            }
        }
    }

    #[test]
    fn a_film_watched_to_its_end_on_a_drive_is_not_under_way() {
        let on_server = left(film("server", "Dune", Some(2021), 100), 60.0, 10);
        let watched = Watched::Whole(Timestamp::from_second(20).ok());
        let mut seen = film("drive", "Dune", Some(2021), 100);
        seen.watched = watched;
        let library = united(on_server.clone(), of(vec![seen]), &on_server);
        assert_eq!(places(&library), []);
        assert_eq!(library.titles[0].watched, watched);
    }

    #[test]
    fn two_copies_are_one_film_among_the_others() {
        let on_server = of(vec![
            film("server", "Dune", Some(2021), 100),
            film("away", "Other", Some(2000), 90),
        ]);
        let mut drives = left(film("drive 1", "Dune", Some(2021), 100), 90.0, 5);
        drives.titles.push(film("drive 2", "Dune", Some(2021), 101));
        drives
            .titles
            .push(film("drive 3", "Alone", Some(2021), 101));
        let library = united(Library::default(), drives, &on_server);
        assert_eq!(ids(&library), ["drive 3", "server"]);
        assert_eq!(places(&library), [("server", "server", 90.0)]);
        assert_eq!(library.twin_of("drive 2"), "server");
        assert_eq!(library.twin_of("drive 3"), "drive 3");
    }

    #[test]
    fn what_was_watched_once_stays_so() {
        let watched = Watched::Whole(Timestamp::from_second(5).ok());
        let on_server = left(film("server", "Dune", Some(2021), 100), 60.0, 10);
        let mut seen = film("drive", "Dune", Some(2021), 100);
        seen.watched = watched;
        let library = united(on_server.clone(), of(vec![seen]), &on_server);
        assert_eq!(library.titles[0].watched, watched);
        assert_eq!(places(&library), [("server", "server", 60.0)]);
    }

    #[test]
    fn a_copy_lends_its_pictures_to_the_film() {
        let mut film = film("server", "Dune", Some(2021), 100);
        film.pictures.poster = Some("new".to_owned());
        let twins = Twins::from([("drive".to_owned(), "server".to_owned())]);
        let art = Art::of_server("poster.jpg".into(), "old".to_owned());
        let on_drives = [pictures::Kind::Poster, pictures::Kind::Logo]
            .map(|kind| ((kind, "drive".to_owned()), art.clone()));
        let lent = pictures(&of(vec![film]), &twins, &on_drives.into());
        let key = (pictures::Kind::Poster, "server".to_owned());
        let poster = Art::of_server("poster.jpg".into(), "new".to_owned());
        assert_eq!(lent, Gallery::from([(key, poster)]));
    }
}
