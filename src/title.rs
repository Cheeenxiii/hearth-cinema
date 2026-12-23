//! The title a viewer reads, when no catalogue knows the film.

/// Quality, format and language marks that people add to file names. What
/// follows the first of them is no longer the title.
const MARKS: [&str; 50] = [
    "480p",
    "576p",
    "576i",
    "720p",
    "1080p",
    "1080i",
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
    "hdrip",
    "dvdrip",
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
    "atmos",
    "vff",
    "vfq",
    "vostfr",
    "truefrench",
];

/// Marks that are also words of real titles: they count only written this way,
/// right before one of `MARKS`.
const WORDLIKE_MARKS: [&str; 9] = [
    "DV", "DVD", "FRENCH", "MULTI", "MULTi", "PROPER", "REPACK", "VF", "WEB",
];

/// The title of a film, from the one written in its file, or else from the
/// name of the file, without its extension.
pub fn of_file(written: Option<&str>, name: &str) -> String {
    written
        .and_then(of_metadata)
        .or_else(|| clean(name))
        .unwrap_or_else(|| name.to_owned())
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
            .any(|pair| pair[0] == "-" && pair[1].parse::<u16>().is_ok())
}

fn is_episode(word: &str) -> bool {
    let word = word.to_lowercase();
    let numbers = match word.strip_prefix('s') {
        Some(rest) => rest.split_once('e'),
        // Three digits or more are the width of the picture: 1920x1080.
        None => word.split_once('x').filter(|(season, _)| season.len() < 3),
    };
    numbers.is_some_and(|(season, episode)| {
        season.parse::<u16>().is_ok() && episode.starts_with(|c: char| c.is_ascii_digit())
    })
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
            ("Example [Bluray-1080p]-NAME", "Example"),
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
