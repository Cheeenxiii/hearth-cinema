//! The titles that are both on the server and on a drive. The viewer sees the
//! one of the server, and plays the videos of the drive, as they would downloads.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::mem;

use hearth_kit::words::words_of;
use jiff::Timestamp;

use crate::artwork::Gallery;
use crate::library::{self, EpisodeVideo, Kind, Library, Pictures, Started, Title, Watched};
use crate::pictures;

/// How far apart the lengths of two copies are, at most, as a part of the
/// longer: another cut of a film, or a faster one, is another film.
const APART: f64 = 0.01;

/// What each title of the drives, and each of their episodes, is a copy of on
/// the server, by their identifiers.
pub type Twins = BTreeMap<String, String>;

pub fn find(on_server: &Library, on_drives: &Library) -> Twins {
    let key = |title: &Title| (title.kind, words_of(&title.name));
    let mut alike = HashMap::<_, Vec<_>>::new();
    for copy in &on_drives.titles {
        alike.insert(key(copy), Vec::new());
    }
    if alike.is_empty() {
        return Twins::new();
    }
    for title in &on_server.titles {
        let key = key(title);
        if !key.1.is_empty()
            && let Some(alike) = alike.get_mut(&key)
        {
            alike.push(title);
        }
    }
    let mut twins = Twins::new();
    for copy in &on_drives.titles {
        let alike = &alike[&key(copy)];
        let twin = match copy.kind {
            Kind::Film => same_film(copy, alike),
            Kind::Series => same_series(copy, alike),
        };
        let Some(twin) = twin else {
            continue;
        };
        twins.insert(copy.id.clone(), twin.id.clone());
        let episodes = on_server.episodes(&twin.id);
        for copy in on_drives.episodes(&copy.id) {
            if let Some(twin) = episodes.iter().find(|it| it.is_same(copy)) {
                twins.insert(copy.video.clone(), twin.video.clone());
            }
        }
    }
    twins
}

/// The closest of the films with the same name. Their years can be those of two
/// releases.
fn same_film<'a>(copy: &Title, alike: &[&'a Title]) -> Option<&'a Title> {
    let apart = |film: &Title| {
        let years = copy.year?.abs_diff(film.year?);
        let (one, other) = (copy.length?, film.length?);
        let lengths = (one - other).abs() / one.max(other);
        (years <= 1 && lengths <= APART).then_some((years, lengths))
    };
    let films = alike.iter().filter_map(|film| Some((apart(film)?, *film)));
    let closest = films.min_by(|((years, lengths), _), ((other_years, other_lengths), _)| {
        years
            .cmp(other_years)
            .then(lengths.total_cmp(other_lengths))
    });
    closest.map(|(_, film)| film)
}

/// The closest of the series with the same name, or the only one when the year
/// is not known.
fn same_series<'a>(copy: &Title, alike: &[&'a Title]) -> Option<&'a Title> {
    let apart = |series: &Title| Some(copy.year?.abs_diff(series.year?));
    if let [only] = alike {
        return apart(only).is_none_or(|years| years <= 1).then_some(only);
    }
    let series = alike
        .iter()
        .filter_map(|series| Some((apart(series)?, *series)));
    let closest = series
        .filter(|(years, _)| *years <= 1)
        .min_by_key(|(years, _)| *years);
    closest.map(|(_, series)| series)
}

/// What the title of a drive adds to its twin.
struct Copy {
    title: Title,
    started: Option<Started>,
    episodes: Vec<EpisodeVideo>,
}

impl Copy {
    /// When the viewer last watched it.
    fn date(&self) -> Option<Timestamp> {
        last(&self.title, self.started.as_ref().and_then(|it| it.date))
    }

    /// Both copies are of the same title.
    fn add(&mut self, other: Self) {
        if other.date() > self.date() {
            (self.title, self.started) = (other.title, other.started);
        }
        self.episodes.extend(other.episodes);
    }
}

/// Puts the titles of the drives in a library, but for each twin only the title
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
    let is_playable =
        |it: &&Started| it.episode.is_none() || twins.values().any(|video| *video == it.video);
    library.join(Library {
        titles: missing.cloned().collect(),
        started: started.filter(is_playable).cloned().collect(),
        ..Library::default()
    });
    for (series, copy) in &copies {
        // The server is yet to give those of a series that it has.
        let is_known = !here.contains(series) || library.episodes.contains_key(series);
        if copy.title.kind == Kind::Series && is_known {
            unite_episodes(library, series, &copy.episodes, on_server);
        }
    }

    let dates: HashMap<_, _> = library
        .started
        .iter()
        .map(|it| (it.title.clone(), it.date))
        .collect();
    let mut watched_last = HashMap::new();
    for title in &mut library.titles {
        let Some(copy) = copies.get(&title.id) else {
            continue;
        };
        let date = last(title, dates.get(&title.id).copied().flatten());
        title.watched = title.watched.max(match title.kind {
            Kind::Film => copy.title.watched,
            // The drive may not have all the episodes.
            Kind::Series => copy.title.watched.min(Watched::Partly),
        });
        let is_followed = library.episodes.contains_key(&title.id);
        if !is_followed && copy.date() > date {
            watched_last.insert(title.id.clone(), copy.started.as_ref());
        }
    }
    library
        .started
        .retain(|it| !watched_last.contains_key(&it.title));
    let started = watched_last.into_iter().filter_map(|(title, started)| {
        let started = started?;
        let twin = twins.get(&started.video);
        Some(Started {
            title,
            video: twin.unwrap_or(&started.video).clone(),
            on_drive: twin.is_none(),
            ..started.clone()
        })
    });
    library.started.extend(started);
    library.join(drives);
    library.twins = twins;
}

/// Adds the episodes of a drive to those that a library has of a series, and
/// goes on from the last one watched, wherever it is.
fn unite_episodes(
    library: &mut Library,
    series: &str,
    copies: &[EpisodeVideo],
    on_server: &Library,
) {
    let here = library.episodes.remove(series).unwrap_or_default();
    let mut episodes = on_server.episodes(series).to_vec();
    library::join_episodes(&mut episodes, &here);
    library::join_episodes(&mut episodes, copies);
    // One that is away still counts: nothing is skipped.
    let followed = library::go_on(series, &episodes);
    let playable = here.iter().chain(copies);
    episodes.retain(|it| playable.clone().any(|other| other.is_same(it)));

    let mut started = library.started.iter();
    let known = started.find(|it| it.title == series).and_then(|it| it.date);
    if let Some((date, next)) = followed
        && Some(date) >= known
    {
        library.started.retain(|it| it.title != series);
        let is_here = |next: &Started| episodes.iter().any(|it| it.video == next.video);
        library.started.extend(next.filter(is_here));
    }
    library.episodes.insert(series.to_owned(), episodes);
}

/// The series with a twin whose episodes are yet to be read, or were read
/// before the viewer went on, or back, elsewhere.
pub fn to_read<'a>(
    on_server: &'a Library,
    twins: &'a Twins,
) -> impl Iterator<Item = &'a str> + use<'a> {
    let twins: HashSet<_> = twins.values().collect();
    let titles = on_server.titles.iter();
    let series = titles.filter(move |it| it.kind == Kind::Series && twins.contains(&it.id));
    let is_behind = |series: &&Title| {
        let Some(episodes) = on_server.episodes.get(&series.id) else {
            return true;
        };
        let started = on_server.started.iter().find(|it| it.title == series.id);
        let known = episodes.iter().filter_map(|it| it.date).max();
        let next = library::go_on(&series.id, episodes).and_then(|(_, next)| next);
        last(series, started.and_then(|it| it.date)) > known
            || next.map(|it| it.video).as_ref() != started.map(|it| &it.video)
    };
    series.filter(is_behind).map(|it| it.id.as_str())
}

/// Takes the twins off the titles of the drives, by the title of the server.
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
    for title in mem::take(&mut drives.titles) {
        let Some(twin) = twins.get(&title.id) else {
            drives.titles.push(title);
            continue;
        };
        drives.people.remove(&title.id);
        let copy = Copy {
            started: started.remove(&title.id),
            episodes: drives.episodes.remove(&title.id).unwrap_or_default(),
            title,
        };
        if let Some(other) = copies.get_mut(twin) {
            other.add(copy);
        } else {
            copies.insert(twin.clone(), copy);
        }
    }
    copies
}

/// The pictures of the copies, in the place of those of the server.
pub fn pictures(on_server: &Library, twins: &Twins, on_drives: &Gallery) -> Gallery {
    let mut versions = HashMap::<_, Vec<_>>::new();
    for title in &on_server.titles {
        let Pictures {
            poster,
            backdrop,
            logo,
        } = &title.pictures;
        let of_title = [
            (pictures::Kind::Poster, poster),
            (pictures::Kind::Backdrop, backdrop),
            (pictures::Kind::Logo, logo),
        ];
        versions.insert(&title.id, of_title.into());
    }
    for episode in on_server.episodes.values().flatten() {
        let still = (pictures::Kind::Still, &episode.episode.still);
        versions.insert(&episode.video, vec![still]);
    }
    let mut lent = Gallery::new();
    for (copy, twin) in twins {
        for (kind, version) in versions.get(twin).into_iter().flatten() {
            let art = on_drives.get(&(*kind, copy.clone()));
            if let Some((art, version)) = art.zip(version.as_ref()) {
                let art = art.clone().in_place_of(version.clone());
                lent.insert((*kind, twin.clone()), art);
            }
        }
    }
    lent
}

/// When the viewer last watched a title, which may be under way since `started`.
fn last(title: &Title, started: Option<Timestamp>) -> Option<Timestamp> {
    match title.watched {
        Watched::Whole(date) => date.max(started),
        Watched::Never | Watched::Partly => started,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artwork::Art;
    use crate::library::Episode;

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
                on_drive: film.on_drive,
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

    fn series(id: &str, year: Option<i16>, episodes: &[(u32, bool)]) -> Library {
        let mut title = film(id, "Lost", year, 40);
        title.kind = Kind::Series;
        let episodes = episodes.iter().map(|&(number, watched)| EpisodeVideo {
            video: format!("{id} {number}"),
            episode: Episode {
                name: id.to_owned(),
                season: Some(1),
                number: Some(number),
                still: None,
            },
            synopsis: String::new(),
            length: title.length,
            size: None,
            position: 0.0,
            watched,
            date: None,
            on_drive: title.on_drive,
        });
        Library {
            episodes: BTreeMap::from([(id.to_owned(), episodes.collect())]),
            titles: vec![title],
            ..Library::default()
        }
    }

    fn videos(library: &Library) -> Vec<(&str, bool)> {
        let episodes = library.episodes("server").iter();
        episodes.map(|it| (it.video.as_str(), it.watched)).collect()
    }

    #[test]
    fn a_series_has_the_episodes_of_both() {
        let on_server = series("server", Some(2004), &[(1, false), (2, false)]);
        let drives = series("drive", None, &[(2, true), (3, false)]);
        let both = united(on_server.clone(), drives.clone(), &on_server);
        assert_eq!(ids(&both), ["server"]);
        let of_server = [("server 1", false), ("server 2", true), ("drive 3", false)];
        assert_eq!(videos(&both), of_server);
        // Those of the server cannot be played while it is away.
        let away = united(Library::default(), drives.clone(), &on_server);
        assert_eq!(videos(&away), of_server[1..]);
        // They are yet to be read.
        let mut unread = on_server;
        unread.episodes.clear();
        let unread = united(unread.clone(), drives, &unread);
        assert!(!unread.episodes.contains_key("server"));
        assert_eq!(ids(&unread), ["server"]);
    }

    /// The viewer left an episode there, or watched it to its end.
    fn leave(library: &mut Library, video: &str, position: Option<f64>, second: i64) {
        let episodes = library.episodes.values_mut().flatten();
        for episode in episodes.filter(|it| it.video == video) {
            episode.position = position.unwrap_or_default();
            episode.watched = position.is_none();
            episode.date = Timestamp::from_second(second).ok();
        }
    }

    #[test]
    fn a_series_goes_on_from_the_last_episode_watched_on_either() {
        let unseen = |numbers: &[u32]| numbers.iter().map(|it| (*it, false)).collect::<Vec<_>>();
        for (on_server, on_drive, left, goes_on) in [
            (&[1, 2, 4][..], &[3, 5][..], "drive 3", Some("server 4")),
            (&[1, 2, 4], &[3], "server 2", Some("drive 3")),
            (&[1, 2], &[3, 3], "drive 3", None),
            (&[1, 2], &[3, 3, 4], "drive 3", Some("drive 4")),
            (&[1, 2], &[1, 2], "drive 1", Some("server 2")),
        ] {
            let mut on_server = series("server", Some(2004), &unseen(on_server));
            let mut drives = series("drive", None, &unseen(on_drive));
            leave(&mut on_server, left, None, 9);
            leave(&mut drives, left, None, 9);
            // Another was left before, and the server knows no better.
            leave(&mut on_server, "server 1", Some(300.0), 5);
            on_server.started = vec![Started {
                date: Timestamp::from_second(5).ok(),
                ..on_server.episodes["server"][0].start("server")
            }];
            let library = united(on_server.clone(), drives, &on_server);
            let started = library.started.iter().map(|it| it.video.as_str());
            assert_eq!(
                started.collect::<Vec<_>>(),
                Vec::from_iter(goes_on),
                "{left}"
            );
        }
    }

    #[test]
    fn an_old_place_on_a_drive_does_not_come_back() {
        let mut on_server = series("server", Some(2004), &[(1, false), (2, false)]);
        leave(&mut on_server, "server 2", None, 9);
        let mut drives = series("drive", None, &[(0, false), (2, false)]);
        leave(&mut drives, "drive 0", Some(600.0), 5);
        let library = united(on_server.clone(), drives, &on_server);
        assert_eq!(places(&library), []);
        assert_eq!(videos(&library)[2], ("server 2", true));
    }

    #[test]
    fn what_the_server_heard_since_counts_before_its_episodes_are_read_again() {
        let mut on_server = series("server", Some(2004), &[(1, false), (2, false)]);
        on_server.started = vec![Started {
            date: Timestamp::from_second(9).ok(),
            ..on_server.episodes["server"][1].start("server")
        }];
        let mut drives = series("drive", None, &[(1, false)]);
        leave(&mut drives, "drive 1", Some(600.0), 5);
        let library = united(on_server.clone(), drives.clone(), &on_server);
        assert_eq!(places(&library), [("server", "server 2", 0.0)]);
        // While it is away, nothing that follows is here.
        let away = united(Library::default(), drives, &on_server);
        assert_eq!(places(&away), [("server", "server 1", 600.0)]);
    }

    #[test]
    fn a_series_goes_on_from_the_drive_before_the_server_gives_its_episodes() {
        let on_server = series("server", Some(2004), &[]);
        let unread = of(on_server.titles);
        let mut drives = series("drive", None, &[(1, false)]);
        leave(&mut drives, "drive 1", Some(600.0), 5);
        drives.started = vec![Started {
            date: Timestamp::from_second(5).ok(),
            ..drives.episodes["drive"][0].start("drive")
        }];
        let library = united(unread.clone(), drives, &unread);
        assert_eq!(places(&library), [("server", "drive 1", 600.0)]);
        assert!(library.started[0].on_drive);
    }

    #[test]
    fn episodes_are_read_again_once_the_viewer_went_elsewhere() {
        let twins = Twins::from([("drive".to_owned(), "server".to_owned())]);
        let mut on_server = series("server", Some(2004), &[(1, false), (2, false)]);
        for (watched, goes_on, is_read) in [
            (&[("server 1", 5)][..], Some(("server 2", 5)), false),
            (&[("server 1", 5)], Some(("server 2", 9)), true),
            (&[("server 1", 5)], Some(("server 3", 5)), true),
            (&[("server 1", 5)], None, true),
            (&[("server 1", 5), ("server 2", 9)], None, false),
            (
                &[("server 1", 5), ("server 2", 9)],
                Some(("server 2", 5)),
                true,
            ),
        ] {
            for (video, second) in watched {
                leave(&mut on_server, video, None, *second);
            }
            let started = goes_on.map(|(video, second)| Started {
                video: video.to_owned(),
                date: Timestamp::from_second(second).ok(),
                ..on_server.episodes["server"][1].start("server")
            });
            on_server.started = started.into_iter().collect();
            let read = to_read(&on_server, &twins).count();
            assert_eq!(read == 1, is_read, "{watched:?} {goes_on:?}");
            assert_eq!(to_read(&on_server, &Twins::new()).count(), 0);
        }
        on_server.episodes.clear();
        assert!(to_read(&on_server, &twins).eq(["server"]));
    }

    #[test]
    fn two_series_of_the_same_name_are_told_apart_by_their_years() {
        let mut on_server = series("old", Some(1978), &[]);
        on_server.join(series("new", Some(2003), &[]));
        for (year, twin) in [
            (Some(1979), Some("old")),
            (Some(2003), Some("new")),
            (Some(1990), None),
            (None, None),
        ] {
            let twins = find(&on_server, &series("drive", year, &[]));
            assert_eq!(twins.get("drive").map(String::as_str), twin, "{year:?}");
        }
    }
}
