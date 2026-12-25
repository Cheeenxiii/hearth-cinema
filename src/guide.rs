//! The page of the television: a line for each channel, along the same hours.
//! The focus is on what a channel shows at a moment, which stays the same from
//! one channel to the next.

use std::collections::HashMap;
use std::mem;

use hearth_controller::buttons::Button;
use jiff::{SignedDuration, Timestamp};

use crate::tv::{Channel, Programme};

/// How far the guide goes, from the half hour under way.
pub const LENGTH: SignedDuration = SignedDuration::from_hours(12);
/// How much of it is on the screen.
pub const SHOWN: SignedDuration = SignedDuration::from_mins(150);
/// How long it is still known what was shown, for who goes back in a channel.
const PAST: SignedDuration = SignedDuration::from_hours(1);
const HALF_HOUR: SignedDuration = SignedDuration::from_mins(30);

#[derive(Debug, Default)]
pub struct Guide {
    channels: Vec<Channel>,
    /// By [`Channel::id`], the first ones first.
    programmes: HashMap<String, Vec<Programme>>,
    /// The half hour from which they were read.
    read_from: Option<Timestamp>,
    now: Timestamp,
    /// The place of the channel that has the focus, or gets it back.
    channel: usize,
    /// The moment that has the focus, never past.
    at: Timestamp,
    /// Where the hours on the screen start.
    from: Timestamp,
}

/// A part of the line of a channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell<'a> {
    pub start: Timestamp,
    pub end: Timestamp,
    /// `None` when nothing is known of it.
    pub programme: Option<&'a Programme>,
}

impl Guide {
    pub fn channels(&self) -> &[Channel] {
        &self.channels
    }

    pub fn is_empty(&self) -> bool {
        self.channels.is_empty()
    }

    /// The place of the channel that has the focus.
    pub fn place(&self) -> usize {
        self.channel
    }

    pub fn now(&self) -> Timestamp {
        self.now
    }

    /// Where the hours on the screen start.
    pub fn from(&self) -> Timestamp {
        self.from
    }

    /// The hours that the guide goes through.
    pub fn hours(&self) -> (Timestamp, Timestamp) {
        let start = half_hour(self.now);
        (start, start.saturating_add(LENGTH).unwrap_or(start))
    }

    /// The times to read the programmes of.
    pub fn needed(&self) -> (Timestamp, Timestamp) {
        let (start, end) = self.hours();
        (start.saturating_sub(PAST).unwrap_or(start), end)
    }

    /// Shows the channels read again. The focus stays on its own, or near it
    /// when it is gone.
    pub fn renew(&mut self, channels: Vec<Channel>) {
        let before = mem::replace(&mut self.channels, channels);
        let focused = before.get(self.channel).map(|channel| &channel.id);
        if before != self.channels {
            self.read_from = None;
        }
        let mut places = self.channels.iter();
        self.channel = places
            .position(|channel| Some(&channel.id) == focused)
            .unwrap_or(self.channel.min(self.channels.len().saturating_sub(1)));
    }

    /// Whether it has ever been read what the channels show.
    pub fn is_known(&self) -> bool {
        !self.programmes.is_empty()
    }

    /// Whether to read it, which is long with many channels.
    pub fn is_due(&self) -> bool {
        self.read_from != Some(self.hours().0)
    }

    /// Shows what was read while the [`Self::hours`] started at this time.
    pub fn show(&mut self, start: Timestamp, programmes: Vec<Programme>) {
        self.read_from = Some(start);
        self.programmes.clear();
        for programme in programmes {
            let of_channel = self.programmes.entry(programme.channel.clone());
            of_channel.or_default().push(programme);
        }
        self.follow();
    }

    /// Goes to what the channel at this place shows now.
    pub fn go_to(&mut self, channel: usize) {
        self.channel = channel.min(self.channels.len().saturating_sub(1));
        self.go_to_now();
    }

    /// Goes back to what is shown now.
    pub fn go_to_now(&mut self) {
        self.at = self.now;
        self.follow();
    }

    /// Time has passed. Tells whether the guide starts at another half hour.
    pub fn pass(&mut self, now: Timestamp) -> bool {
        let before = half_hour(self.now);
        self.now = now;
        self.at = self.at.max(now);
        self.from = self.from.max(half_hour(now));
        before != half_hour(now)
    }

    /// What the channel at this place shows, without a gap.
    pub fn cells(&self, channel: usize) -> Vec<Cell<'_>> {
        let (start, end) = self.hours();
        let Some(channel) = self.channels.get(channel) else {
            return Vec::new();
        };
        let programmes = self.programmes.get(&channel.id);
        let mut cells = Vec::new();
        let mut reached = start;
        for programme in programmes.map_or(&[][..], Vec::as_slice) {
            let starts = programme.start.max(reached);
            let ends = programme.end.min(end);
            if starts >= ends {
                continue;
            }
            if starts > reached {
                cells.push(Cell {
                    start: reached,
                    end: starts,
                    programme: None,
                });
            }
            cells.push(Cell {
                start: starts,
                end: ends,
                programme: Some(programme),
            });
            reached = ends;
        }
        if reached < end {
            cells.push(Cell {
                start: reached,
                end,
                programme: None,
            });
        }
        cells
    }

    /// The place, in the line of its channel, of what has the focus.
    pub fn focus(&self) -> usize {
        self.place_at(&self.cells(self.channel))
    }

    pub fn focused(&self) -> Option<Cell<'_>> {
        let cells = self.cells(self.channel);
        cells.get(self.place_at(&cells)).copied()
    }

    fn place_at(&self, cells: &[Cell<'_>]) -> usize {
        let after = cells.partition_point(|cell| cell.start <= self.at);
        after.saturating_sub(1)
    }

    /// What a channel shows at this time, when it is known.
    pub fn shown(&self, channel: usize, time: Timestamp) -> Option<&Programme> {
        let channel = self.channels.get(channel)?;
        let mut programmes = self.programmes.get(&channel.id)?.iter();
        programmes.find(|programme| programme.start <= time && time < programme.end)
    }

    pub fn is_at_top(&self) -> bool {
        self.channel == 0
    }

    pub fn move_focus(&mut self, button: Button) {
        match button {
            Button::Up => self.channel = self.channel.saturating_sub(1),
            Button::Down if self.channel + 1 < self.channels.len() => self.channel += 1,
            Button::Left | Button::Right => {
                let cells = self.cells(self.channel);
                let place = self.place_at(&cells);
                let next = if button == Button::Left {
                    place.checked_sub(1)
                } else {
                    Some(place + 1)
                };
                let next = next.and_then(|next| cells.get(next));
                // What is over can no longer be watched.
                if let Some(cell) = next.filter(|cell| cell.end > self.now) {
                    self.at = cell.start.max(self.now);
                }
            }
            _ => {}
        }
        self.follow();
    }

    /// Gives the focus to a part of the line of a channel, if it is not over.
    /// Tells whether to watch the channel: what comes later is only told about,
    /// until it is chosen again.
    pub fn point(&mut self, channel: usize, cell: usize) -> bool {
        let had_focus = channel == self.channel && cell == self.focus();
        let cells = self.cells(channel);
        let Some(cell) = cells.get(cell).filter(|cell| cell.end > self.now) else {
            return false;
        };
        let is_later = cell.start > self.now;
        self.at = cell.start.max(self.now);
        self.channel = channel;
        had_focus || !is_later
    }

    /// Shows the hours from this time, or as near as the guide goes.
    pub fn scroll(&mut self, from: Timestamp) {
        self.from = from.clamp(self.hours().0, self.latest());
    }

    /// Starts the hours on the screen at the nearest half hour.
    pub fn settle(&mut self) {
        let nearest = self.from.saturating_add(HALF_HOUR / 2);
        self.scroll(half_hour(nearest.unwrap_or(self.from)));
    }

    /// The last time from which the screen stays full.
    fn latest(&self) -> Timestamp {
        let (_, end) = self.hours();
        end.saturating_sub(SHOWN).unwrap_or(end)
    }

    /// Brings the moment that has the focus on the screen.
    pub fn follow(&mut self) {
        let last = self.from.saturating_add(SHOWN - HALF_HOUR);
        if self.at < self.from || last.is_ok_and(|last| self.at >= last) {
            self.from = half_hour(self.at).min(self.latest());
        }
    }
}

fn half_hour(time: Timestamp) -> Timestamp {
    let seconds = time.as_second();
    let start = seconds - seconds.rem_euclid(HALF_HOUR.as_secs());
    Timestamp::from_second(start).unwrap_or(time)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minutes after a half hour.
    fn at(minutes: i64) -> Timestamp {
        Timestamp::UNIX_EPOCH + SignedDuration::from_mins(minutes)
    }

    fn channel(id: &str) -> Channel {
        Channel {
            id: id.to_owned(),
            number: None,
            name: id.to_owned(),
            logo: None,
        }
    }

    fn programme(channel: &str, start: i64, end: i64) -> Programme {
        Programme {
            id: format!("{channel}{start}"),
            channel: channel.to_owned(),
            name: String::new(),
            episode: None,
            synopsis: String::new(),
            start: at(start),
            end: at(end),
            picture: None,
        }
    }

    /// Ten minutes into the guide.
    fn guide() -> Guide {
        let mut guide = Guide::default();
        guide.renew(["a", "b", "c"].map(channel).to_vec());
        guide.pass(at(10));
        assert!(guide.is_due());
        guide.show(
            at(0),
            vec![
                programme("a", -30, 5),
                programme("a", 5, 40),
                programme("a", 40, 160),
                programme("a", 160, 200),
                programme("b", -60, 60),
                programme("b", 50, 90),
                programme("b", 100, 130),
            ],
        );
        guide
    }

    fn focused(guide: &Guide) -> Option<(i64, i64, bool)> {
        let minutes = |time: Timestamp| time.as_second() / 60;
        let cell = guide.focused()?;
        let is_known = cell.programme.is_some();
        Some((minutes(cell.start), minutes(cell.end), is_known))
    }

    #[test]
    fn a_line_has_no_gap() {
        let guide = guide();
        let line = |channel| {
            let cells = guide.cells(channel).into_iter();
            let minutes = |time: Timestamp| time.as_second() / 60;
            cells
                .map(|cell| (minutes(cell.start), cell.programme.is_some()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            line(0),
            [(0, true), (5, true), (40, true), (160, true), (200, false)]
        );
        assert_eq!(
            line(1),
            [
                (0, true),
                (60, true),
                (90, false),
                (100, true),
                (130, false)
            ]
        );
        assert_eq!(line(2), [(0, false)]);
        assert!(line(3).is_empty());
    }

    #[test]
    fn the_moment_stays_from_one_channel_to_the_next() {
        let mut guide = guide();
        assert_eq!(focused(&guide), Some((5, 40, true)));
        guide.move_focus(Button::Left);
        assert_eq!(focused(&guide), Some((5, 40, true)), "the first is over");
        guide.move_focus(Button::Right);
        assert_eq!(focused(&guide), Some((40, 160, true)));
        guide.move_focus(Button::Down);
        assert_eq!(focused(&guide), Some((0, 60, true)));
        guide.move_focus(Button::Down);
        assert_eq!(focused(&guide), Some((0, 720, false)));
        guide.move_focus(Button::Down);
        guide.move_focus(Button::Up);
        guide.move_focus(Button::Up);
        assert_eq!(focused(&guide), Some((40, 160, true)));
        guide.move_focus(Button::Left);
        guide.move_focus(Button::Down);
        assert_eq!(focused(&guide), Some((0, 60, true)));
    }

    #[test]
    fn the_hours_follow_the_focus_and_the_time() {
        let mut guide = guide();
        assert_eq!(guide.from(), at(0));
        guide.move_focus(Button::Right);
        assert_eq!(guide.from(), at(0));
        guide.move_focus(Button::Right);
        assert_eq!(guide.from(), at(150));
        for button in [Button::Down, Button::Down] {
            guide.move_focus(button);
            assert_eq!(guide.from(), at(150), "the moment is the same");
        }
        for button in [Button::Up, Button::Up] {
            guide.move_focus(button);
        }
        guide.move_focus(Button::Left);
        assert_eq!(guide.from(), at(30));
        guide.go_to_now();
        assert_eq!(
            (focused(&guide), guide.from()),
            (Some((5, 40, true)), at(0))
        );
        assert!(!guide.pass(at(29)));
        assert!(!guide.is_due());
        assert!(guide.pass(at(45)));
        assert!(guide.is_due());
        assert_eq!(guide.from(), at(30));
        assert_eq!(focused(&guide), Some((40, 160, true)));
    }

    #[test]
    fn the_screen_stays_full_at_the_end() {
        let mut guide = guide();
        for _ in 0..10 {
            guide.move_focus(Button::Right);
        }
        assert_eq!(focused(&guide), Some((200, 720, false)));
        guide.show(at(0), vec![programme("a", 700, 730)]);
        guide.move_focus(Button::Right);
        assert_eq!(focused(&guide), Some((700, 720, true)));
        assert_eq!(guide.from(), at(720 - 150));
    }

    #[test]
    fn a_finger_moves_the_hours_and_reads_before_it_watches() {
        let mut guide = guide();
        guide.scroll(at(50));
        assert_eq!(guide.from(), at(50));
        guide.settle();
        assert_eq!(guide.from(), at(60));
        guide.scroll(at(-90));
        assert_eq!(guide.from(), at(0));
        guide.scroll(at(10_000));
        guide.settle();
        assert_eq!(guide.from(), at(720 - 150));
        // What is shown now is watched at once, what comes later is read.
        assert!(guide.point(1, 0));
        assert!(!guide.point(0, 2));
        assert_eq!(focused(&guide), Some((40, 160, true)));
        assert!(guide.point(0, 2));
        assert!(!guide.point(0, 0), "it is over");
        assert_eq!(focused(&guide), Some((40, 160, true)));
    }

    #[test]
    fn the_focus_stays_on_its_channel() {
        let mut guide = guide();
        guide.move_focus(Button::Down);
        guide.renew(["new", "a", "b"].map(channel).to_vec());
        assert_eq!(guide.place(), 2);
        guide.renew(vec![channel("a")]);
        assert_eq!(guide.place(), 0);
        guide.renew(Vec::new());
        guide.move_focus(Button::Right);
        assert!(guide.focused().is_none());
    }

    #[test]
    fn the_guide_goes_to_what_a_channel_shows_now() {
        let mut guide = guide();
        guide.move_focus(Button::Right);
        guide.go_to(1);
        assert_eq!(guide.place(), 1);
        let focused = guide.focused().and_then(|cell| cell.programme);
        assert!(focused.is_some());
        assert_eq!(guide.shown(1, guide.now()), focused);
        assert_eq!(guide.shown(9, guide.now()), None);
    }

    #[test]
    fn what_was_shown_stays_known_for_a_while() {
        let mut guide = guide();
        guide.show(at(0), vec![programme("a", -40, -5), programme("a", -5, 30)]);
        assert_eq!(guide.needed().0, at(-60));
        let ended = guide.shown(0, at(-10)).map(|it| it.end);
        assert_eq!(ended, Some(at(-5)));
        assert_eq!(guide.shown(0, at(-50)), None);
        assert_eq!(guide.cells(0)[0].start, at(0));
    }
}
