//! The title a viewer reads, when no catalogue knows the film.

/// Quality, format and language marks that people add to file names. What
/// follows the first of them is no longer the title.
const MARKS: [&str; 45] = [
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
    "ac3",
    "eac3",
    "ddp",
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
        .and_then(clean)
        .or_else(|| clean(name))
        .unwrap_or_else(|| name.to_owned())
}

/// Leaves out what is not the title: marks, year, and groups in square
/// brackets. Returns nothing when nothing else is there.
fn clean(name: &str) -> Option<String> {
    let name = without_square_groups(name);
    let separators: &[char] = if name.trim().contains(' ') {
        &[' ', '_']
    } else {
        &['.', '_']
    };
    let words: Vec<&str> = name
        .trim()
        .split(separators)
        .filter(|word| !word.is_empty())
        .collect();

    let mark = words.iter().position(|word| is_mark(word));
    let mut title = &words[..mark.unwrap_or(words.len())];
    if mark.is_some() {
        while let Some((last, rest)) = title.split_last()
            && WORDLIKE_MARKS.contains(last)
        {
            title = rest;
        }
    }
    // A first word such as 1917 is the title; a last one such as 1984 may be.
    let year = title
        .iter()
        .rposition(|word| is_year(word) && (mark.is_some() || word.starts_with('(')));
    if let Some(year) = year.filter(|&position| position > 0) {
        title = &title[..year];
    }

    let title = title.join(" ");
    let title = title.trim_matches([' ', '-']);
    (!title.is_empty()).then(|| title.to_owned())
}

fn without_square_groups(name: &str) -> String {
    let mut depth = 0_usize;
    name.chars()
        .map(|character| match character {
            '[' => {
                depth += 1;
                ' '
            }
            ']' => {
                depth = depth.saturating_sub(1);
                ' '
            }
            _ if depth > 0 => ' ',
            _ => character,
        })
        .collect()
}

fn is_mark(word: &str) -> bool {
    let word = word.trim_matches(['(', ')', ',']).to_lowercase();
    // The last mark often carries the name of who made the file: x264-NAME.
    MARKS.iter().any(|mark| {
        word.strip_prefix(mark)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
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
            ("(500) Days of Summer", "(500) Days of Summer"),
            ("[REC]", "[REC]"),
            ("1080p", "1080p"),
        ] {
            assert_eq!(of_file(None, name), title, "{name}");
        }
    }

    #[test]
    fn the_title_written_in_the_file_comes_first() {
        assert_eq!(of_file(Some("A film"), "other"), "A film");
        assert_eq!(
            of_file(Some("A.Film.2010.1080p.x264-NAME"), "other"),
            "A Film"
        );
        assert_eq!(of_file(Some(" "), "A.film.1080p"), "A film");
        assert_eq!(of_file(Some("[1080p]"), "A.film.1080p"), "A film");
    }
}
