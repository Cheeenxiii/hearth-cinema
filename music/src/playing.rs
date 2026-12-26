//! The screen of the song that plays: its cover, its words, and the queue. It
//! decides what each button does, and leaves the rest to the threads and the view.

use std::time::Duration;

use hearth_controller::buttons::{Button, Repeat as Held};
use hearth_design::navigation::Direction;

use crate::browsing::Rank;
use crate::lyrics::Lyrics;
use crate::playback::{Order, Playback, Ticket};
use crate::player::Report;
use crate::queue::{Queue, Repeat};
use crate::session::Command;
use crate::track::Track;

/// How far a press goes in the song, in seconds, and one of a button that is held
/// for long.
const STEP: f64 = 5.0;
const LONG_STEP: f64 = 15.0;
/// The listener who looks for a place never ends the song, in seconds.
const END: f64 = 1.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Face {
    #[default]
    Cover,
    Words,
    Queue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Shuffle,
    Previous,
    Play,
    Next,
    Repeat,
}

const CONTROLS: [Control; 5] = [
    Control::Shuffle,
    Control::Previous,
    Control::Play,
    Control::Next,
    Control::Repeat,
];

/// What has the focus beside the cover, from the top to the bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// The place in the song.
    Bar,
    Control(Control),
    /// The way to another face.
    Way(Face),
}

/// What a finger can touch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Control(Control),
    Way(Face),
    /// A line of the words.
    Line(usize),
    /// A song of the queue.
    Upcoming(usize),
    /// What takes it out.
    Removal(usize),
}

/// What the threads have to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Errand {
    Play(Order<Track>),
    FindWords(Track),
}

/// What the view shows once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    /// There is nothing in this direction; `None` for a button that does nothing.
    Nudge(Option<Direction>),
    /// The listener leaves the screen.
    Leave,
}

pub struct Playing {
    playback: Playback<Track>,
    face: Face,
    focus: Focus,
    /// Those of the current song, once they are found.
    words: Option<Lyrics>,
    /// They are still looked for.
    awaits_words: bool,
    /// The cover leads to them. While they are looked for, as it did for the song
    /// before: the buttons do not move at each song.
    leads_to_words: bool,
    /// The line that the listener looks at, in place of the one that is sung.
    line: Option<usize>,
    /// The upcoming song that has the focus.
    upcoming: usize,
    /// The focus is on the button that takes it out of the queue.
    is_on_removal: bool,
    /// The place that the listener looks for in the song, in seconds.
    sought: Option<f64>,
    errands: Vec<Errand>,
    signs: Vec<Sign>,
}

impl Default for Playing {
    fn default() -> Self {
        Self {
            playback: Playback::default(),
            face: Face::Cover,
            focus: Focus::Control(Control::Play),
            words: None,
            awaits_words: false,
            leads_to_words: false,
            line: None,
            upcoming: 0,
            is_on_removal: false,
            sought: None,
            errands: Vec::new(),
            signs: Vec::new(),
        }
    }
}

impl Playing {
    pub fn song(&self) -> Option<&Track> {
        self.queue().current()
    }

    pub fn queue(&self) -> &Queue<Track> {
        self.playback.queue()
    }

    pub fn is_playing(&self) -> bool {
        self.playback.is_playing()
    }

    /// Whether this ticket is that of the song that plays.
    pub fn is_at(&self, ticket: Ticket) -> bool {
        self.playback.is_at(ticket)
    }

    /// Whether there is nothing left to play.
    pub fn has_ended(&self) -> bool {
        self.playback.has_ended()
    }

    /// Where the song is, or the place that the listener looks for, in seconds.
    pub fn position(&self) -> f64 {
        self.sought.unwrap_or(self.playback.position())
    }

    /// Where the song is, whatever place the listener looks for, in seconds.
    pub fn reached(&self) -> f64 {
        self.playback.position()
    }

    /// In seconds; zero when it is not known.
    pub fn length(&self) -> f64 {
        self.song()
            .map_or(0.0, |track| track.song().length.as_secs_f64())
    }

    pub fn face(&self) -> Face {
        self.face
    }

    pub fn focus(&self) -> Focus {
        self.focus
    }

    pub fn words(&self) -> Option<&Lyrics> {
        self.words.as_ref()
    }

    /// Whether they are still looked for.
    pub fn awaits_words(&self) -> bool {
        self.awaits_words
    }

    /// The line to show in the middle of the words.
    pub fn line(&self) -> Option<usize> {
        self.line.or_else(|| self.sung())
    }

    /// The line that is sung.
    pub fn sung(&self) -> Option<usize> {
        let time = Duration::try_from_secs_f64(self.playback.position()).ok()?;
        self.words.as_ref()?.sung_at(time)
    }

    /// Whether the listener looks at a line that A would sing.
    pub fn is_on_line(&self) -> bool {
        self.line.is_some() && self.words.as_ref().is_some_and(Lyrics::is_timed)
    }

    /// The upcoming song that has the focus, and whether it is on the button that
    /// takes it out.
    pub fn queue_focus(&self) -> (usize, bool) {
        (self.upcoming, self.is_on_removal)
    }

    /// The faces that the cover leads to.
    pub fn ways(&self) -> &'static [Face] {
        if self.leads_to_words {
            &[Face::Words, Face::Queue]
        } else {
            &[Face::Queue]
        }
    }

    pub fn take_errands(&mut self) -> Vec<Errand> {
        std::mem::take(&mut self.errands)
    }

    pub fn take_signs(&mut self) -> Vec<Sign> {
        std::mem::take(&mut self.signs)
    }

    /// Plays these songs, from the cover.
    pub fn play(&mut self, queue: Queue<Track>) {
        self.face = Face::Cover;
        self.focus = Focus::Control(Control::Play);
        self.change(|playback| playback.play(queue));
    }

    /// Plays these songs too, or now if nothing plays.
    pub fn add(&mut self, rank: Rank, songs: Vec<Track>) {
        self.change(|playback| match rank {
            Rank::Next => playback.insert_next(songs),
            Rank::Last => playback.extend(songs),
        });
    }

    /// The next song was copied from the server, or its copy is gone.
    pub fn find_next_again(&mut self) {
        self.change(Playback::find_next_again);
    }

    /// The words of a song were looked for.
    pub fn learn(&mut self, track: &Track, words: Option<Lyrics>) {
        if self.song() == Some(track) {
            let is_said = |words: &Lyrics| words.lines().iter().any(|it| !it.text.is_empty());
            self.words = words.filter(is_said);
            self.awaits_words = false;
            self.leads_to_words = self.words.is_some();
            if !self.leads_to_words && self.focus == Focus::Way(Face::Words) {
                self.focus = Focus::Way(Face::Queue);
            }
        }
    }

    pub fn take(&mut self, report: Report) {
        let before = self.queue().upcoming().len();
        self.change(|playback| playback.take(report));
        let count = self.queue().upcoming().len();
        // The focus stays on the same song, unless it is the one that starts.
        let gone = before.saturating_sub(count);
        self.is_on_removal &= gone <= self.upcoming && count > 0;
        self.upcoming = self.upcoming.saturating_sub(gone);
    }

    /// Puts the focus on what a finger touches. False when it is not there any more.
    pub fn point(&mut self, target: Target) -> bool {
        match (target, self.face) {
            (Target::Control(control), Face::Cover) => self.focus = Focus::Control(control),
            (Target::Way(face), Face::Cover) if self.ways().contains(&face) => {
                self.focus = Focus::Way(face);
            }
            (Target::Line(line), Face::Words) => {
                let lines = self.words.as_ref().map_or(&[][..], Lyrics::lines);
                if !self.is_timed() || lines.get(line).is_none_or(|it| it.text.is_empty()) {
                    return false;
                }
                self.line = Some(line);
            }
            (Target::Upcoming(place) | Target::Removal(place), Face::Queue)
                if place < self.queue().upcoming().len() =>
            {
                self.upcoming = place;
                self.is_on_removal = matches!(target, Target::Removal(_));
            }
            _ => return false,
        }
        true
    }

    /// A finger is on this part of the bar, from 0 to 1. The song goes on from there
    /// once it leaves.
    pub fn slide(&mut self, part: f64) {
        self.seek_to(part * self.length());
    }

    fn seek_to(&mut self, position: f64) {
        let last = (self.length() - END).max(0.0);
        if !self.playback.has_ended() && last > 0.0 {
            self.sought = Some(position.clamp(0.0, last));
        }
    }

    /// Forgets the place that was looked for.
    pub fn cancel_slide(&mut self) {
        self.sought = None;
    }

    /// Goes on from the place that was looked for.
    pub fn arrive(&mut self) {
        if let Some(position) = self.sought.take() {
            self.change(|playback| playback.seek(position));
        }
    }

    /// Does what the system asks, whatever the listener sees.
    pub fn obey(&mut self, command: Command) {
        match command {
            Command::Play if !self.is_playing() => self.toggle(),
            Command::Pause if self.is_playing() => self.toggle(),
            Command::Play | Command::Pause => {}
            Command::Next if self.can_skip() => self.change(Playback::skip),
            Command::Next => {}
            Command::Previous => self.change(Playback::go_back),
            Command::Seek(position) => {
                self.seek_to(position);
                self.arrive();
            }
        }
    }

    pub fn press(&mut self, button: Button) {
        match self.face {
            _ if self.song().is_none() && button != Button::Back => self.nudge(None),
            Face::Cover => self.press_beside_cover(button),
            Face::Words => self.press_in_words(button),
            Face::Queue => self.press_in_queue(button),
        }
    }

    pub fn repeat(&mut self, held: Held) {
        match (held.button, self.focus) {
            (Button::Left, Focus::Bar) if held.long => self.look_for(-LONG_STEP),
            (Button::Right, Focus::Bar) if held.long => self.look_for(LONG_STEP),
            _ => self.press(held.button),
        }
    }

    /// The song goes on from the place that was looked for once the button is up:
    /// a server is not asked for all those on the way.
    pub fn release(&mut self, button: Button) {
        if matches!(button, Button::Left | Button::Right) {
            self.arrive();
        }
    }

    fn press_beside_cover(&mut self, button: Button) {
        match button {
            Button::Up => self.move_across(Direction::Up),
            Button::Down => self.move_across(Direction::Down),
            Button::Left => self.move_along(Direction::Left),
            Button::Right => self.move_along(Direction::Right),
            Button::Confirm => match self.focus {
                Focus::Bar => self.toggle(),
                Focus::Control(control) => self.act(control),
                Focus::Way(face) => self.show(face),
            },
            Button::Action if self.leads_to_words => self.show(Face::Words),
            Button::Back => self.signs.push(Sign::Leave),
            _ => self.nudge(None),
        }
    }

    fn act(&mut self, control: Control) {
        match control {
            Control::Shuffle => {
                let is_shuffled = !self.queue().is_shuffled();
                self.change(|playback| playback.shuffle(is_shuffled, &mut rand::rng()));
            }
            Control::Previous => self.change(Playback::go_back),
            Control::Play => self.toggle(),
            Control::Next if self.can_skip() => self.change(Playback::skip),
            Control::Next => self.nudge(None),
            Control::Repeat => {
                let repeat = match self.queue().repeat {
                    Repeat::Off => Repeat::All,
                    Repeat::All => Repeat::One,
                    Repeat::One => Repeat::Off,
                };
                self.change(|playback| playback.repeat(repeat));
            }
        }
    }

    /// Whether another song comes after this one, when the listener asks for it.
    pub fn can_skip(&self) -> bool {
        let queue = self.queue();
        queue.upcoming().len() > 0 || (queue.repeat == Repeat::All && !queue.is_empty())
    }

    pub fn toggle(&mut self) {
        self.change(Playback::toggle);
    }

    /// Goes up or down beside the cover.
    fn move_across(&mut self, direction: Direction) {
        let focus = match (self.focus, direction) {
            (Focus::Control(_), Direction::Up) => Some(Focus::Bar),
            (Focus::Control(_), _) => self.ways().first().map(|&face| Focus::Way(face)),
            (Focus::Bar, Direction::Down) | (Focus::Way(_), Direction::Up) => {
                Some(Focus::Control(Control::Play))
            }
            _ => None,
        };
        self.focus_on(focus, direction);
    }

    /// Goes left or right beside the cover.
    fn move_along(&mut self, direction: Direction) {
        let is_right = direction == Direction::Right;
        let focus = match self.focus {
            Focus::Bar => {
                self.look_for(if is_right { STEP } else { -STEP });
                return;
            }
            Focus::Control(control) => beside(&CONTROLS, &control, is_right).map(Focus::Control),
            Focus::Way(face) => beside(self.ways(), &face, is_right).map(Focus::Way),
        };
        self.focus_on(focus, direction);
    }

    fn focus_on(&mut self, focus: Option<Focus>, direction: Direction) {
        match focus {
            Some(focus) => self.focus = focus,
            None => self.nudge(Some(direction)),
        }
    }

    fn look_for(&mut self, distance: f64) {
        let last = self.length() - END;
        let from = self.position();
        let to = (from + distance).clamp(0.0, last.max(0.0));
        if self.playback.has_ended() || last <= 0.0 || to == from {
            let is_right = distance > 0.0;
            self.nudge(Some(if is_right {
                Direction::Right
            } else {
                Direction::Left
            }));
        } else {
            self.sought = Some(to);
        }
    }

    fn press_in_words(&mut self, button: Button) {
        match button {
            Button::Up => self.look_at_line(Direction::Up),
            Button::Down => self.look_at_line(Direction::Down),
            Button::Confirm => match self.line.filter(|_| self.is_on_line()) {
                Some(line) => self.sing(line),
                None => self.toggle(),
            },
            Button::Back if self.is_on_line() => self.line = None,
            Button::Back | Button::Action => self.show(Face::Cover),
            Button::Left => self.nudge(Some(Direction::Left)),
            Button::Right => self.nudge(Some(Direction::Right)),
            _ => self.nudge(None),
        }
    }

    /// Goes to the closest line that has words.
    fn look_at_line(&mut self, direction: Direction) {
        let lines = self.words.as_ref().map_or(&[][..], Lyrics::lines);
        let is_said = |line: &usize| !lines[*line].text.is_empty();
        let line = if direction == Direction::Down {
            let next = self.line().map_or(0, |line| line + 1);
            // Words without times show their first line.
            let next = next.max(usize::from(!self.is_timed()));
            (next..lines.len()).find(is_said)
        } else {
            (0..self.line().unwrap_or(0)).rev().find(is_said)
        };
        match line {
            Some(_) => self.line = line,
            None => self.nudge(Some(direction)),
        }
    }

    fn is_timed(&self) -> bool {
        self.words.as_ref().is_some_and(Lyrics::is_timed)
    }

    fn sing(&mut self, line: usize) {
        self.line = None;
        let lines = self.words.as_ref().map_or(&[][..], Lyrics::lines);
        if let Some(line) = lines.get(line) {
            let at = line.at.as_secs_f64();
            if !self.is_playing() {
                self.toggle();
            }
            self.change(|playback| playback.seek(at));
        }
    }

    fn press_in_queue(&mut self, button: Button) {
        let count = self.queue().upcoming().len();
        let upcoming = self.upcoming;
        match button {
            Button::Up if upcoming > 0 => self.upcoming -= 1,
            Button::Down if upcoming + 1 < count => self.upcoming += 1,
            Button::Right if count > 0 && !self.is_on_removal => self.is_on_removal = true,
            Button::Left if self.is_on_removal => self.is_on_removal = false,
            Button::Confirm if self.is_on_removal => {
                self.change(|playback| playback.remove(upcoming));
                self.upcoming = upcoming.min(count.saturating_sub(2));
                self.is_on_removal = count > 1;
            }
            Button::Confirm if count > 0 => {
                self.change(|playback| playback.jump(upcoming));
                self.upcoming = 0;
            }
            Button::Back => self.show(Face::Cover),
            _ => self.nudge(direction_of(button)),
        }
    }

    fn show(&mut self, face: Face) {
        self.face = face;
        self.line = None;
        self.upcoming = 0;
        self.is_on_removal = false;
    }

    fn nudge(&mut self, direction: Option<Direction>) {
        self.signs.push(Sign::Nudge(direction));
    }

    /// Does something with the songs, and follows them.
    fn change(&mut self, act: impl FnOnce(&mut Playback<Track>) -> Vec<Order<Track>>) {
        let before = self.song().cloned();
        let orders = act(&mut self.playback);
        self.errands.extend(orders.into_iter().map(Errand::Play));
        let song = self.song().cloned();
        if song == before {
            return;
        }
        self.sought = None;
        self.line = None;
        self.words = None;
        self.awaits_words = song.is_some();
        self.errands.extend(song.map(Errand::FindWords));
    }
}

/// What is on the left or on the right of this.
pub(crate) fn beside<T: Copy + PartialEq>(all: &[T], it: &T, is_right: bool) -> Option<T> {
    let place = all.iter().position(|one| one == it)?;
    let place = if is_right {
        place + 1
    } else {
        place.checked_sub(1)?
    };
    all.get(place).copied()
}

pub(crate) fn direction_of(button: Button) -> Option<Direction> {
    match button {
        Button::Up => Some(Direction::Up),
        Button::Down => Some(Direction::Down),
        Button::Left => Some(Direction::Left),
        Button::Right => Some(Direction::Right),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Song;
    use crate::track;

    const TIMED: &str = "[00:10]One\n[00:20]\n[00:30]Three";

    fn track(title: &str) -> Track {
        track::test::track(Song {
            id: title.to_owned(),
            title: title.to_owned(),
            length: Duration::from_secs(100),
            ..Song::default()
        })
    }

    /// Plays these songs, the first of which has started.
    fn playing(titles: &[&str]) -> Playing {
        let mut playing = Playing::default();
        let tracks = titles.iter().map(|title| track(title)).collect();
        playing.play(Queue::new(tracks, 0));
        playing.take(Report::Started(1));
        playing.take_errands();
        playing
    }

    fn with_words(words: &str) -> Playing {
        let mut playing = playing(&["a", "b"]);
        let song = playing.song().cloned();
        if let Some(song) = song {
            playing.learn(&song, Some(Lyrics::parse(words)));
        }
        assert!(!playing.awaits_words());
        playing.press(Button::Action);
        assert_eq!(playing.face(), Face::Words);
        playing.take(Report::Reached(1, 0.0));
        playing
    }

    fn press(playing: &mut Playing, buttons: &[Button]) {
        for button in buttons {
            playing.press(*button);
            playing.release(*button);
        }
    }

    fn titles(playing: &Playing) -> Vec<&str> {
        let queue = playing.queue();
        let songs = queue.current().into_iter().chain(queue.upcoming());
        songs.map(|track| &*track.song().title).collect()
    }

    fn sought(playing: &mut Playing) -> Vec<f64> {
        let errands = playing.take_errands().into_iter();
        let places = errands.filter_map(|errand| match errand {
            Errand::Play(Order::Seek(position)) => Some(position),
            _ => None,
        });
        places.collect()
    }

    #[test]
    fn a_song_that_starts_has_its_words_looked_for() {
        let mut playing = Playing::default();
        let (first, second) = (track("a"), track("b"));
        playing.play(Queue::new(vec![first.clone(), second.clone()], 0));
        let errands = playing.take_errands();
        assert_eq!(errands.last(), Some(&Errand::FindWords(first.clone())));
        playing.learn(&first, Some(Lyrics::parse(TIMED)));
        press(&mut playing, &[Button::Down]);
        assert_eq!(playing.focus(), Focus::Way(Face::Words));
        playing.take(Report::Started(2));
        assert_eq!(playing.focus(), Focus::Way(Face::Words));
        assert_eq!(playing.words(), None);
        // They came too late.
        playing.learn(&first, Some(Lyrics::parse(TIMED)));
        assert_eq!(playing.words(), None);
        // Nobody sings in this one.
        playing.learn(&second, Some(Lyrics::parse("[00:00]")));
        assert_eq!(playing.focus(), Focus::Way(Face::Queue));
        assert_eq!(playing.ways(), [Face::Queue]);
        let errands = playing.take_errands();
        assert_eq!(errands.last(), Some(&Errand::FindWords(second)));
    }

    #[test]
    fn without_a_song_the_listener_can_only_leave() {
        let mut playing = Playing::default();
        press(&mut playing, &[Button::Down, Button::Confirm]);
        assert_eq!(playing.face(), Face::Cover);
        assert!(!playing.take_signs().contains(&Sign::Leave));
        press(&mut playing, &[Button::Back]);
        assert_eq!(playing.take_signs(), [Sign::Leave]);
    }

    #[test]
    fn a_song_goes_to_the_place_that_was_looked_for_once_the_button_is_up() {
        let mut playing = playing(&["a", "b"]);
        playing.take(Report::Reached(1, 50.0));
        playing.press(Button::Up);
        assert_eq!(playing.focus(), Focus::Bar);
        playing.press(Button::Right);
        for _ in 0..2 {
            playing.repeat(Held {
                button: Button::Right,
                long: true,
            });
        }
        playing.take(Report::Reached(1, 51.0));
        assert_eq!(playing.position(), 50.0 + STEP + 2.0 * LONG_STEP);
        assert!(sought(&mut playing).is_empty());
        playing.release(Button::Right);
        assert_eq!(sought(&mut playing), [85.0]);
        press(&mut playing, &[Button::Right; 5]);
        assert_eq!(playing.position(), 99.0);
        assert_eq!(
            playing.take_signs().last(),
            Some(&Sign::Nudge(Some(Direction::Right)))
        );
        // The place was in the song that has just ended.
        playing.press(Button::Left);
        playing.take(Report::Started(2));
        playing.release(Button::Left);
        assert_eq!(playing.position(), 0.0);
    }

    #[test]
    fn the_words_follow_the_song_until_a_line_is_chosen() {
        let mut playing = with_words(TIMED);
        assert_eq!(playing.line(), None);
        assert!(playing.words().is_some());
        playing.take(Report::Reached(1, 12.0));
        assert_eq!((playing.line(), playing.is_on_line()), (Some(0), false));
        press(&mut playing, &[Button::Down]);
        assert_eq!((playing.line(), playing.sung()), (Some(2), Some(0)));
        press(&mut playing, &[Button::Back]);
        assert_eq!((playing.face(), playing.line()), (Face::Words, Some(0)));
        press(&mut playing, &[Button::Down, Button::Confirm]);
        assert_eq!(sought(&mut playing), [30.0]);
        assert_eq!((playing.line(), playing.is_on_line()), (Some(2), false));
        press(&mut playing, &[Button::Confirm]);
        assert!(!playing.is_playing());
        press(&mut playing, &[Button::Up, Button::Confirm]);
        assert!(playing.is_playing());
        press(&mut playing, &[Button::Back]);
        assert_eq!(playing.face(), Face::Cover);
    }

    #[test]
    fn words_without_times_are_read_line_by_line() {
        let mut playing = with_words("One\n\nThree");
        press(&mut playing, &[Button::Down]);
        assert_eq!((playing.line(), playing.is_on_line()), (Some(2), false));
        press(&mut playing, &[Button::Up, Button::Up]);
        assert_eq!(playing.line(), Some(0));
        press(&mut playing, &[Button::Confirm]);
        assert!(!playing.is_playing());
        press(&mut playing, &[Button::Back]);
        assert_eq!(playing.face(), Face::Cover);
    }

    #[test]
    fn a_song_of_the_queue_is_chosen_or_taken_out() {
        let mut playing = playing(&["a", "b", "c", "d"]);
        press(&mut playing, &[Button::Down, Button::Confirm]);
        assert_eq!(playing.face(), Face::Queue);
        press(
            &mut playing,
            &[Button::Down, Button::Right, Button::Confirm],
        );
        assert_eq!(titles(&playing), ["a", "b", "d"]);
        assert_eq!(playing.queue_focus(), (1, true));
        press(&mut playing, &[Button::Confirm]);
        assert_eq!(playing.queue_focus(), (0, true));
        press(&mut playing, &[Button::Left, Button::Confirm]);
        assert_eq!(titles(&playing), ["b"]);
        press(&mut playing, &[Button::Right, Button::Confirm]);
        assert_eq!(titles(&playing), ["b"]);
    }

    #[test]
    fn the_focus_stays_on_a_song_of_the_queue_that_moves_up() {
        let mut playing = playing(&["a", "b", "c", "d"]);
        press(&mut playing, &[Button::Down, Button::Confirm]);
        press(&mut playing, &[Button::Down, Button::Right]);
        playing.take(Report::Started(2));
        assert_eq!(playing.queue_focus(), (0, true));
        // The button would take out another song.
        playing.take(Report::Started(3));
        assert_eq!(playing.queue_focus(), (0, false));
    }

    #[test]
    fn no_button_leads_out_of_what_is_there() {
        let buttons = [
            Button::Up,
            Button::Down,
            Button::Left,
            Button::Right,
            Button::Confirm,
            Button::Back,
            Button::Action,
            Button::Menu,
        ];
        let mut playing = with_words(TIMED);
        for _ in 0..20_000 {
            press(
                &mut playing,
                &[buttons[rand::random_range(0..buttons.len())]],
            );
            let count = playing.queue().upcoming().len();
            assert!(playing.queue_focus().0 < count.max(1));
            assert!(count > 0 || !playing.queue_focus().1);
            let lines = playing.words().map_or(0, |words| words.lines().len());
            assert!(playing.line().is_none_or(|line| line < lines));
            if let Focus::Way(face) = playing.focus() {
                assert!(playing.ways().contains(&face));
            }
            assert!((0.0..100.0).contains(&playing.position()));
        }
    }

    #[test]
    fn the_song_goes_on_from_where_a_finger_leaves_the_bar() {
        let mut playing = playing(&["a", "b"]);
        playing.take(Report::Reached(1, 10.0));
        playing.slide(0.5);
        assert_eq!(playing.position(), 50.0);
        playing.cancel_slide();
        assert_eq!(playing.position(), 10.0);
        playing.slide(0.7);
        playing.arrive();
        assert_eq!(playing.position(), 70.0);
        // Not the very end, where there is nothing to hear.
        playing.slide(2.0);
        assert!(playing.position() < playing.length());
    }

    #[test]
    fn a_finger_only_points_at_what_the_face_has() {
        let mut playing = playing(&["a", "b", "c"]);
        assert!(!playing.point(Target::Way(Face::Words)));
        assert!(!playing.point(Target::Upcoming(0)));
        assert!(playing.point(Target::Way(Face::Queue)));
        playing.press(Button::Confirm);
        assert!(!playing.point(Target::Control(Control::Play)));
        assert!(!playing.point(Target::Removal(2)));
        assert!(playing.point(Target::Removal(1)));
        playing.press(Button::Confirm);
        assert!(!playing.point(Target::Removal(1)));
    }
}
