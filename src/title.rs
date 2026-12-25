//! The title a viewer reads, when no catalogue knows the film.

use std::ops::Range;

/// Quality, format and language marks that people add to file names. What
/// follows the first of them is no longer the title.
const MARKS: [&str; 61] = [
    "360p",
    "480p",
    "576p",
    "576i",
    "720p",
    "1080p",
    "1080i",
    "1440p",
    "2160p",
    "4k",
    "uhd",
    "10bit",
    "hdr",
    "hdr10",
    "hdr10+",
    "hdlight",
    "bluray",
    "blu-ray",
    "bdrip",
    "brrip",
    "bdremux",
    "remux",
    "web-dl",
    "webdl",
    "webrip",
    "hdtv",
    "pdtv",
    "sdtv",
    "hdrip",
    "dvdrip",
    "dvdscr",
    "amzn",
    "dsnp",
    "hmax",
    "x264",
    "x265",
    "h264",
    "h265",
    "hevc",
    "avc",
    "av1",
    "xvid",
    "divx",
    "aac",
    "aac2",
    "aac5",
    "ac3",
    "eac3",
    "dd5",
    "ddp",
    "ddp5",
    "dts",
    "truehd",
    "flac",
    "atmos",
    "vff",
    "vfi",
    "vfq",
    "vostfr",
    "truefrench",
    "subfrench",
];

/// Marks that are also words of real titles: they count only written this way,
/// right before one of `MARKS`.
const WORDLIKE_MARKS: [&str; 13] = [
    "DV",
    "DVD",
    "EXTENDED",
    "FRENCH",
    "MULTI",
    "MULTi",
    "NF",
    "PROPER",
    "REMASTERED",
    "REPACK",
    "UNRATED",
    "VF",
    "WEB",
];

/// Ends the number of a special that comes between two episodes.
const BETWEEN: &str = ".5";

/// The title of a film, from the one written in its file, or else from the
/// name of the file, without its extension.
pub fn of_file(written: Option<&str>, name: &str) -> String {
    written
        .and_then(of_metadata)
        .or_else(|| clean(name))
        .unwrap_or_else(|| name.to_owned())
}

/// What the name of a file tells of the video that it holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Named {
    /// As a film.
    pub title: String,
    /// When it was released, unless the title may hold that number itself.
    pub year: Option<i16>,
    /// The episode that it may be.
    pub episode: Option<NamedEpisode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedEpisode {
    /// Empty when the name leaves it out.
    pub series: String,
    /// When the series started, if the name tells it.
    pub year: Option<i16>,
    /// `None` when the name only counts the episodes.
    pub season: Option<u32>,
    pub number: u32,
    /// Empty when it is not told.
    pub name: String,
    pub certainty: Certainty,
}

/// How far a name tells an episode. Films have numbers too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Certainty {
    /// `S01E02`: nothing else is written so.
    Sure,
    /// `Episode 2`, `- 02`: when there are others beside it.
    Likely,
    /// `- 2`: in the directory of a season.
    Doubtful,
}

/// The words of a name that tell the episode.
struct Mark {
    place: Range<usize>,
    season: Option<u32>,
    number: u32,
    certainty: Certainty,
}

impl Named {
    /// Reads the name of a file, without its extension, or of a directory.
    pub fn read(name: &str) -> Self {
        let title = clean(name).unwrap_or_else(|| name.trim().to_owned());
        let words: Vec<&str> = title.split(' ').collect();
        let year = year_beside(name, &words);
        let joined = |words: &[&str]| words.join(" ").trim_matches([' ', '-']).to_owned();
        let episode = find_episode(&words).map(|mark| {
            let mut series = &words[..mark.place.start];
            // A year that comes later is that of the episode.
            let start = name.rfind(words[mark.place.start]).unwrap_or_default();
            let mut year = year_beside(&name[..start], &words);
            if let (Certainty::Sure, [before @ .., last]) = (mark.certainty, series)
                && !before.is_empty()
                && is_year(last)
            {
                year = last.parse().ok();
                series = before;
            }
            NamedEpisode {
                series: joined(series),
                year,
                season: mark.season,
                number: mark.number,
                name: joined(&words[mark.place.end..]),
                certainty: mark.certainty,
            }
        });
        Self {
            title,
            year,
            episode,
        }
    }
}

/// The last year of a name that is not in its title.
fn year_beside(name: &str, title: &[&str]) -> Option<i16> {
    let bare = |word: &str| word.trim_matches(['(', ')', ',']).to_owned();
    let kept: Vec<String> = title.iter().map(|word| bare(word)).collect();
    name.split([' ', '.', '_', '[', ']', '(', ')', '{', '}'])
        .filter(|word| is_year(word))
        .map(bare)
        .rfind(|year| !kept.contains(year))?
        .parse()
        .ok()
}

/// Finds the episode: `S01E02`, `1x02`, `S01 E02`, `Season 1 Episode 2`, `E02`,
/// `Episode 2`, or a number after a hyphen.
fn find_episode(words: &[&str]) -> Option<Mark> {
    let lower: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
    let word = |place: usize| lower.get(place).map_or("", String::as_str);
    let at = |place: usize| {
        if let Some((season, number)) = numbers(word(place)) {
            // A film can start with such a number: 10x10.
            let is_sure = place > 0 || word(place).starts_with('s');
            return Some(Mark {
                place: place..place + 1,
                season: Some(season),
                number,
                certainty: if is_sure {
                    Certainty::Sure
                } else {
                    Certainty::Doubtful
                },
            });
        }
        let (number, end) = if let Some(number) = after(word(place), &["e", "ep"]) {
            (number, place + 1)
        } else {
            let is_told = ["episode", "épisode", "ep"].contains(&word(place));
            let number = leading_number(word(place + 1)).filter(|_| is_told)?;
            (number, place + 2)
        };
        let before = place - usize::from(place > 0 && word(place - 1) == "-");
        let season = last_season(&lower[..before]);
        Some(Mark {
            place: season.as_ref().map_or(place, |(start, _)| *start)..end,
            number,
            certainty: if season.is_some() {
                Certainty::Sure
            } else {
                Certainty::Likely
            },
            season: season.map(|(_, season)| season),
        })
    };
    (0..words.len()).find_map(at).or_else(|| {
        let hyphen = (1..words.len()).rfind(|&place| {
            word(place) == "-" && counted(word(place + 1)).is_some() && !is_year(word(place + 1))
        })?;
        let counted = counted(word(hyphen + 1))?;
        Some(Mark {
            place: hyphen..hyphen + 2,
            season: is_between(word(hyphen + 1)).then_some(0),
            number: counted.parse().ok()?,
            certainty: if counted.len() > 1 {
                Certainty::Likely
            } else {
                Certainty::Doubtful
            },
        })
    })
}

/// The season that the last words tell, and where they start.
fn last_season(words: &[String]) -> Option<(usize, u32)> {
    let last = words.len().checked_sub(1)?;
    if let Some(season) = after(&words[last], &["season", "saison", "s"]) {
        return Some((last, season));
    }
    let is_told = last > 0 && ["season", "saison", "series"].contains(&&*words[last - 1]);
    let season = words[last].parse().ok().filter(|_| is_told)?;
    Some((last - 1, season))
}

/// The number of an episode, which can be in its second version: `01v2`. A
/// special goes by the episode that it follows: `01.5`, where `7.5` is part of a
/// title.
fn counted(word: &str) -> Option<&str> {
    let number = without_version(word);
    let followed = number.strip_suffix(BETWEEN).filter(|it| it.len() > 1);
    let number = followed.unwrap_or(number);
    number.parse::<u16>().is_ok().then_some(number)
}

fn without_version(word: &str) -> &str {
    word.split_once('v').map_or(word, |(number, _)| number)
}

/// Whether the number of an episode is that of a special.
fn is_between(word: &str) -> bool {
    without_version(word).ends_with(BETWEEN)
}

/// The number that is all there is after one of these.
fn after(word: &str, starts: &[&str]) -> Option<u32> {
    starts
        .iter()
        .find_map(|start| word.strip_prefix(start)?.parse().ok())
}

/// Several episodes in one file go with the first.
fn leading_number(word: &str) -> Option<u32> {
    let end = word
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(word.len());
    word[..end].parse().ok()
}

/// The season that the name of a directory tells, after its series when that is
/// there too.
pub fn season_of(directory: &str) -> Option<(String, u32)> {
    let title = clean(directory)?;
    let words: Vec<String> = title.split(' ').map(str::to_lowercase).collect();
    if words == ["specials"] {
        return Some((String::new(), 0));
    }
    let (start, season) = last_season(&words)?;
    let series: Vec<&str> = title.split(' ').take(start).collect();
    let series = series.join(" ").trim_matches([' ', '-']).to_owned();
    Some((series, season))
}

/// A title written in a file stays as it is, unless it is the name of a release.
fn of_metadata(written: &str) -> Option<String> {
    let written = written.trim();
    if first_mark(&words(written)).is_some() || written.is_empty() {
        clean(written)
    } else {
        Some(written.to_owned())
    }
}

/// Leaves out what is not the title: marks, year, and groups in square or
/// curly brackets. Returns nothing when nothing else is there.
fn clean(name: &str) -> Option<String> {
    let (name, marked) = outside_groups(name);
    let mut title = words(&name);
    let mark = first_mark(&title).or(marked.then_some(title.len()));
    if let Some(mark) = mark {
        title.truncate(mark);
        while title
            .last()
            .is_some_and(|word| WORDLIKE_MARKS.contains(word))
        {
            title.pop();
        }
        drop_year(&mut title);
        let bracket = title.iter().rposition(|word| word.contains(['(', ')']));
        if let Some(open) = bracket.filter(|&word| !title[word].contains(')')) {
            title.truncate(open);
        }
    }
    title.retain(|word| !(word.starts_with('(') && word.contains(')') && is_year(word)));

    let title = title.join(" ");
    let title = title.trim_matches([' ', '-']);
    (!title.is_empty()).then(|| title.to_owned())
}

/// Drops the year of release, and what follows it unless that tells which
/// episode it is. A first word such as 1917 is the title.
fn drop_year(title: &mut Vec<&str>) {
    let year = title.iter().rposition(|word| is_year(word));
    if let Some(year) = year.filter(|&position| position > 0) {
        if tells_episode(&title[year + 1..]) {
            title.remove(year);
        } else {
            title.truncate(year);
        }
    }
}

/// The words of a name, which dots separate when no space does.
fn words(name: &str) -> Vec<&str> {
    let name = name.trim();
    let separators = if name.contains(' ') {
        [' ', '_']
    } else {
        ['.', '_']
    };
    name.split(separators)
        .filter(|word| !word.is_empty())
        .collect()
}

/// What is outside the groups in square or curly brackets, and whether one of
/// them holds a mark. What follows such a group is no longer the title, unless
/// the title has yet to come.
fn outside_groups(name: &str) -> (String, bool) {
    let mut outside = String::new();
    let mut marked = false;
    let mut rest = name;
    while let Some((before, group)) = rest.split_once(['[', '{']) {
        let (group, after) = group.split_once([']', '}']).unwrap_or((group, ""));
        outside.push_str(before);
        // An underscore separates words, whatever else the name does it with.
        outside.push('_');
        marked |= first_mark(&words(group)).is_some();
        rest = if marked && outside.contains(char::is_alphanumeric) {
            ""
        } else {
            after
        };
    }
    outside.push_str(rest);
    (outside, marked)
}

/// Where the first mark is, which may be in two words: H.264, WEB DL.
fn first_mark(words: &[&str]) -> Option<usize> {
    (0..words.len()).find(|&position| {
        is_mark(words[position])
            || words[position].starts_with(char::is_alphabetic)
                && words
                    .get(position + 1)
                    .is_some_and(|next| is_mark(&format!("{}{next}", words[position])))
    })
}

fn is_mark(word: &str) -> bool {
    let word = word.trim_matches(['(', ')', '[', ']', ',']).to_lowercase();
    // The last mark often carries the name of who made the file: x264-NAME.
    MARKS.iter().any(|mark| {
        word.strip_prefix(mark)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
    })
}

/// Whether words tell which episode it is: S01E02, 1x02, or a number after a
/// hyphen.
fn tells_episode(words: &[&str]) -> bool {
    words.iter().any(|word| is_episode(word))
        || words
            .windows(2)
            .any(|pair| pair[0] == "-" && counted(pair[1]).is_some())
}

fn is_episode(word: &str) -> bool {
    numbers(&word.to_lowercase()).is_some()
}

/// The season and the number of `s01e02` or `1x02`.
fn numbers(word: &str) -> Option<(u32, u32)> {
    let (season, number) = match word.strip_prefix('s') {
        Some(rest) => rest.split_once('e'),
        // The size of the picture is written so too: 1920x1080, 16x9.
        None => word
            .split_once('x')
            .filter(|(season, number)| season.len() < 3 && number.len() > 1),
    }?;
    Some((season.parse().ok()?, leading_number(number)?))
}

fn is_year(word: &str) -> bool {
    let word = word.trim_matches(['(', ')', ',']);
    word.len() == 4
        && word
            .parse()
            .is_ok_and(|year: u16| (1900..2100).contains(&year))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_gives_the_title() {
        for (name, title) in [
            ("Sintel", "Sintel"),
            (
                "Tears.of.Steel.2012.1080p.BluRay.x264-NAME",
                "Tears of Steel",
            ),
            ("Big_Buck_Bunny_2160p", "Big Buck Bunny"),
            ("Spring (2019) [1080p]", "Spring"),
            (
                "[NAME] Cosmos Laundromat - 01 [720p][A1B2C3D4]",
                "Cosmos Laundromat - 01",
            ),
            ("Elephants.Dream.FRENCH.WEB.x265", "Elephants Dream"),
            ("Elephants Dream WEB-DL-NAME", "Elephants Dream"),
            ("Mr. Example (2010)", "Mr. Example"),
            ("The.French.Example.2021.MULTi.1080p", "The French Example"),
            ("Sintel.[2010].1080p", "Sintel"),
            ("Sintel.2010.EXTENDED.H.264", "Sintel"),
            ("Sintel.2010.DDP5.1.x264", "Sintel"),
            ("Sintel.2010.[1080p].[x264]", "Sintel"),
            ("Sintel - 2010 - 1080p", "Sintel"),
            ("Sintel (WEB 1080p)", "Sintel"),
            ("Sintel (Director's Cut 1080p)", "Sintel"),
            ("Example.2021.AMZN.WEB-DL.1080p.H.264-NAME", "Example"),
            ("Example.2010.Directors.Cut.1080p", "Example"),
            (
                "Example (2019) {imdb-tt1234567} [Bluray-1080p][x264]-NAME",
                "Example",
            ),
            ("Example (2019) {imdb-tt1234567}", "Example"),
            ("Example (2019) Part 2", "Example Part 2"),
            (
                "Example.2005.S01E02.The.Title.1080p",
                "Example S01E02 The Title",
            ),
            ("Example.2021.VFI.1080p", "Example"),
            ("Example.NF.WEB-DL.1080p", "Example"),
            ("Example.REMASTERED.PDTV", "Example"),
            ("L'exemple.SUBFRENCH.DVDSCR", "L'exemple"),
            ("Example [Bluray-1080p]-NAME", "Example"),
            ("Example (2010) - 8.5 [1080p]", "Example"),
            ("The Great TV Rip-Off", "The Great TV Rip-Off"),
            ("[NAME 1080p] Example", "Example"),
            (
                "Example - S01E02 - The Title [WEBDL-1080p][x264]-NAME",
                "Example - S01E02 - The Title",
            ),
            ("Example (2005) - 01 [1080p]", "Example - 01"),
            ("Example.2005.1x02.1080p", "Example 1x02"),
            ("Example 2005 1920x1080 x264", "Example"),
            ("Example (1927 Restored)", "Example (1927 Restored)"),
            (
                "Example (2005) - S01E02 - The Title [1080p]",
                "Example - S01E02 - The Title",
            ),
        ] {
            assert_eq!(of_file(None, name), title, "{name}");
        }
    }

    #[test]
    fn a_title_that_looks_like_a_mark_or_a_year_stays() {
        for (name, title) in [
            ("1917.2019.1080p.x265", "1917"),
            ("1917", "1917"),
            ("Blade Runner 2049 (2017) 1080p", "Blade Runner 2049"),
            ("Wonder Woman 1984", "Wonder Woman 1984"),
            ("The French Web", "The French Web"),
            ("Section 4 K-19", "Section 4 K-19"),
            ("(500) Days of Summer", "(500) Days of Summer"),
            ("[REC]", "[REC]"),
            ("[REC] (2007) [1080p]", "[REC] (2007) [1080p]"),
            ("Class.of.1984.1982.1080p", "Class of 1984"),
            ("1080p", "1080p"),
        ] {
            assert_eq!(of_file(None, name), title, "{name}");
        }
    }

    #[test]
    fn a_file_name_tells_the_episode() {
        use Certainty::{Doubtful, Likely, Sure};
        for (name, series, season, number, episode, certainty) in [
            (
                "Example.S01E02.1080p.x264-NAME",
                "Example",
                Some(1),
                2,
                "",
                Sure,
            ),
            (
                "Example (2005) - S01E02 - The Title [1080p]",
                "Example",
                Some(1),
                2,
                "The Title",
                Sure,
            ),
            ("Example.2005.1x02.1080p", "Example", Some(1), 2, "", Sure),
            ("Example S01E02-E03", "Example", Some(1), 2, "", Sure),
            (
                "Example S01 E12 The Title",
                "Example",
                Some(1),
                12,
                "The Title",
                Sure,
            ),
            (
                "Example - Season 2 - Episode 03",
                "Example",
                Some(2),
                3,
                "",
                Sure,
            ),
            (
                "Example Season 2 Episode 3",
                "Example",
                Some(2),
                3,
                "",
                Sure,
            ),
            ("S02E05", "", Some(2), 5, "", Sure),
            ("Example.2005.S01E02", "Example", Some(1), 2, "", Sure),
            ("[NAME] Example - 07 [720p]", "Example", None, 7, "", Likely),
            (
                "[NAME] Example - 01v2 [1080p]",
                "Example",
                None,
                1,
                "",
                Likely,
            ),
            (
                "[NAME] Example - 12.5v2 [1080p]",
                "Example",
                Some(0),
                12,
                "",
                Likely,
            ),
            (
                "Example - 05 - 7.5 Inches [1080p]",
                "Example",
                None,
                5,
                "7.5 Inches",
                Likely,
            ),
            ("Example Episode 5", "Example", None, 5, "", Likely),
            ("E05 - The Title", "", None, 5, "The Title", Likely),
            ("1x02 - The Title", "", Some(1), 2, "The Title", Doubtful),
            ("10x10.2018.1080p.WEB", "", Some(10), 10, "", Doubtful),
            ("Example - 3", "Example", None, 3, "", Doubtful),
        ] {
            let expected = NamedEpisode {
                series: series.to_owned(),
                year: name.contains("2005").then_some(2005),
                season,
                number,
                name: episode.to_owned(),
                certainty,
            };
            assert_eq!(Named::read(name).episode, Some(expected), "{name}");
        }
    }

    #[test]
    fn what_may_be_an_episode_is_still_read_as_a_film() {
        for (name, title, year) in [
            (
                "Example.Episode.4.The.Title.1977.1080p",
                "Example Episode 4 The Title",
                Some(1977),
            ),
            ("Example - 2 (2000) [1080p]", "Example - 2", Some(2000)),
            ("10x10.2018.1080p.WEB", "10x10", Some(2018)),
        ] {
            let named = Named::read(name);
            assert_eq!((&*named.title, named.year), (title, year), "{name}");
        }
    }

    #[test]
    fn a_film_is_not_an_episode_and_has_a_year() {
        for (name, title, year) in [
            ("Spring (2019) [1080p]", "Spring", Some(2019)),
            ("Sintel.[2010].1080p", "Sintel", Some(2010)),
            ("1917.2019.1080p.x265", "1917", Some(2019)),
            ("Class.of.1984.1982.1080p", "Class of 1984", Some(1982)),
            (
                "Blade Runner 2049 (2017) 1080p",
                "Blade Runner 2049",
                Some(2017),
            ),
            ("Wonder Woman 1984", "Wonder Woman 1984", None),
            ("Section 4 K-19", "Section 4 K-19", None),
            ("Example 2005 1920x1080 x264", "Example", Some(2005)),
            ("Example - 1927", "Example - 1927", None),
            ("4x4 (2019)", "4x4", Some(2019)),
            ("Example 16x9 DVDRip", "Example 16x9", None),
        ] {
            let expected = Named {
                title: title.to_owned(),
                year,
                episode: None,
            };
            assert_eq!(Named::read(name), expected, "{name}");
        }
    }

    #[test]
    fn a_directory_tells_a_season() {
        for (name, season) in [
            ("Season 1", Some(("", 1))),
            ("Season 1 (2005)", Some(("", 1))),
            ("Season 01 [1080p]", Some(("", 1))),
            ("saison_02", Some(("", 2))),
            ("S03", Some(("", 3))),
            ("Specials", Some(("", 0))),
            ("An Example - Season 1", Some(("An Example", 1))),
            ("An.Example.S01.1080p.WEB", Some(("An Example", 1))),
            ("Example", None),
            ("Season of the Example", None),
            ("Stories", None),
        ] {
            let season = season.map(|(series, season): (&str, u32)| (series.to_owned(), season));
            assert_eq!(season_of(name), season, "{name}");
        }
    }

    #[test]
    fn the_title_written_in_the_file_comes_first() {
        for title in ["A film", "S.W.A.T.", "[REC]", "Example [Uncut]"] {
            assert_eq!(of_file(Some(title), "other"), title);
        }
        assert_eq!(
            of_file(Some("A.Film.2010.1080p.x264-NAME"), "other"),
            "A Film"
        );
        assert_eq!(of_file(Some(" "), "A.film.1080p"), "A film");
        assert_eq!(of_file(Some("[1080p]"), "A.film.1080p"), "A film");
    }
}
