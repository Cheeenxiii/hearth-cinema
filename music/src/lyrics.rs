//! The words of a song, and when each line is sung.

use std::time::Duration;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lyrics {
    /// In the order they are sung.
    lines: Vec<Line>,
    is_timed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// Zero for all when the words are not timed.
    pub at: Duration,
    /// Empty where nobody sings.
    pub text: String,
}

impl Lyrics {
    /// Reads words as they are, or in the LRC format, which starts each line
    /// with its times: `[01:23.45]`.
    pub fn parse(written: &str) -> Self {
        let mut timed = Vec::new();
        let mut earlier = 0;
        // Some editors start a file with a mark.
        let written = written.trim_start_matches('\u{feff}');
        for line in written.lines() {
            let (stamps, text) = split_stamps(line.trim());
            for stamp in stamps {
                match stamp {
                    Stamp::Time(at) => timed.push((at, without_word_times(text))),
                    Stamp::Offset(offset) => earlier = offset,
                    Stamp::Other => {}
                }
            }
        }
        if timed.is_empty() {
            return Self::plain(written.trim().lines().map(|it| it.trim().to_owned()));
        }
        // The same words can be sung at several times.
        timed.sort_by_key(|&(at, _)| at);
        Self::timed(timed, earlier)
    }

    /// Lines in any order, with their times. Those without any are left out, unless
    /// no line has one.
    pub(crate) fn gather(mut lines: Vec<(Option<u64>, String)>, earlier: i64) -> Self {
        if lines.iter().all(|(at, _)| at.is_none()) {
            return Self::plain(lines.into_iter().map(|(_, text)| text));
        }
        lines.sort_by_key(|&(at, _)| at);
        let timed = lines.into_iter().filter_map(|(at, text)| Some((at?, text)));
        Self::timed(timed.collect(), earlier)
    }

    /// Lines with their times, in order. They come `earlier` than they say. All
    /// are in milliseconds.
    fn timed(lines: Vec<(u64, String)>, earlier: i64) -> Self {
        let lines = lines.into_iter().map(|(at, text)| Line {
            at: Duration::from_millis(at.saturating_add_signed(earlier.saturating_neg())),
            text,
        });
        Self {
            lines: lines.collect(),
            is_timed: true,
        }
    }

    fn plain(lines: impl Iterator<Item = String>) -> Self {
        let lines = lines.map(|text| Line {
            at: Duration::ZERO,
            text,
        });
        Self {
            lines: lines.collect(),
            is_timed: false,
        }
    }

    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// Whether it is known when each line is sung.
    pub fn is_timed(&self) -> bool {
        self.is_timed
    }

    /// The index of the line sung at this time; `None` before the first, and
    /// when the words are not timed.
    pub fn sung_at(&self, time: Duration) -> Option<usize> {
        if !self.is_timed {
            return None;
        }
        self.lines
            .partition_point(|line| line.at <= time)
            .checked_sub(1)
    }
}

enum Stamp {
    /// In milliseconds.
    Time(u64),
    /// How much earlier all the lines are sung, in milliseconds.
    Offset(i64),
    /// The title, the artist, and the like.
    Other,
}

/// The stamps at the start of a line, and what follows them.
fn split_stamps(line: &str) -> (Vec<Stamp>, &str) {
    let mut stamps = Vec::new();
    let mut rest = line;
    while let Some((inside, after)) = rest.strip_prefix('[').and_then(|it| it.split_once(']')) {
        let Some(stamp) = read_stamp(inside) else {
            break;
        };
        stamps.push(stamp);
        rest = after.trim_start();
    }
    (stamps, rest)
}

/// `None` for words between brackets, such as `[Chorus]`.
fn read_stamp(inside: &str) -> Option<Stamp> {
    if let Some(at) = read_time(inside) {
        return Some(Stamp::Time(at));
    }
    let (name, value) = inside.split_once(':')?;
    if name.eq_ignore_ascii_case("offset") {
        return value.trim().parse().ok().map(Stamp::Offset);
    }
    let is_name = !name.is_empty() && name.chars().all(|it| it.is_ascii_alphanumeric());
    is_name.then_some(Stamp::Other)
}

/// Reads `01:23.45`, in milliseconds.
fn read_time(written: &str) -> Option<u64> {
    let (minutes, seconds) = written.split_once(':')?;
    let (seconds, fraction) = seconds.split_once(['.', ':']).unwrap_or((seconds, ""));
    let digits = |text: &str| -> Option<u64> {
        let are_digits = text.bytes().all(|it| it.is_ascii_digit());
        (are_digits && text.len() <= 4).then(|| text.parse().ok())?
    };
    let thousandths = match fraction.len() {
        0 => 0,
        1 => digits(fraction)? * 100,
        2 => digits(fraction)? * 10,
        3 => digits(fraction)?,
        _ => return None,
    };
    Some((digits(minutes)? * 60 + digits(seconds)?) * 1000 + thousandths)
}

/// Some files also time each word, as in `<01:23.45>word`.
fn without_word_times(text: &str) -> String {
    let mut bare = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('<') {
        bare.push_str(before);
        match after.split_once('>') {
            Some((time, words)) if read_time(time).is_some() => rest = words,
            _ => {
                bare.push('<');
                rest = after;
            }
        }
    }
    bare.push_str(rest);
    bare.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(lyrics: &Lyrics) -> Vec<(u128, &str)> {
        let lines = lyrics.lines().iter();
        lines.map(|it| (it.at.as_millis(), &*it.text)).collect()
    }

    #[test]
    fn a_line_is_sung_from_its_time_to_that_of_the_next() {
        let lyrics = Lyrics::parse("\u{feff}[ti:Song]\n[00:01.50]One\n\n[00:03]\n[01:00.250] Two");
        assert_eq!(lines(&lyrics), [(1500, "One"), (3000, ""), (60_250, "Two")]);
        let sung = |millis| lyrics.sung_at(Duration::from_millis(millis));
        assert_eq!(sung(1499), None);
        assert_eq!((sung(1500), sung(2999)), (Some(0), Some(0)));
        assert_eq!((sung(3000), sung(999_999)), (Some(1), Some(2)));
    }

    #[test]
    fn a_chorus_is_sung_at_each_of_its_times() {
        let lyrics = Lyrics::parse("[00:01.0][00:05.0]Chorus\n[00:03.0]Verse");
        let expected = [(1000, "Chorus"), (3000, "Verse"), (5000, "Chorus")];
        assert_eq!(lines(&lyrics), expected);
    }

    #[test]
    fn an_offset_makes_the_lines_earlier_and_never_before_the_start() {
        let lyrics = Lyrics::parse("[offset:+500]\n[00:00.20]One\n[00:02.00]Two");
        assert_eq!(lines(&lyrics), [(0, "One"), (1500, "Two")]);
        let lyrics = Lyrics::parse(&format!("[offset:{}]\n[00:01.00]One", i64::MIN));
        assert_eq!(lyrics.lines().len(), 1);
        let lyrics = Lyrics::parse("[offset:-500]\n[00:02.00]Two");
        assert_eq!(lines(&lyrics), [(2500, "Two")]);
    }

    #[test]
    fn the_times_of_the_words_are_left_out() {
        let lyrics = Lyrics::parse("[00:01.00]<00:01.00>I <00:01.50>love <3 you");
        assert_eq!(lines(&lyrics), [(1000, "I love <3 you")]);
    }

    #[test]
    fn words_without_times_stay_as_they_are() {
        let lyrics = Lyrics::parse("[Chorus]\nLa la\n\nLa\n");
        let expected = [(0, "[Chorus]"), (0, "La la"), (0, ""), (0, "La")];
        assert_eq!(lines(&lyrics), expected);
        assert_eq!(lyrics.sung_at(Duration::from_secs(9)), None);
        assert_eq!(Lyrics::parse(" \n").lines(), []);
    }
}
