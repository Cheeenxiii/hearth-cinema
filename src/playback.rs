//! What the player shows and does, without Qt or mpv: buttons, time and
//! reports of the film go in, orders for the film come out.
//!
//! No press made by accident loses the viewer's place: the first direction
//! only shows the controls, nothing changes before it is confirmed, what is
//! left open closes by itself, and the place is kept when the viewer leaves.
//!
//! Positions in the film are seconds. Moments are measured from any fixed
//! origin, and handed in by the caller.

mod live;

use std::mem;
use std::ops::Range;
use std::time::Duration;

use hearth_controller::buttons::{Button, Buttons, Device};
use hearth_kit_ui::keys::Command;

use crate::tracks::{List, Row, Tracks};
use live::Live;

pub use live::Dial;

/// The distance between two thumbnails, and one step of the seek bar.
pub const STEP: f64 = 10.0;

/// A step to a thumbnail this close would not be seen: it goes one further.
const SHORTEST_STEP: f64 = 4.9;
const LONG_STEPS: [f64; 5] = [10.0, 20.0, 30.0, 60.0, 120.0];
/// How long a held direction takes to cross a film, at most, unless the
/// longest of these steps is too short for it.
const CROSSING: Duration = Duration::from_secs(12);

const CONTROLS_SHOWN: Duration = Duration::from_secs(5);
const CONTROLS_AFTER_CHANGE: Duration = Duration::from_secs(3);
const CONTROLS_AFTER_PAUSE: Duration = Duration::from_millis(1500);
const LEFT_OPEN: Duration = Duration::from_secs(10);
/// Of a [`Command`]: a key held down does not repeat it.
const NOBODY: Device = Device::Keyboard;
/// How many episodes or channels a direction held for long goes past at a time,
/// at least.
const LONG_DIAL: usize = 5;

/// A film is not searched closer to its end: it would be over at once.
const END: f64 = 5.0;

/// The place is kept this often, in seconds, in case the power goes.
const KEPT_EVERY: f64 = 10.0;

/// Watched for this many seconds, a place is worth a mark.
const WATCHED: f64 = 60.0;
/// Watched for this many seconds after a jump, the film is where it should be.
const SETTLED: f64 = 300.0;
/// Reports of the film further apart than this are not playback.
const LONGEST_REPORT_GAP: f64 = 2.0;
/// The place watched before a jump is marked when it is at least this far.
const MARK_DISTANCE: f64 = 15.0;

/// A film that its server stopped giving is given up after this long.
const MISSED_FOR: Duration = Duration::from_secs(2 * 60);
/// It is opened again at once, and then this often.
const REOPENED_EVERY: Duration = Duration::from_secs(3);
/// One that stops again this close, in seconds, is no longer than that.
const SAME_PLACE: f64 = 1.0;

/// The next video is offered for this long, or as much of it as the film still
/// lasts.
const OFFERED: Duration = Duration::from_secs(15);
/// A press this soon was meant for the film.
const TOO_SOON: Duration = Duration::from_millis(500);
/// The longest time between the two taps of a side.
const DOUBLE_TAP: Duration = Duration::from_millis(300);
/// How long the seconds gone by tapping are shown, and a further tap adds to
/// them.
const SKIP_SHOWN: Duration = Duration::from_millis(800);
const SKIP: u32 = 10;

/// What is known of the course of a film, in seconds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Course {
    pub intro: Option<Range<f64>>,
    /// Where the credits of the end start.
    pub credits: Option<f64>,
    /// `None` when nothing follows the film.
    pub next: Option<Next>,
    /// The videos that it is one of: the episodes of a series, or the channels.
    pub dial: Option<Dial>,
}

/// How the video that follows starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// By itself, unless the viewer declines.
    Alone,
    /// Only for a viewer who has pressed something: there may be nobody left
    /// to watch it.
    Attended,
    /// Only once the viewer asks for it.
    Chosen,
}

/// What is offered over the film while no controls are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    SkipIntro,
    Next(NextOffer),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NextOffer {
    /// The choice that has the focus: to go on with the film.
    pub declines: bool,
    /// The seconds before the next video starts; `None` when it waits.
    pub left: Option<u64>,
}

/// A side of the film that a finger taps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// A tap that a second one may follow.
#[derive(Debug, Clone, Copy)]
struct FilmTap {
    side: Side,
    at: Duration,
    /// What was shown before it.
    before: View,
}

/// The taps that go back or on, while they are shown.
#[derive(Debug, Clone, Copy)]
struct Skip {
    side: Side,
    seconds: u32,
    until: Duration,
}

/// What a finger does over the film.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Touch {
    /// On nothing but the film: shows the controls or hides them, and closes a
    /// list or a row. Tapped twice on a side, goes back or on, and further
    /// with each tap that follows.
    Film(Option<Side>),
    /// Of the controls, or what is offered instead of them.
    Control(Control),
    /// On the bar, at this position.
    Seek(f64),
    /// Leaves the bar.
    SeekEnd,
    /// The system took the finger that was on the bar.
    SeekCancel,
    /// Scrolls the open list or row.
    Scroll,
    /// A line of the open list.
    Row(usize),
    /// An episode or a channel of the open row.
    Dial(usize),
    /// Goes on with the film in place of the next one.
    Decline,
    /// Closes what is open, or else leaves the film.
    Back,
}

/// What the film is asked to do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Order {
    Play,
    Pause,
    Seek(f64),
    Speak {
        /// By [`Track::id`](crate::tracks::Track::id).
        voice: i64,
        /// Whether they are raised over the rest of the sound.
        clear: bool,
    },
    /// Shows these subtitles, by the same.
    Subtitles {
        shown: Option<i64>,
        /// At the top of the picture.
        second: Option<i64>,
    },
    /// Leaves it for the video that follows.
    Next,
    /// Leaves the video for the one at this place of the [`Dial`]. A channel can
    /// be opened again, live.
    Tune(usize),
    Leave,
    /// Puts the window in the small one.
    Shrink,
}

impl Order {
    /// Whether the video is left, whose place is then to be kept.
    pub fn leaves(&self) -> bool {
        matches!(self, Self::Next | Self::Tune(_) | Self::Leave)
    }
}

/// What the directions move between while the controls are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Bar,
    /// Goes to the end of the intro, while it plays.
    SkipIntro,
    /// Plays the film from its start.
    Restart,
    /// Plays the video that follows.
    Next,
    /// Goes back to what the channel shows now.
    GoLive,
    /// Opens the row of the episodes.
    Episodes,
    /// Opens the row of the channels.
    Channels,
    /// Opens a list.
    Tracks(List),
    /// Puts the film in the small window over the other applications.
    Shrink,
}

/// A list of tracks, over its button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenList {
    pub list: List,
    /// The line that has the focus.
    pub row: usize,
    /// It leaves no language out.
    is_whole: bool,
}

/// The search for another place in the film, which is paused meanwhile.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Search {
    from: f64,
    target: f64,
    was_paused: bool,
    /// A finger is on the bar: the search lasts as long.
    is_held: bool,
}

/// A film that stopped before its end.
#[derive(Debug, Clone, Copy)]
struct Missed {
    since: Duration,
    /// Where it stopped, in seconds.
    place: f64,
    /// It is open again since.
    is_back: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum View {
    #[default]
    Film,
    Controls(Control),
    Search(Search),
    List(OpenList),
    /// The row of the episodes or of the channels, and the place of the one that
    /// has the focus.
    Dial(usize),
}

#[derive(Debug, Default)]
pub struct Playback {
    open: bool,
    /// It has shown a picture since it is open.
    shown: bool,
    /// The system has a small window for it.
    shrinks: bool,
    /// 0 while it is not known, as for a film recorded without one.
    length: f64,
    /// Only for a channel.
    live: Option<Live>,
    seekable: bool,
    /// Where each scene starts, in order.
    scenes: Vec<f64>,
    tracks: Tracks,
    course: Course,
    /// The next video has the focus on declining it.
    declines: bool,
    /// The viewer goes on to the end of the film.
    declined: bool,
    /// Since when the next video is offered.
    next_since: Option<Duration>,
    /// Told by the last [`Self::tick`].
    next_left: Option<u64>,
    /// The viewer has pressed something since the film is open.
    attended: bool,
    position: f64,
    /// Where the film was sent, until it reports that it is there.
    sent_to: Option<f64>,
    paused: bool,
    /// It stands still until more of it is read.
    starved: bool,
    /// Until the film goes on from there.
    missed: Option<Missed>,
    view: View,
    /// When what is shown closes if nothing is pressed.
    closes: Duration,
    /// The last place that was due.
    kept: f64,
    /// The seconds watched since the last jump.
    watched: f64,
    /// The place watched before the last jumps.
    anchor: Option<f64>,
    buttons: Buttons,
    film_tap: Option<FilmTap>,
    skip: Option<Skip>,
}

impl Missed {
    fn is_near(&self, place: f64) -> bool {
        (place - self.place).abs() < SAME_PLACE
    }
}

impl Playback {
    /// The film is open at `position`, and waits for its first order.
    pub fn opened(
        &mut self,
        position: f64,
        seekable: bool,
        scenes: Vec<f64>,
        tracks: Tracks,
        now: Duration,
    ) -> Vec<Order> {
        *self = Self {
            open: true,
            shrinks: self.shrinks,
            length: self.length,
            course: mem::take(&mut self.course),
            seekable,
            scenes,
            tracks,
            position,
            kept: position,
            ..Self::default()
        };
        self.show_controls(now + CONTROLS_AFTER_CHANGE);
        let mut orders = self.settle();
        orders.push(Order::Play);
        orders
    }

    /// A channel is open, and waits for its first order.
    pub fn tuned(&mut self, dial: Dial, tracks: Tracks, now: Duration) -> Vec<Order> {
        let orders = self.opened(0.0, true, Vec::new(), tracks, now);
        self.course.dial = Some(dial);
        self.live = Some(Live::default());
        orders
    }

    /// What libmpv keeps of a channel.
    pub fn keeps(&mut self, kept: Range<f64>, now: Duration) {
        if let Some(live) = &mut self.live {
            live.keep(kept);
            live.pass(now);
        }
    }

    /// Whether the system has a small window for films.
    pub fn set_shrinks(&mut self, shrinks: bool) {
        self.shrinks = shrinks;
    }

    pub fn shrinks(&self) -> bool {
        self.shrinks
    }

    /// Forgets the film, and keeps what belongs to the device.
    pub fn reset(&mut self) {
        *self = Self {
            shrinks: self.shrinks,
            ..Self::default()
        };
    }

    /// The film is this long, as far as is known now.
    pub fn lasts(&mut self, length: f64) {
        self.length = length;
    }

    /// The course of the film is found, maybe before it is open.
    pub fn follows(&mut self, course: Course) {
        self.course = course;
    }

    /// The film stopped before its end. Tells how long to wait before it is
    /// opened again, at its [`Self::position`]; `None` for one that never played,
    /// or that always stops there.
    pub fn misses(&mut self, now: Duration) -> Option<Duration> {
        let place = self.place()?;
        let last = self.missed;
        let since = last.map_or(now, |missed| missed.since);
        let stops_there = last.is_some_and(|it| it.is_back && it.is_near(place));
        self.missed = Some(Missed {
            since,
            place,
            is_back: false,
        });
        let wait = last.map_or(Duration::ZERO, |_| REOPENED_EVERY);
        (now < since + MISSED_FOR && !stops_there).then_some(wait)
    }

    /// Whether the film is closed until it can be read again. What it is asked
    /// meanwhile is done then.
    pub fn is_away(&self) -> bool {
        self.missed.is_some_and(|missed| !missed.is_back)
    }

    /// The film is open again.
    pub fn reopened(&mut self) -> Vec<Order> {
        if let Some(missed) = &mut self.missed {
            missed.is_back = true;
        }
        self.sent_to = Some(self.position());
        self.starved = false;
        let mut orders = self.settle();
        orders.extend((!self.paused).then_some(Order::Play));
        orders
    }

    /// The film stands still until more of it is read, or no more.
    pub fn starves(&mut self, is_starved: bool) {
        self.starved = is_starved;
    }

    /// The film did not go where it was sent.
    pub fn refused(&mut self) {
        self.sent_to = None;
    }

    /// The film shows the picture at `position`.
    pub fn reached(&mut self, position: f64) {
        if self.sent_to.is_some() {
            return;
        }
        let watched = position - self.position;
        if (0.0..LONGEST_REPORT_GAP).contains(&watched) {
            self.watched += watched;
        }
        self.position = position.max(0.0);
        if self.missed.is_some_and(|it| !it.is_near(position)) {
            self.missed = None;
        }
        if self.watched >= SETTLED {
            self.anchor = None;
        }
        self.keep_up();
    }

    /// Follows the film through its course.
    fn keep_up(&mut self) {
        let is_gone = match self.view {
            View::Controls(Control::SkipIntro) => !self.is_in_intro(),
            View::Controls(Control::GoLive) => self.behind(self.position()).is_none(),
            _ => false,
        };
        if is_gone {
            self.view = View::Controls(Control::Bar);
        }
        if !self.is_ending() {
            self.declined = false;
        }
    }

    /// Whether there is an intro to skip now.
    pub fn is_in_intro(&self) -> bool {
        let intro = self.course.intro.as_ref();
        self.seekable && intro.is_some_and(|intro| intro.contains(&self.position()))
    }

    /// Whether the credits have started, or would have by now.
    fn is_ending(&self) -> bool {
        let offered = OFFERED.as_secs_f64();
        let last = (self.length > 2.0 * offered).then_some(self.length - offered);
        let ending = self.course.credits.or(last);
        self.shown && ending.is_some_and(|ending| self.position() >= ending)
    }

    /// Whether the viewer has seen all but the credits.
    pub fn is_watched(&self) -> bool {
        let is_known = self.course.credits.is_some() || self.course.next.is_some();
        is_known && self.is_ending()
    }

    pub fn offer(&self) -> Option<Offer> {
        if self.view != View::Film || self.paused || !self.shown {
            return None;
        }
        if self.course.next.is_some() && self.is_ending() && !self.declined {
            return Some(Offer::Next(NextOffer {
                declines: self.declines,
                left: self.next_left,
            }));
        }
        self.is_in_intro().then_some(Offer::SkipIntro)
    }

    /// Whether the next video starts once this one is over.
    pub fn goes_on(&self) -> bool {
        !self.declined
            && match self.course.next {
                None => false,
                Some(Next::Alone) => true,
                Some(Next::Attended) => self.attended,
                Some(Next::Chosen) => false,
            }
    }

    /// Whether the viewer was there to press something.
    pub fn attended(&self) -> bool {
        self.attended
    }

    pub fn has_next(&self) -> bool {
        self.course.next.is_some()
    }

    /// The film shows its first picture, or the one where it was last sent.
    pub fn arrived(&mut self, now: Duration) {
        self.shown = true;
        if let Some(position) = self.sent_to.take() {
            self.position = position;
        }
        if let Some(live) = &mut self.live {
            live.begin(self.position, now);
        }
        self.keep_up();
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The first place that the viewer can go to.
    pub fn start(&self) -> f64 {
        self.live.as_ref().map_or(0.0, Live::start)
    }

    /// Where the film ends, or where the channel is now.
    pub fn length(&self) -> f64 {
        self.live.as_ref().map_or(self.length, Live::edge)
    }

    /// How far a position is behind what the channel shows now; `None` when it
    /// is live, or in a film.
    pub fn behind(&self, position: f64) -> Option<f64> {
        self.live.as_ref()?.behind(position)
    }

    /// Where the film is, or is about to be.
    pub fn position(&self) -> f64 {
        self.sent_to.unwrap_or(self.position)
    }

    /// The place to come back to; `None` in a film that has shown nothing, or
    /// that can only start from its beginning, and in a channel.
    pub fn place(&self) -> Option<f64> {
        (self.shown && self.seekable && self.live.is_none()).then(|| self.position())
    }

    /// The place, each time it is due to be kept.
    pub fn due_place(&mut self) -> Option<f64> {
        let place = self.place()?;
        if (place - self.kept).abs() < KEPT_EVERY {
            return None;
        }
        self.kept = place;
        Some(place)
    }

    /// Where the film ends, as far as it is known.
    pub fn end(&self) -> f64 {
        self.length.max(self.position())
    }

    /// Whether a film that stopped by itself was over. Otherwise its file is
    /// cut short, or cannot be read any more. A channel never is.
    pub fn is_over(&self) -> bool {
        self.live.is_none()
            && self.shown
            && (self.length == 0.0 || self.length - self.position() < END)
    }

    /// How a channel that stopped by itself goes on: its server may have given
    /// up on a viewer who has paused it. One that stops live is gone, and one
    /// that stops again before the viewer does anything.
    pub fn rejoin(&self) -> Option<Order> {
        if !self.attended {
            return None;
        }
        self.behind(self.position())?;
        Some(Order::Tune(self.current()?))
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    /// Whether there is something to watch without a press of a button.
    pub fn is_playing(&self) -> bool {
        self.shown && !self.paused
    }

    /// Whether the film owes a picture to the viewer, who sees another one
    /// meanwhile.
    pub fn is_late(&self) -> bool {
        let is_starved = self.starved && !self.paused;
        self.shown && (is_starved || self.sent_to.is_some() || self.is_away())
    }

    /// Where the search has got to; `None` when there is none.
    pub fn target(&self) -> Option<f64> {
        match self.view {
            View::Search(search) => Some(search.target),
            _ => None,
        }
    }

    /// Whether it is a finger that searches, still on the bar.
    pub fn held(&self) -> bool {
        matches!(self.view, View::Search(Search { is_held: true, .. }))
    }

    /// The control in focus; `None` when they are not shown.
    pub fn focus(&self) -> Option<Control> {
        match self.view {
            View::Controls(control) => Some(control),
            _ => None,
        }
    }

    pub fn open_list(&self) -> Option<OpenList> {
        match self.view {
            View::List(open) => Some(open),
            _ => None,
        }
    }

    /// The place of the video that plays among the episodes or the channels.
    pub fn current(&self) -> Option<usize> {
        self.course.dial.map(|dial| dial.current)
    }

    /// Whether there are other episodes or channels.
    pub fn has_others(&self) -> bool {
        self.course.dial.is_some_and(|dial| dial.count > 1)
    }

    /// What opens their row.
    fn dial_control(&self) -> Control {
        if self.live.is_some() {
            Control::Channels
        } else {
            Control::Episodes
        }
    }

    /// The place that has the focus while their row is open.
    pub fn chosen(&self) -> Option<usize> {
        match self.view {
            View::Dial(place) => Some(place),
            _ => None,
        }
    }

    pub fn rows(&self, open: OpenList) -> Vec<Row> {
        self.tracks.rows(open.list, open.is_whole)
    }

    pub fn tracks(&self) -> &Tracks {
        &self.tracks
    }

    /// The place watched before the last jumps, marked on the bar until the
    /// film is settled elsewhere. A channel goes on without the viewer.
    pub fn mark(&self) -> Option<f64> {
        self.anchor
            .filter(|_| self.live.is_none())
            .filter(|anchor| (anchor - self.position()).abs() > MARK_DISTANCE)
    }

    pub fn scenes(&self) -> &[f64] {
        &self.scenes
    }

    /// The scene at `position`, from 1; `None` in a film without scenes.
    pub fn scene(&self, position: f64) -> Option<usize> {
        match self.scenes.partition_point(|start| *start <= position) {
            0 => None,
            scene => Some(scene),
        }
    }

    /// Whether a second tap may still follow the one that showed the controls,
    /// which must not take it.
    pub fn awaits_tap(&self) -> bool {
        self.film_tap.is_some_and(|tap| tap.before == View::Film)
    }

    /// A button ends what taps had started.
    fn forget_taps(&mut self) {
        self.film_tap = None;
        self.skip = None;
    }

    /// Whether time alone will change something: [`Self::tick`] is due.
    pub fn ticking(&self) -> bool {
        self.view != View::Film
            || self.skip.is_some()
            || matches!(self.offer(), Some(Offer::Next(_)))
    }

    /// Whether the viewer can go to another place.
    pub fn seekable(&self) -> bool {
        self.seekable && self.live.as_ref().is_none_or(Live::is_long)
    }

    pub fn press(&mut self, device: Device, button: Button, now: Duration) -> Vec<Order> {
        self.attended = true;
        self.pass(now);
        self.forget_taps();
        if self.buttons.press(device, button, now) {
            self.act(device, button, now)
        } else {
            Vec::new()
        }
    }

    pub fn release(&mut self, device: Device, button: Button, now: Duration) -> Vec<Order> {
        self.pass(now);
        match self.buttons.release(device, button, now) {
            Some(button) => self.act(device, button, now),
            None => Vec::new(),
        }
    }

    pub fn touch(&mut self, touch: Touch, now: Duration) -> Vec<Order> {
        self.attended = true;
        self.pass(now);
        if touch == Touch::Back && matches!(self.view, View::Film | View::Controls(_)) {
            return vec![Order::Leave];
        }
        if !self.open {
            return Vec::new();
        }
        let tapped = self.film_tap.take();
        if let Touch::Film(Some(side)) = touch
            && matches!(self.view, View::Film | View::Controls(_))
            && self.seekable()
            && self.length() > 0.0
        {
            if let Some(orders) = self.tap_again(side, tapped, now) {
                return orders;
            }
            self.film_tap = Some(FilmTap {
                side,
                at: now,
                before: self.view,
            });
        }
        self.skip = None;
        let button = match (touch, self.view) {
            (Touch::Back, _) | (Touch::Film(_), View::List(_) | View::Dial(_)) => Button::Back,
            (Touch::Film(_), View::Film) => {
                self.show_controls(now + CONTROLS_SHOWN);
                return Vec::new();
            }
            (Touch::Film(_), View::Controls(_)) => return self.hide_controls(),
            (Touch::Control(control), View::Controls(_))
                if control == Control::Bar || self.controls().contains(&control) =>
            {
                self.view = View::Controls(control);
                Button::Confirm
            }
            (Touch::Control(control), View::Film) => match (self.offer(), control) {
                (Some(Offer::SkipIntro), Control::SkipIntro) => Button::Confirm,
                (Some(Offer::Next(_)), Control::Next) => {
                    self.declines = false;
                    Button::Confirm
                }
                _ => return Vec::new(),
            },
            (Touch::Decline, View::Film) if matches!(self.offer(), Some(Offer::Next(_))) => {
                self.declines = true;
                Button::Confirm
            }
            (Touch::Seek(position), View::Controls(_) | View::Search(_)) => {
                return self.search_at(position, now);
            }
            (Touch::SeekEnd, View::Search(_)) => Button::Confirm,
            (Touch::SeekCancel, View::Search(_)) => Button::Back,
            (Touch::Scroll, View::List(_) | View::Dial(_)) => {
                self.closes = now + LEFT_OPEN;
                return Vec::new();
            }
            (Touch::Row(row), View::List(open)) if row < self.rows(open).len() => {
                self.view = View::List(OpenList { row, ..open });
                Button::Confirm
            }
            (Touch::Dial(place), View::Dial(_))
                if self.course.dial.is_some_and(|dial| place < dial.count) =>
            {
                self.view = View::Dial(place);
                Button::Confirm
            }
            _ => return Vec::new(),
        };
        self.act(NOBODY, button, now)
    }

    /// Goes back or on, if this tap follows another of the same side. What the
    /// first of them showed or hid is put back.
    fn tap_again(
        &mut self,
        side: Side,
        tapped: Option<FilmTap>,
        now: Duration,
    ) -> Option<Vec<Order>> {
        let gone = self
            .skip
            .filter(|skip| skip.side == side && now < skip.until);
        if gone.is_none() {
            let first = tapped.filter(|tap| tap.side == side && now - tap.at < DOUBLE_TAP)?;
            self.view = first.before;
        }
        let from = self.position();
        let step = f64::from(SKIP);
        let mut target = match side {
            Side::Left => from - step,
            Side::Right => from + step,
        };
        // A channel only has what it has kept.
        if let (Side::Right, Some(live)) = (side, &self.live) {
            target = target.min(live.latest().map_or(from, |latest| latest.max(from)));
        }
        let target = self.within(target, from);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let moved = (target - from).abs().round() as u32;
        self.skip = Some(Skip {
            side,
            seconds: gone.map_or(0, |skip| skip.seconds) + moved,
            until: now + SKIP_SHOWN,
        });
        if target == from {
            return Some(Vec::new());
        }
        Some(vec![self.send_to(target)])
    }

    /// The seconds gone by tapping, negative when going back, while they are
    /// shown.
    pub fn skipped(&self) -> Option<i64> {
        let skip = self.skip.filter(|skip| skip.seconds > 0);
        skip.map(|skip| match skip.side {
            Side::Left => -i64::from(skip.seconds),
            Side::Right => i64::from(skip.seconds),
        })
    }

    /// The place closest to `target` that can be gone to from `from`.
    fn within(&self, target: f64, from: f64) -> f64 {
        let first = self.start();
        let last = match &self.live {
            Some(live) => live.edge(),
            None => self.length - END,
        };
        target.clamp(first.min(from), last.max(from))
    }

    /// Looks for the place that a finger points at on the bar.
    fn search_at(&mut self, position: f64, now: Duration) -> Vec<Order> {
        if !self.seekable() || self.length() <= 0.0 {
            return Vec::new();
        }
        self.closes = now + LEFT_OPEN;
        let orders = if matches!(self.view, View::Search(_)) {
            Vec::new()
        } else {
            self.start_search()
        };
        self.aim(position);
        if let View::Search(search) = &mut self.view {
            search.is_held = true;
        }
        orders
    }

    fn start_search(&mut self) -> Vec<Order> {
        self.view = View::Search(Search {
            from: self.position(),
            target: self.position(),
            was_paused: self.paused,
            is_held: false,
        });
        self.pause()
    }

    pub fn command(&mut self, command: Command, now: Duration) -> Vec<Order> {
        self.attended = true;
        self.pass(now);
        self.forget_taps();
        if !self.open {
            return Vec::new();
        }
        match command {
            Command::Play | Command::PlayOrPause if self.paused => self.play_on(now),
            Command::Pause | Command::PlayOrPause => self.halt(now),
            Command::Play => Vec::new(),
            Command::Rewind => self.search(Button::Left, now),
            Command::Forward => self.search(Button::Right, now),
        }
    }

    /// Plays from the place that is looked for, or goes on.
    fn play_on(&mut self, now: Duration) -> Vec<Order> {
        if let View::Search(search) = self.view {
            return self.act_on_search(search, NOBODY, Button::Confirm, now);
        }
        self.show_controls(now + CONTROLS_AFTER_PAUSE);
        self.play()
    }

    fn halt(&mut self, now: Duration) -> Vec<Order> {
        if let View::Search(search) = &mut self.view {
            search.was_paused = true;
            return Vec::new();
        }
        self.show_controls(now + CONTROLS_SHOWN);
        self.pause()
    }

    fn search(&mut self, towards: Button, now: Duration) -> Vec<Order> {
        if let View::Search(search) = self.view {
            return self.act_on_search(search, NOBODY, towards, now);
        }
        self.show_controls(now + CONTROLS_SHOWN);
        self.act_on_bar(NOBODY, towards, now)
    }

    fn pass(&mut self, now: Duration) {
        if let Some(live) = &mut self.live {
            live.pass(now);
        }
    }

    /// Repeats the direction held down, and closes what was left open.
    pub fn tick(&mut self, now: Duration) -> Vec<Order> {
        self.pass(now);
        self.skip = self.skip.filter(|skip| now < skip.until);
        self.film_tap = self.film_tap.filter(|tap| now < tap.at + DOUBLE_TAP);
        while let Some(repeat) = self.buttons.due(now) {
            let step = if repeat.long {
                long_step(self.length() - self.start())
            } else {
                STEP
            };
            let places = if repeat.long { self.long_dial() } else { 1 };
            if self.move_target(repeat.button, step)
                || self.move_row(repeat.button)
                || self.move_dial(repeat.button, places)
            {
                self.closes = now + LEFT_OPEN;
            }
        }
        if self.is_next_due(now) {
            return vec![Order::Next];
        }
        if now < self.closes {
            return Vec::new();
        }
        match self.view {
            View::Film | View::Search(Search { is_held: true, .. }) => Vec::new(),
            View::Controls(_) | View::List(_) | View::Dial(_) => self.hide_controls(),
            View::Search(search) => {
                self.show_controls(now);
                self.resume(search)
            }
        }
    }

    /// Counts the time for which the next video is offered.
    fn is_next_due(&mut self, now: Duration) -> bool {
        if !matches!(self.offer(), Some(Offer::Next(_))) {
            self.next_since = None;
            self.next_left = None;
            self.declines = false;
            return false;
        }
        let since = *self.next_since.get_or_insert(now);
        if !self.goes_on() {
            return false;
        }
        let left = (since + OFFERED).saturating_sub(now);
        let shown = left.as_secs_f64().min(self.end() - self.position());
        self.next_left = Some(shown.ceil() as u64);
        left.is_zero()
    }

    fn act(&mut self, device: Device, button: Button, now: Duration) -> Vec<Order> {
        // A film that does not open must not hold the viewer.
        if !self.open {
            return if button == Button::Back {
                vec![Order::Leave]
            } else {
                Vec::new()
            };
        }
        match self.view {
            View::Film => match self.offer() {
                Some(Offer::Next(offer)) => self.act_on_next(offer, button, now),
                Some(Offer::SkipIntro) if button == Button::Confirm => self.skip_intro(),
                _ => self.wake(button, now),
            },
            View::Controls(Control::Bar) => self.act_on_bar(device, button, now),
            View::Controls(control) => self.act_on_button(control, button, now),
            View::List(open) => self.act_on_list(open, device, button, now),
            View::Dial(place) => self.act_on_dial(place, device, button, now),
            View::Search(search) => self.act_on_search(search, device, button, now),
        }
    }

    fn act_on_next(&mut self, offer: NextOffer, button: Button, now: Duration) -> Vec<Order> {
        if self.next_since.is_none_or(|since| now < since + TOO_SOON) {
            return Vec::new();
        }
        match button {
            Button::Left => self.declines = false,
            Button::Right => self.declines = true,
            Button::Confirm if !offer.declines => return vec![Order::Next],
            Button::Confirm | Button::Back => self.declined = true,
            _ => {}
        }
        Vec::new()
    }

    fn skip_intro(&mut self) -> Vec<Order> {
        let Some(end) = self.course.intro.as_ref().map(|intro| intro.end) else {
            return Vec::new();
        };
        self.watched = 0.0;
        self.sent_to = Some(end);
        vec![Order::Seek(end)]
    }

    fn wake(&mut self, button: Button, now: Duration) -> Vec<Order> {
        if button == Button::Back {
            return vec![Order::Leave];
        }
        self.show_controls(now + CONTROLS_SHOWN);
        match button {
            Button::Confirm => self.toggle(now),
            _ => Vec::new(),
        }
    }

    fn act_on_bar(&mut self, device: Device, button: Button, now: Duration) -> Vec<Order> {
        self.closes = now + CONTROLS_SHOWN;
        match button {
            Button::Left | Button::Right if self.seekable() && self.length() > 0.0 => {
                let orders = self.start_search();
                self.step(device, button, now);
                orders
            }
            Button::Up => {
                let controls = self.controls();
                // Another place or another film by accident loses the viewer.
                let safe = controls.iter().find(|control| {
                    !matches!(
                        control,
                        Control::Restart | Control::Next | Control::GoLive | Control::Shrink
                    )
                });
                if let Some(control) = safe.or(controls.first()) {
                    self.view = View::Controls(*control);
                }
                Vec::new()
            }
            Button::Confirm => self.toggle(now),
            Button::Back => self.hide_controls(),
            _ => Vec::new(),
        }
    }

    /// Those above the bar, from the left.
    fn controls(&self) -> Vec<Control> {
        let mut controls = Vec::new();
        if self.is_in_intro() {
            controls.push(Control::SkipIntro);
        }
        if self.seekable && self.live.is_none() {
            controls.push(Control::Restart);
        }
        if self.behind(self.position()).is_some() {
            controls.push(Control::GoLive);
        }
        if self.course.next.is_some() {
            controls.push(Control::Next);
        }
        if self.has_others() {
            controls.push(self.dial_control());
        }
        for list in [List::Subtitles, List::Voices] {
            if self.tracks.has(list) {
                controls.push(Control::Tracks(list));
            }
        }
        if self.shrinks {
            controls.push(Control::Shrink);
        }
        controls
    }

    fn act_on_button(&mut self, control: Control, button: Button, now: Duration) -> Vec<Order> {
        self.closes = now + CONTROLS_SHOWN;
        match button {
            Button::Confirm => match control {
                Control::Tracks(list) => {
                    self.show_list(list, false, now);
                    Vec::new()
                }
                Control::SkipIntro => {
                    self.show_controls(now + CONTROLS_AFTER_CHANGE);
                    let mut orders = self.skip_intro();
                    orders.extend(self.play());
                    orders
                }
                Control::Restart => self.play_from(0.0, now),
                Control::Next => vec![Order::Next],
                Control::Shrink => vec![Order::Shrink],
                Control::GoLive => self.go_live(now),
                Control::Episodes | Control::Channels => {
                    self.closes = now + LEFT_OPEN;
                    self.view = View::Dial(self.current().unwrap_or_default());
                    Vec::new()
                }
                Control::Bar => self.toggle(now),
            },
            Button::Left | Button::Right => {
                let controls = self.controls();
                if let Some(place) = controls.iter().position(|it| *it == control) {
                    let next = if button == Button::Left {
                        place.saturating_sub(1)
                    } else {
                        (place + 1).min(controls.len() - 1)
                    };
                    self.view = View::Controls(controls[next]);
                }
                Vec::new()
            }
            Button::Down => {
                self.view = View::Controls(Control::Bar);
                Vec::new()
            }
            Button::Back => self.hide_controls(),
            _ => Vec::new(),
        }
    }

    fn show_list(&mut self, list: List, is_whole: bool, now: Duration) {
        let rows = self.tracks.rows(list, is_whole);
        self.closes = now + LEFT_OPEN;
        self.view = View::List(OpenList {
            list,
            row: rows
                .iter()
                .position(|row| self.tracks.is_current(list, *row))
                .unwrap_or_default(),
            is_whole,
        });
    }

    /// The film does not wait: it is heard and read while the viewer chooses.
    fn act_on_list(
        &mut self,
        open: OpenList,
        device: Device,
        button: Button,
        now: Duration,
    ) -> Vec<Order> {
        self.closes = now + LEFT_OPEN;
        match button {
            Button::Up | Button::Down => {
                self.move_row(button);
                self.buttons.repeat(device);
                Vec::new()
            }
            Button::Back => {
                self.leave_list(open, now);
                Vec::new()
            }
            Button::Confirm => match self.rows(open).get(open.row) {
                Some(Row::AllLanguages) => {
                    let before = self.rows(open);
                    let whole = OpenList {
                        is_whole: true,
                        ..open
                    };
                    let revealed = self
                        .rows(whole)
                        .iter()
                        .position(|row| !before.contains(row));
                    self.view = View::List(OpenList {
                        row: revealed.unwrap_or(open.row),
                        ..whole
                    });
                    Vec::new()
                }
                Some(Row::SecondSubtitles) => {
                    self.show_list(List::SecondSubtitles, open.is_whole, now);
                    Vec::new()
                }
                Some(row) => {
                    self.tracks.choose(open.list, *row);
                    self.close_list(open.list, now);
                    self.settle()
                }
                None => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    fn act_on_dial(
        &mut self,
        place: usize,
        device: Device,
        button: Button,
        now: Duration,
    ) -> Vec<Order> {
        self.closes = now + LEFT_OPEN;
        match button {
            Button::Left | Button::Right => {
                self.move_dial(button, 1);
                self.buttons.repeat(device);
                Vec::new()
            }
            Button::Confirm => {
                if Some(place) == self.current() {
                    self.hide_controls()
                } else {
                    vec![Order::Tune(place)]
                }
            }
            Button::Back => {
                self.view = View::Controls(self.dial_control());
                self.closes = now + CONTROLS_SHOWN;
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// Tells whether it moved.
    fn move_dial(&mut self, button: Button, by: usize) -> bool {
        let (View::Dial(from), Some(dial)) = (self.view, self.course.dial) else {
            return false;
        };
        let place = match button {
            Button::Left => from.saturating_sub(by),
            Button::Right => (from + by).min(dial.count.saturating_sub(1)),
            _ => return false,
        };
        self.view = View::Dial(place);
        place != from
    }

    /// Enough to go through them all in time.
    fn long_dial(&self) -> usize {
        let count = self.course.dial.map_or(0, |dial| dial.count);
        let repeats = Buttons::repeats_within(CROSSING) as usize;
        count.div_ceil(repeats).max(LONG_DIAL)
    }

    /// Goes back to where the list was opened.
    fn leave_list(&mut self, open: OpenList, now: Duration) {
        if open.list != List::SecondSubtitles {
            self.close_list(open.list, now);
            return;
        }
        self.show_list(List::Subtitles, open.is_whole, now);
        if let View::List(open) = self.view {
            let rows = self.rows(open);
            let row = rows.iter().position(|row| *row == Row::SecondSubtitles);
            self.view = View::List(OpenList {
                row: row.unwrap_or(open.row),
                ..open
            });
        }
    }

    fn close_list(&mut self, list: List, now: Duration) {
        let button = match list {
            List::Subtitles | List::SecondSubtitles => List::Subtitles,
            List::Voices => List::Voices,
        };
        self.view = View::Controls(Control::Tracks(button));
        self.closes = now + CONTROLS_SHOWN;
    }

    /// Tells whether it moved.
    fn move_row(&mut self, button: Button) -> bool {
        let View::List(open) = self.view else {
            return false;
        };
        let row = match button {
            Button::Up => open.row.saturating_sub(1),
            Button::Down => (open.row + 1).min(self.rows(open).len() - 1),
            _ => return false,
        };
        self.view = View::List(OpenList { row, ..open });
        row != open.row
    }

    /// Plays the tracks that are chosen.
    fn settle(&self) -> Vec<Order> {
        self.tracks
            .voice()
            .map(|voice| Order::Speak {
                voice: voice.id,
                clear: self.tracks.has_clear_voices(),
            })
            .into_iter()
            .chain([Order::Subtitles {
                shown: self.tracks.shown(),
                second: self.tracks.second(),
            }])
            .collect()
    }

    fn act_on_search(
        &mut self,
        search: Search,
        device: Device,
        button: Button,
        now: Duration,
    ) -> Vec<Order> {
        match button {
            Button::Left | Button::Right => {
                self.step(device, button, now);
                Vec::new()
            }
            Button::Confirm => match &self.live {
                Some(live) if !live.has(search.target) => self.go_live(now),
                // What was kept there may be gone since.
                Some(live) => self.play_from(search.target.max(live.start()), now),
                None => self.play_from(search.target, now),
            },
            Button::Back => {
                self.show_controls(now + CONTROLS_AFTER_CHANGE);
                self.resume(search)
            }
            Button::Up | Button::Down => {
                self.closes = now + LEFT_OPEN;
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn step(&mut self, device: Device, button: Button, now: Duration) {
        self.closes = now + LEFT_OPEN;
        self.move_target(button, STEP);
        self.buttons.repeat(device);
    }

    /// Moves the target to the next multiple of `step`, where a thumbnail is.
    /// Tells whether it moved.
    fn move_target(&mut self, button: Button, step: f64) -> bool {
        let View::Search(search) = self.view else {
            return false;
        };
        let from = search.target;
        self.aim(match button {
            Button::Left => ((from - SHORTEST_STEP) / step).floor() * step,
            Button::Right => ((from + SHORTEST_STEP) / step).ceil() * step,
            _ => return false,
        })
    }

    /// Moves the target as close to this as it can go. Tells whether it moved.
    fn aim(&mut self, target: f64) -> bool {
        let View::Search(search) = self.view else {
            return false;
        };
        let to = self.within(target, search.from);
        if let View::Search(search) = &mut self.view {
            search.target = to;
        }
        to != search.target
    }

    fn show_controls(&mut self, until: Duration) {
        self.view = View::Controls(Control::Bar);
        self.closes = until;
    }

    fn hide_controls(&mut self) -> Vec<Order> {
        self.view = View::Film;
        Vec::new()
    }

    fn resume(&mut self, search: Search) -> Vec<Order> {
        if search.was_paused {
            Vec::new()
        } else {
            self.play()
        }
    }

    fn play_from(&mut self, position: f64, now: Duration) -> Vec<Order> {
        self.show_controls(now + CONTROLS_AFTER_CHANGE);
        if position == self.position() {
            return self.play();
        }
        let mut orders = vec![self.send_to(position)];
        orders.extend(self.play());
        orders
    }

    /// Sends the film elsewhere, and marks the place that was being watched.
    fn send_to(&mut self, position: f64) -> Order {
        if self.anchor.is_none() || self.watched >= WATCHED {
            self.anchor = Some(self.position());
        }
        self.watched = 0.0;
        self.sent_to = Some(position);
        Order::Seek(position)
    }

    fn go_live(&mut self, now: Duration) -> Vec<Order> {
        let Some(live) = &self.live else {
            return Vec::new();
        };
        let Some(latest) = live.latest() else {
            return self.current().map(Order::Tune).into_iter().collect();
        };
        self.show_controls(now + CONTROLS_AFTER_CHANGE);
        self.anchor = None;
        self.sent_to = Some(latest);
        let mut orders = vec![Order::Seek(latest)];
        orders.extend(self.play());
        orders
    }

    fn toggle(&mut self, now: Duration) -> Vec<Order> {
        if self.paused {
            self.closes = now + CONTROLS_AFTER_PAUSE;
            self.play()
        } else {
            self.pause()
        }
    }

    fn play(&mut self) -> Vec<Order> {
        if !self.paused {
            return Vec::new();
        }
        self.paused = false;
        vec![Order::Play]
    }

    fn pause(&mut self) -> Vec<Order> {
        if self.paused {
            return Vec::new();
        }
        self.paused = true;
        vec![Order::Pause]
    }
}

/// A position or a length, in seconds, as a clock shows it.
pub fn clock(seconds: f64) -> String {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let seconds = seconds.max(0.0) as u64;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// The shortest step that crosses a film of this length in time.
fn long_step(length: f64) -> f64 {
    let steps = Buttons::repeats_within(CROSSING);
    LONG_STEPS
        .into_iter()
        .find(|step| length / step <= steps)
        .unwrap_or(LONG_STEPS[LONG_STEPS.len() - 1])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BUTTONS;
    use crate::language::Language;
    use crate::tracks::{Purpose, Track, Wishes};

    const FILM: f64 = 888.0;
    const PAD: Device = Device::Controller(0);
    const LONG_FILM: f64 = 3.0 * 3600.0;

    fn subtitled(shown: Option<i64>) -> Order {
        Order::Subtitles {
            shown,
            second: None,
        }
    }

    fn speak(voice: i64) -> Order {
        Order::Speak {
            voice,
            clear: false,
        }
    }

    fn at(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    /// A film watched up to `position`, with nothing shown over it, and a
    /// clock to press its buttons.
    struct Viewer {
        playback: Playback,
        now: u64,
    }

    impl Viewer {
        fn at(length: f64, position: f64) -> Self {
            let mut playback = Playback::default();
            playback.opened(
                position,
                true,
                vec![0.0, 103.0, 148.0, 349.0, 437.0],
                Tracks::default(),
                at(0),
            );
            playback.lasts(length);
            playback.arrived(at(0));
            playback.tick(at(4000));
            assert_eq!(playback.focus(), None);
            Self {
                playback,
                now: 4000,
            }
        }

        /// Presses and releases a button.
        fn press(&mut self, button: Button) -> Vec<Order> {
            let mut orders = self.playback.press(PAD, button, at(self.now));
            self.now += 100;
            orders.extend(self.playback.release(PAD, button, at(self.now)));
            self.now += 100;
            orders
        }

        fn touch(&mut self, touch: Touch) -> Vec<Order> {
            self.now += 100;
            self.playback.touch(touch, at(self.now))
        }

        /// Lets time pass, and the film play, for `seconds`.
        fn wait(&mut self, seconds: u64) -> Vec<Order> {
            let mut orders = Vec::new();
            for _ in 0..seconds * 10 {
                self.now += 100;
                if !self.playback.paused() {
                    self.playback.arrived(at(self.now));
                    self.playback.reached(self.playback.position() + 0.1);
                }
                orders.extend(self.playback.tick(at(self.now)));
            }
            orders
        }
    }

    #[test]
    fn the_first_direction_only_shows_the_controls() {
        for button in [Button::Left, Button::Right, Button::Up, Button::Down] {
            let mut viewer = Viewer::at(FILM, 252.3);
            assert_eq!(viewer.press(button), []);
            assert_eq!(viewer.playback.focus(), Some(Control::Bar));
            assert_eq!(viewer.wait(6), []);
            assert_eq!(viewer.playback.focus(), None);
            assert!(!viewer.playback.ticking());
        }
    }

    #[test]
    fn a_search_pauses_the_film_and_moves_from_thumbnail_to_thumbnail() {
        let mut viewer = Viewer::at(FILM, 252.3);
        viewer.press(Button::Right);
        assert_eq!(viewer.press(Button::Right), [Order::Pause]);
        assert_eq!(viewer.playback.target(), Some(260.0));
        assert_eq!(viewer.press(Button::Right), []);
        assert_eq!(viewer.playback.target(), Some(270.0));
        viewer.press(Button::Left);
        assert_eq!(viewer.playback.target(), Some(260.0));
        assert_eq!(viewer.playback.position(), 252.3);
    }

    #[test]
    fn a_finger_on_the_film_shows_the_controls_without_a_pause() {
        let mut viewer = Viewer::at(FILM, 300.0);
        assert_eq!(viewer.touch(Touch::Film(None)), []);
        assert_eq!(viewer.playback.focus(), Some(Control::Bar));
        assert_eq!(viewer.touch(Touch::Control(Control::Bar)), [Order::Pause]);
        assert_eq!(viewer.touch(Touch::Film(None)), []);
        assert_eq!(viewer.playback.focus(), None);
        // A button that is not there does nothing.
        assert_eq!(viewer.touch(Touch::Control(Control::Restart)), []);
        assert_eq!(viewer.touch(Touch::Decline), []);
        assert!(viewer.playback.paused());
    }

    #[test]
    fn the_small_window_has_a_button_where_the_system_has_one() {
        let shrink = Touch::Control(Control::Shrink);
        let mut viewer = Viewer::at(FILM, 300.0);
        viewer.touch(Touch::Film(None));
        assert_eq!(viewer.touch(shrink), []);
        viewer.playback.set_shrinks(true);
        assert_eq!(viewer.touch(shrink), [Order::Shrink]);
        assert!(!viewer.playback.paused());
        viewer.playback.reset();
        assert!(viewer.playback.shrinks());
    }

    #[test]
    fn a_finger_on_the_bar_plays_from_where_it_leaves() {
        let mut viewer = Viewer::at(FILM, 300.0);
        assert_eq!(viewer.touch(Touch::Seek(500.0)), []);
        viewer.touch(Touch::Film(None));
        assert_eq!(viewer.touch(Touch::Seek(500.0)), [Order::Pause]);
        assert_eq!(viewer.touch(Touch::Seek(2.0 * FILM)), []);
        assert_eq!(viewer.playback.target(), Some(FILM - END));
        assert!(viewer.playback.held());
        viewer.touch(Touch::Seek(123.4));
        let orders = [Order::Seek(123.4), Order::Play];
        assert_eq!(viewer.touch(Touch::SeekEnd), orders);
        // Held still, it lasts; taken by the system, it leaves the film as it
        // was, and once only.
        viewer.touch(Touch::Seek(500.0));
        assert_eq!(viewer.wait(30), []);
        assert_eq!(viewer.playback.target(), Some(500.0));
        assert_eq!(viewer.touch(Touch::SeekCancel), [Order::Play]);
        assert_eq!(viewer.playback.target(), None);
        assert_eq!(viewer.touch(Touch::SeekCancel), []);
        assert!(!viewer.playback.held());
        assert_eq!(viewer.touch(Touch::Back), [Order::Leave]);
    }

    #[test]
    fn two_taps_on_a_side_go_back_or_on_without_the_controls() {
        let (left, right) = (
            Touch::Film(Some(Side::Left)),
            Touch::Film(Some(Side::Right)),
        );
        let mut viewer = Viewer::at(FILM, 300.0);
        assert_eq!(viewer.touch(right), []);
        assert_eq!(viewer.playback.focus(), Some(Control::Bar));
        assert_eq!(viewer.touch(right), [Order::Seek(310.0)]);
        assert_eq!(viewer.playback.focus(), None);
        assert_eq!(viewer.touch(right), [Order::Seek(320.0)]);
        assert_eq!(viewer.playback.skipped(), Some(20));
        assert!(viewer.playback.ticking());
        viewer.wait(1);
        assert_eq!(viewer.playback.skipped(), None);
        assert_eq!(viewer.playback.focus(), None);

        // With the controls shown, they stay; the other side starts anew.
        viewer.touch(left);
        viewer.wait(1);
        viewer.touch(left);
        assert_eq!(viewer.playback.skipped(), None);
        viewer.wait(1);
        viewer.touch(Touch::Film(None));
        assert_eq!(viewer.playback.focus(), Some(Control::Bar));
        viewer.touch(left);
        assert!(matches!(viewer.touch(left)[..], [Order::Seek(_)]));
        assert_eq!(viewer.playback.focus(), Some(Control::Bar));
        assert_eq!(viewer.playback.skipped(), Some(-10));
        viewer.touch(right);
        assert_eq!(viewer.playback.skipped(), None);
    }

    #[test]
    fn taps_keep_the_place_and_count_only_what_was_gone() {
        let left = Touch::Film(Some(Side::Left));
        let mut viewer = Viewer::at(FILM, 25.0);
        viewer.touch(left);
        assert!(viewer.playback.awaits_tap());
        viewer.touch(left);
        assert!(!viewer.playback.awaits_tap());
        viewer.touch(left);
        assert_eq!(viewer.touch(left), [Order::Seek(0.0)]);
        assert_eq!(viewer.playback.skipped(), Some(-25));
        assert_eq!(viewer.touch(left), []);
        assert_eq!(viewer.playback.skipped(), Some(-25));
        assert_eq!(viewer.playback.mark(), Some(25.0));
    }

    #[test]
    fn a_finger_chooses_in_a_list_and_closes_it() {
        let (mut viewer, _) = translated();
        assert_eq!(viewer.playback.focus(), Some(Control::Bar));
        let subtitles = Touch::Control(Control::Tracks(List::Subtitles));
        viewer.touch(subtitles);
        assert!(viewer.playback.open_list().is_some());
        assert_eq!(viewer.touch(Touch::Row(1000)), []);
        viewer.wait(6);
        viewer.touch(Touch::Scroll);
        viewer.wait(6);
        assert!(viewer.playback.open_list().is_some());
        assert!(!viewer.touch(Touch::Row(0)).is_empty());
        assert!(viewer.playback.open_list().is_none());
        viewer.touch(subtitles);
        assert_eq!(viewer.touch(Touch::Film(None)), []);
        assert!(viewer.playback.open_list().is_none());
    }

    #[test]
    fn a_finger_answers_what_is_offered() {
        let mut viewer = episode(860.0, Next::Alone);
        viewer.wait(1);
        assert_eq!(viewer.touch(Touch::Decline), []);
        assert_eq!(viewer.playback.offer(), None);
        let mut viewer = episode(860.0, Next::Alone);
        viewer.wait(1);
        let next = Touch::Control(Control::Next);
        assert_eq!(viewer.touch(next), [Order::Next]);
    }

    #[test]
    fn a_film_that_its_server_stops_giving_goes_on_from_there() {
        let mut viewer = Viewer::at(FILM, 300.0);
        assert!(!viewer.playback.is_late());
        viewer.playback.starves(true);
        assert!(viewer.playback.is_late());
        assert_eq!(viewer.playback.misses(at(viewer.now)), Some(at(0)));
        assert!(viewer.playback.is_away());
        // What the viewer does meanwhile is not lost.
        viewer.press(Button::Right);
        viewer.press(Button::Right);
        viewer.press(Button::Confirm);
        assert_eq!(viewer.playback.position(), 310.0);
        viewer.press(Button::Confirm);
        assert!(viewer.playback.paused());
        let wait = viewer.playback.misses(at(viewer.now));
        assert_eq!(wait, Some(REOPENED_EVERY));
        assert_eq!(viewer.playback.reopened(), [subtitled(None)]);
        assert!(!viewer.playback.is_away() && viewer.playback.is_late());
        assert_eq!(viewer.press(Button::Confirm), [Order::Play]);
        viewer.wait(10);
        assert!(!viewer.playback.is_late());
        // It may go away again much later.
        let later = at(viewer.now) + 2 * MISSED_FOR;
        assert_eq!(viewer.playback.misses(later), Some(at(0)));
    }

    #[test]
    fn a_film_that_cannot_go_on_is_given_up() {
        let mut viewer = Viewer::at(FILM, 300.0);
        assert!(viewer.playback.misses(at(viewer.now)).is_some());
        assert_eq!(viewer.playback.misses(at(viewer.now) + MISSED_FOR), None);

        // Its file is cut short.
        let mut viewer = Viewer::at(FILM, 300.0);
        assert!(viewer.playback.misses(at(viewer.now)).is_some());
        viewer.playback.reopened();
        viewer.playback.arrived(at(viewer.now));
        viewer.playback.reached(300.1);
        assert_eq!(viewer.playback.misses(at(viewer.now)), None);

        assert_eq!(Playback::default().misses(at(0)), None);
    }

    #[test]
    fn a_step_is_never_too_short_to_see() {
        let mut viewer = Viewer::at(FILM, 250.8);
        viewer.press(Button::Left);
        viewer.press(Button::Left);
        assert_eq!(viewer.playback.target(), Some(240.0));
    }

    #[test]
    fn confirming_a_search_plays_from_there_even_if_the_film_was_paused() {
        let mut viewer = Viewer::at(FILM, 100.0);
        assert_eq!(viewer.press(Button::Confirm), [Order::Pause]);
        viewer.press(Button::Right);
        assert_eq!(
            viewer.press(Button::Confirm),
            [Order::Seek(110.0), Order::Play]
        );
        assert_eq!(viewer.playback.target(), None);
        assert!(!viewer.playback.paused());
    }

    #[test]
    fn a_search_cancelled_or_forgotten_leaves_the_film_as_it_was() {
        let mut viewer = Viewer::at(FILM, 252.3);
        viewer.press(Button::Right);
        viewer.press(Button::Right);
        assert_eq!(viewer.press(Button::Back), [Order::Play]);
        assert_eq!(viewer.playback.position(), 252.3);

        viewer.press(Button::Right);
        assert_eq!(viewer.wait(11), [Order::Play]);
        assert_eq!(viewer.playback.target(), None);

        let mut viewer = Viewer::at(FILM, 252.3);
        viewer.press(Button::Confirm);
        viewer.press(Button::Right);
        assert_eq!(viewer.wait(11), []);
        assert!(viewer.playback.paused());
        assert_eq!(viewer.playback.focus(), None);
        assert_eq!(viewer.playback.position(), 252.3);
    }

    #[test]
    fn back_hides_the_controls_then_leaves_the_film() {
        for (ups, control) in [(1, Control::Bar), (2, Control::Restart)] {
            let mut viewer = Viewer::at(FILM, 252.3);
            for _ in 0..ups {
                viewer.press(Button::Up);
            }
            assert_eq!(viewer.playback.focus(), Some(control));
            assert_eq!(viewer.press(Button::Back), []);
            assert_eq!(viewer.playback.focus(), None);
            assert_eq!(viewer.press(Button::Back), [Order::Leave]);
            assert_eq!(viewer.playback.place(), Some(252.3));
        }
    }

    fn track(id: i64, language: &str, channels: u32) -> Track {
        Track {
            id,
            language: Language::read(language),
            title: String::new(),
            purpose: Purpose::Everyone,
            is_forced: false,
            is_default: false,
            channels,
            is_drawn: false,
            file: None,
        }
    }

    /// An English film on a French console, whose lists are not empty.
    fn translated() -> (Viewer, Vec<Order>) {
        translated_at(100.0)
    }

    fn translated_at(position: f64) -> (Viewer, Vec<Order>) {
        let mut viewer = Viewer::at(FILM, position);
        let subtitles = ["fr", "en", "de", "es", "it"].into_iter().zip(1..);
        let tracks = Tracks::new(
            vec![track(1, "en", 6), track(2, "fr", 2)],
            subtitles.map(|(code, id)| track(id, code, 0)).collect(),
            Wishes {
                console: Language::read("fr"),
                original: Language::read("en"),
                ..Wishes::default()
            },
        );
        let now = at(viewer.now);
        let orders = viewer
            .playback
            .opened(position, true, Vec::new(), tracks, now);
        viewer.playback.arrived(at(viewer.now));
        (viewer, orders)
    }

    fn episode(position: f64, next: Next) -> Viewer {
        let mut viewer = Viewer::at(FILM, position);
        viewer.playback.follows(Course {
            intro: Some(60.0..150.0),
            credits: Some(800.0),
            next: Some(next),
            ..Course::default()
        });
        viewer
    }

    /// An episode at this place of its series.
    fn among(count: usize, current: usize) -> Course {
        Course {
            dial: Some(Dial { count, current }),
            ..Course::default()
        }
    }

    fn next(declines: bool, left: Option<u64>) -> Option<Offer> {
        Some(Offer::Next(NextOffer { declines, left }))
    }

    #[test]
    fn an_intro_is_skipped_with_one_press() {
        let mut viewer = episode(58.0, Next::Alone);
        assert_eq!(viewer.playback.offer(), None);
        viewer.wait(3);
        assert_eq!(viewer.playback.offer(), Some(Offer::SkipIntro));
        assert_eq!(viewer.press(Button::Confirm), [Order::Seek(150.0)]);
        assert_eq!(viewer.playback.offer(), None);
        assert_eq!(viewer.playback.focus(), None);

        // Any other button shows the controls, which have it too.
        let mut viewer = episode(100.0, Next::Alone);
        viewer.press(Button::Up);
        assert_eq!(viewer.playback.offer(), None);
        viewer.press(Button::Up);
        assert_eq!(viewer.playback.focus(), Some(Control::SkipIntro));
        assert_eq!(viewer.press(Button::Confirm), [Order::Seek(150.0)]);
        assert_eq!(viewer.playback.focus(), Some(Control::Bar));
    }

    #[test]
    fn the_button_of_an_intro_leaves_with_it() {
        let mut viewer = episode(148.0, Next::Alone);
        viewer.press(Button::Up);
        viewer.press(Button::Up);
        assert_eq!(viewer.playback.focus(), Some(Control::SkipIntro));
        viewer.wait(3);
        assert_eq!(viewer.playback.focus(), Some(Control::Bar));
    }

    #[test]
    fn the_next_episode_starts_by_itself_once_the_credits_do() {
        let mut viewer = episode(799.0, Next::Alone);
        assert!(!viewer.playback.is_watched());
        viewer.wait(2);
        assert!(viewer.playback.is_watched());
        assert_eq!(viewer.playback.offer(), next(false, Some(14)));
        assert_eq!(viewer.wait(13), []);
        assert_eq!(viewer.wait(2).first(), Some(&Order::Next));
    }

    #[test]
    fn the_viewer_can_watch_the_credits() {
        for buttons in [&[Button::Back][..], &[Button::Right, Button::Confirm]] {
            let mut viewer = episode(801.0, Next::Alone);
            viewer.wait(1);
            for button in buttons {
                assert_eq!(viewer.press(*button), []);
            }
            assert_eq!(viewer.playback.offer(), None);
            assert!(!viewer.playback.goes_on());
            assert_eq!(viewer.wait(20), []);
            assert_eq!(viewer.press(Button::Back), [Order::Leave]);
        }
        let mut viewer = episode(801.0, Next::Alone);
        viewer.wait(1);
        viewer.press(Button::Right);
        viewer.press(Button::Left);
        assert_eq!(viewer.press(Button::Confirm), [Order::Next]);
    }

    #[test]
    fn a_press_meant_for_the_film_does_not_leave_it() {
        let mut viewer = episode(799.95, Next::Alone);
        viewer.playback.arrived(at(viewer.now));
        viewer.playback.reached(800.0);
        assert_eq!(viewer.press(Button::Confirm), []);
        assert_eq!(viewer.press(Button::Back), []);
        viewer.wait(1);
        assert!(matches!(viewer.playback.offer(), Some(Offer::Next(_))));
        assert_eq!(viewer.press(Button::Confirm), [Order::Next]);
    }

    #[test]
    fn the_next_episode_waits_for_a_viewer_who_may_sleep() {
        let mut viewer = episode(801.0, Next::Attended);
        assert_eq!(viewer.wait(20), []);
        assert_eq!(viewer.playback.offer(), next(false, None));
        assert!(!viewer.playback.goes_on());
        assert_eq!(viewer.press(Button::Confirm), [Order::Next]);

        let mut viewer = episode(780.0, Next::Attended);
        viewer.press(Button::Up);
        assert_eq!(viewer.wait(40).first(), Some(&Order::Next));
    }

    #[test]
    fn the_next_episode_waits_when_the_viewer_wants_it_to() {
        let mut viewer = episode(780.0, Next::Chosen);
        viewer.press(Button::Up);
        assert_eq!(viewer.wait(60), []);
        assert_eq!(viewer.playback.offer(), next(false, None));
        assert!(!viewer.playback.goes_on());
        assert_eq!(viewer.press(Button::Confirm), [Order::Next]);
    }

    #[test]
    fn another_episode_is_chosen_in_their_row() {
        let mut viewer = Viewer::at(FILM, 300.0);
        assert!(!viewer.playback.controls().contains(&Control::Episodes));
        viewer.playback.follows(among(1, 0));
        assert!(!viewer.playback.controls().contains(&Control::Episodes));
        viewer.playback.follows(among(8, 7));
        assert!(!viewer.playback.controls().contains(&Control::Channels));

        for button in [Button::Up, Button::Up, Button::Right, Button::Right] {
            viewer.press(button);
        }
        assert_eq!(viewer.playback.focus(), Some(Control::Episodes));
        viewer.press(Button::Confirm);
        assert_eq!(viewer.playback.chosen(), Some(7));
        viewer.press(Button::Right);
        assert_eq!(viewer.playback.chosen(), Some(7), "it is the last one");
        viewer.press(Button::Left);
        assert_eq!(viewer.playback.current(), Some(7));
        let orders = viewer.press(Button::Confirm);
        assert_eq!(orders, [Order::Tune(6)]);
        assert!(orders[0].leaves());
    }

    #[test]
    fn without_known_credits_the_next_episode_is_offered_until_the_end() {
        let mut viewer = Viewer::at(FILM, FILM - 16.0);
        assert!(!viewer.playback.is_watched());
        viewer.playback.follows(Course {
            next: Some(Next::Alone),
            ..Course::default()
        });
        assert_eq!(viewer.playback.offer(), None);
        viewer.wait(2);
        assert!(matches!(viewer.playback.offer(), Some(Offer::Next(_))));
    }

    #[test]
    fn the_next_episode_is_never_promised_later_than_the_end() {
        let mut viewer = Viewer::at(FILM, FILM - 6.0);
        viewer.playback.follows(Course {
            next: Some(Next::Alone),
            ..Course::default()
        });
        viewer.wait(2);
        assert_eq!(viewer.playback.offer(), next(false, Some(4)));
    }

    #[test]
    fn a_film_plays_once_its_voices_and_subtitles_are_chosen() {
        let (_, orders) = translated();
        let expected = [speak(1), subtitled(Some(1)), Order::Play];
        assert_eq!(orders, expected);
    }

    #[test]
    fn the_buttons_above_the_bar_are_side_by_side() {
        let (mut viewer, _) = translated();
        let subtitles = Control::Tracks(List::Subtitles);
        let voices = Control::Tracks(List::Voices);
        for (button, control) in [
            (Button::Up, subtitles),
            (Button::Right, voices),
            (Button::Right, voices),
            (Button::Left, subtitles),
            (Button::Left, Control::Restart),
            (Button::Left, Control::Restart),
            (Button::Down, Control::Bar),
        ] {
            assert_eq!(viewer.press(button), []);
            assert_eq!(viewer.playback.focus(), Some(control));
        }
    }

    #[test]
    fn a_list_changes_nothing_before_it_is_confirmed() {
        let (mut viewer, _) = translated();
        viewer.press(Button::Up);
        viewer.press(Button::Right);
        viewer.press(Button::Confirm);
        assert_eq!(viewer.press(Button::Down), []);
        assert_eq!(viewer.press(Button::Right), []);
        assert_eq!(viewer.press(Button::Back), []);
        let voices = Control::Tracks(List::Voices);
        assert_eq!(viewer.playback.focus(), Some(voices));
        assert_eq!(
            viewer.playback.tracks().voice().map(|voice| voice.id),
            Some(1)
        );

        viewer.press(Button::Confirm);
        assert_eq!(viewer.wait(11), []);
        assert!(!viewer.playback.ticking());
        assert_eq!(
            viewer.playback.tracks().voice().map(|voice| voice.id),
            Some(1)
        );

        for button in [Button::Up, Button::Up, Button::Right, Button::Confirm] {
            viewer.press(button);
        }
        viewer.press(Button::Down);
        // French voices need no subtitles.
        let expected = [speak(2), subtitled(None)];
        assert_eq!(viewer.press(Button::Confirm), expected);
        assert_eq!(viewer.playback.focus(), Some(voices));
    }

    #[test]
    fn all_the_languages_come_after_those_of_the_viewer() {
        let (mut viewer, _) = translated();
        let row = |viewer: &Viewer| {
            let open = viewer.playback.open_list();
            open.map(|open| (open.row, viewer.playback.rows(open).len()))
        };
        viewer.press(Button::Up);
        viewer.press(Button::Confirm);
        assert_eq!(row(&viewer), Some((1, 5)));
        viewer.press(Button::Down);
        viewer.press(Button::Down);
        assert_eq!(row(&viewer), Some((3, 5)));
        assert_eq!(viewer.press(Button::Confirm), []);
        assert_eq!(row(&viewer), Some((3, 7)));
        viewer.press(Button::Down);
        let expected = [speak(1), subtitled(Some(4))];
        assert_eq!(viewer.press(Button::Confirm), expected);

        // German, now left out, comes before what is shown.
        viewer.press(Button::Confirm);
        assert_eq!(row(&viewer), Some((3, 6)));
        viewer.press(Button::Down);
        assert_eq!(viewer.press(Button::Confirm), []);
        assert_eq!(row(&viewer), Some((3, 7)));
    }

    #[test]
    fn a_second_language_is_chosen_from_the_first_list() {
        let (mut viewer, _) = translated();
        let open = |viewer: &Viewer| {
            viewer
                .playback
                .open_list()
                .map(|open| (open.list, open.row))
        };
        viewer.press(Button::Up);
        viewer.press(Button::Confirm);
        for _ in 0..4 {
            viewer.press(Button::Down);
        }
        assert_eq!(open(&viewer), Some((List::Subtitles, 4)));
        assert_eq!(viewer.press(Button::Confirm), []);
        assert_eq!(open(&viewer), Some((List::SecondSubtitles, 0)));

        // Back goes to the list it came from.
        assert_eq!(viewer.press(Button::Back), []);
        assert_eq!(open(&viewer), Some((List::Subtitles, 4)));
        viewer.press(Button::Confirm);
        viewer.press(Button::Down);
        let expected = [
            speak(1),
            Order::Subtitles {
                shown: Some(1),
                second: Some(2),
            },
        ];
        assert_eq!(viewer.press(Button::Confirm), expected);
        let subtitles = Control::Tracks(List::Subtitles);
        assert_eq!(viewer.playback.focus(), Some(subtitles));
    }

    #[test]
    fn the_voices_are_made_clear_after_their_languages() {
        let (mut viewer, _) = translated();
        for button in [Button::Up, Button::Right, Button::Confirm] {
            viewer.press(button);
        }
        viewer.press(Button::Down);
        viewer.press(Button::Down);
        let clear = [
            Order::Speak {
                voice: 1,
                clear: true,
            },
            subtitled(Some(1)),
        ];
        assert_eq!(viewer.press(Button::Confirm), clear);

        viewer.press(Button::Confirm);
        viewer.press(Button::Down);
        viewer.press(Button::Down);
        let plain = [speak(1), subtitled(Some(1))];
        assert_eq!(viewer.press(Button::Confirm), plain);
    }

    #[test]
    fn a_direction_held_down_goes_through_a_list() {
        let (mut viewer, _) = translated();
        viewer.press(Button::Up);
        viewer.press(Button::Confirm);
        viewer.playback.press(PAD, Button::Down, at(viewer.now));
        viewer.wait(2);
        assert_eq!(viewer.playback.open_list().map(|open| open.row), Some(4));
    }

    #[test]
    fn a_film_has_a_place_once_it_shows_a_picture() {
        let mut playback = Playback::default();
        assert_eq!(playback.place(), None);
        playback.opened(252.3, true, Vec::new(), Tracks::default(), at(0));
        assert_eq!(playback.place(), None);
        assert!(!playback.is_over());
        playback.arrived(at(0));
        assert_eq!(playback.place(), Some(252.3));
        playback.opened(0.0, false, Vec::new(), Tracks::default(), at(0));
        playback.arrived(at(0));
        assert_eq!(playback.place(), None);
    }

    #[test]
    fn the_place_is_due_as_the_film_goes_on() {
        let mut viewer = Viewer::at(FILM, 252.3);
        assert_eq!(viewer.playback.due_place(), None);
        viewer.playback.reached(262.2);
        assert_eq!(viewer.playback.due_place(), None);
        viewer.playback.reached(262.3);
        assert_eq!(viewer.playback.due_place(), Some(262.3));
        assert_eq!(viewer.playback.due_place(), None);
        viewer.playback.reached(100.0);
        assert_eq!(viewer.playback.due_place(), Some(100.0));
    }

    #[test]
    fn a_film_cut_short_is_not_over() {
        for (length, position, over) in [
            (FILM, 887.9, true),
            (FILM, 400.0, false),
            // It was replaced by a shorter one.
            (300.0, 400.0, true),
            // A film whose length is not known.
            (0.0, 400.0, true),
        ] {
            let viewer = Viewer::at(length, position);
            assert_eq!(viewer.playback.is_over(), over, "{position} of {length}");
        }
    }

    #[test]
    fn the_place_watched_before_a_jump_is_marked_until_the_film_is_settled() {
        let mut viewer = Viewer::at(FILM, 0.0);
        viewer.wait(200);
        let watched = viewer.playback.position();
        viewer.press(Button::Up);
        viewer.press(Button::Up);
        assert_eq!(viewer.press(Button::Confirm), [Order::Seek(0.0)]);
        assert_eq!(viewer.playback.mark(), Some(watched));
        viewer.wait(20);
        // A second jump soon after keeps the place that was watched.
        viewer.press(Button::Up);
        viewer.press(Button::Right);
        viewer.press(Button::Right);
        viewer.press(Button::Confirm);
        assert_eq!(viewer.playback.mark(), Some(watched));
        viewer.wait(290);
        assert_eq!(viewer.playback.mark(), Some(watched));
        viewer.wait(20);
        assert_eq!(viewer.playback.mark(), None);
    }

    #[test]
    fn a_position_from_before_the_seek_is_ignored() {
        let mut viewer = Viewer::at(FILM, 100.0);
        viewer.press(Button::Right);
        viewer.press(Button::Right);
        viewer.press(Button::Confirm);
        viewer.playback.reached(100.1);
        assert_eq!(viewer.playback.position(), 110.0);
        viewer.playback.arrived(at(viewer.now));
        viewer.playback.reached(110.1);
        assert_eq!(viewer.playback.position(), 110.1);
    }

    #[test]
    fn a_held_direction_crosses_any_film_in_time() {
        for length in [FILM, 2.0 * 3600.0, LONG_FILM] {
            let mut viewer = Viewer::at(length, 0.0);
            viewer.press(Button::Right);
            let start = viewer.now;
            viewer.playback.press(PAD, Button::Right, at(start));
            let crossed = (0..20_000).step_by(16).find(|time| {
                viewer.playback.tick(at(start + time));
                viewer.playback.target() == Some(length - END)
            });
            assert!(crossed.is_some_and(|time| time < 14_000), "{crossed:?}");
        }
    }

    #[test]
    fn a_direction_held_from_the_film_does_not_search() {
        let mut viewer = Viewer::at(FILM, 100.0);
        viewer.playback.press(PAD, Button::Right, at(viewer.now));
        assert_eq!(viewer.wait(20), []);
        assert_eq!(viewer.playback.target(), None);
        assert_eq!(viewer.playback.focus(), None);
    }

    #[test]
    fn a_direction_held_at_the_end_of_the_film_is_forgotten_too() {
        let mut viewer = Viewer::at(FILM, 885.0);
        viewer.press(Button::Confirm);
        viewer.playback.press(PAD, Button::Right, at(viewer.now));
        assert_eq!(viewer.playback.target(), Some(885.0));
        viewer.wait(11);
        assert_eq!(viewer.playback.target(), None);
        assert_eq!(viewer.playback.position(), 885.0);
    }

    #[test]
    fn the_keys_of_a_remote_act_whatever_has_the_focus() {
        let mut viewer = Viewer::at(FILM, 252.3);
        let now = at(viewer.now);
        let playback = &mut viewer.playback;
        assert_eq!(playback.command(Command::Play, now), []);
        assert_eq!(playback.focus(), None);
        let paused = playback.command(Command::PlayOrPause, now);
        assert_eq!(paused, [Order::Pause]);
        assert_eq!(playback.command(Command::Pause, now), []);
        assert_eq!(playback.focus(), Some(Control::Bar));
        let resumed = playback.command(Command::PlayOrPause, now);
        assert_eq!(resumed, [Order::Play]);

        assert_eq!(playback.command(Command::Forward, now), [Order::Pause]);
        assert_eq!(playback.target(), Some(260.0));
        assert_eq!(playback.command(Command::Forward, now), []);
        assert_eq!(playback.command(Command::Rewind, now), []);
        assert_eq!(playback.target(), Some(260.0));
        assert_eq!(
            playback.command(Command::Play, now),
            [Order::Seek(260.0), Order::Play]
        );
    }

    #[test]
    fn a_film_left_while_it_is_searched_waits_when_the_viewer_comes_back() {
        let mut viewer = Viewer::at(FILM, 252.3);
        let now = at(viewer.now);
        viewer.playback.command(Command::Forward, now);
        assert_eq!(viewer.playback.command(Command::Pause, now), []);
        assert_eq!(viewer.press(Button::Back), []);
        assert!(viewer.playback.paused());
    }

    #[test]
    fn a_film_that_cannot_be_searched_only_pauses_and_leaves() {
        for (seekable, length) in [(false, FILM), (true, 0.0)] {
            let mut playback = Playback::default();
            playback.lasts(length);
            playback.opened(100.0, seekable, Vec::new(), Tracks::default(), at(0));
            let mut viewer = Viewer { playback, now: 0 };
            assert_eq!(viewer.press(Button::Right), []);
            assert_eq!(viewer.playback.target(), None);
            assert_eq!(viewer.press(Button::Confirm), [Order::Pause]);
            assert_eq!(viewer.press(Button::Confirm), [Order::Play]);
            assert_eq!(viewer.press(Button::Back), []);
            assert_eq!(viewer.press(Button::Back), [Order::Leave]);
        }
    }

    #[test]
    fn a_length_found_too_short_never_sends_the_viewer_back() {
        let mut viewer = Viewer::at(FILM, 200.0);
        viewer.playback.lasts(1.2);
        viewer.press(Button::Right);
        viewer.press(Button::Right);
        assert_eq!(viewer.playback.target(), Some(200.0));
    }

    #[test]
    fn a_film_that_did_not_move_goes_on_from_where_it_was() {
        let mut viewer = Viewer::at(FILM, 100.0);
        viewer.press(Button::Right);
        viewer.press(Button::Right);
        viewer.press(Button::Confirm);
        viewer.playback.refused();
        assert_eq!(viewer.playback.position(), 100.0);
        viewer.playback.reached(100.1);
        assert_eq!(viewer.playback.position(), 100.1);
    }

    #[test]
    fn the_scene_changes_at_its_start() {
        let playback = Viewer::at(FILM, 0.0).playback;
        assert_eq!(playback.scene(0.0), Some(1));
        assert_eq!(playback.scene(102.9), Some(1));
        assert_eq!(playback.scene(103.0), Some(2));
        assert_eq!(playback.scene(FILM), Some(5));
        assert_eq!(Playback::default().scene(100.0), None);
    }

    #[test]
    fn the_controls_close_on_a_paused_film_and_confirm_resumes_it() {
        assert!(!Playback::default().is_playing());
        let mut viewer = Viewer::at(FILM, 0.0);
        assert!(viewer.playback.is_playing());
        assert_eq!(viewer.press(Button::Confirm), [Order::Pause]);
        viewer.wait(6);
        assert_eq!(viewer.playback.focus(), None);
        assert!(!viewer.playback.is_playing());
        assert_eq!(viewer.press(Button::Confirm), [Order::Play]);
        assert!(viewer.playback.is_playing());
        viewer.wait(2);
        assert_eq!(viewer.playback.focus(), None);
    }

    #[test]
    fn a_clock_shows_hours_only_when_there_are_some() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(307.9), "5:07");
        assert_eq!(clock(3725.0), "1:02:05");
    }

    #[test]
    fn before_the_film_is_open_only_back_answers() {
        let mut playback = Playback::default();
        for button in [Button::Confirm, Button::Right] {
            assert_eq!(playback.press(PAD, button, at(0)), []);
            assert_eq!(playback.release(PAD, button, at(10)), []);
        }
        assert_eq!(playback.press(PAD, Button::Back, at(20)), [Order::Leave]);
    }

    /// Watches a channel that keeps this many seconds, live.
    fn channel(kept: u64) -> Viewer {
        let mut playback = Playback::default();
        let dial = Dial {
            count: 40,
            current: 2,
        };
        playback.tuned(dial, Tracks::default(), at(0));
        playback.arrived(at(0));
        let mut viewer = Viewer { playback, now: 0 };
        for _ in 0..600 {
            viewer.wait(1);
            keep(&mut viewer, kept);
        }
        viewer
    }

    fn keep(viewer: &mut Viewer, seconds: u64) {
        let edge = (viewer.now / 1000) as f64;
        let kept = (edge - seconds as f64).max(0.0)..edge + 1.0;
        viewer.playback.keeps(kept, at(viewer.now));
    }

    #[test]
    fn a_channel_goes_back_as_far_as_it_is_kept() {
        let mut viewer = channel(300);
        assert_eq!(viewer.playback.place(), None);
        assert_eq!(viewer.playback.behind(viewer.playback.position()), None);
        viewer.press(Button::Up);
        viewer.press(Button::Left);
        assert_eq!(viewer.playback.target(), Some(590.0));
        for _ in 0..50 {
            viewer.press(Button::Left);
        }
        assert_eq!(viewer.playback.target(), Some(305.0));
        for _ in 0..4 {
            viewer.press(Button::Right);
        }
        assert_eq!(
            viewer.press(Button::Confirm),
            [Order::Seek(340.0), Order::Play]
        );
        viewer.wait(1);
        let behind = viewer.playback.behind(viewer.playback.position());
        assert!(
            behind.is_some_and(|behind| (260.0..280.0).contains(&behind)),
            "{behind:?}"
        );
    }

    #[test]
    fn a_channel_is_live_again_with_its_button_or_from_the_end_of_the_bar() {
        for from_bar in [true, false] {
            let mut viewer = channel(300);
            assert!(!viewer.playback.controls().contains(&Control::GoLive));
            viewer.press(Button::Confirm);
            for _ in 0..60 {
                viewer.wait(1);
                keep(&mut viewer, 300);
            }
            assert!(viewer.playback.paused());
            viewer.press(Button::Up);
            if from_bar {
                for _ in 0..10 {
                    viewer.press(Button::Right);
                }
            } else {
                viewer.press(Button::Up);
                viewer.press(Button::Left);
                assert_eq!(viewer.playback.focus(), Some(Control::GoLive));
            }
            let orders = viewer.press(Button::Confirm);
            assert!(matches!(orders[..], [Order::Seek(place), Order::Play] if place > 655.0));
            viewer.wait(1);
            assert_eq!(viewer.playback.behind(viewer.playback.position()), None);
        }
    }

    #[test]
    fn a_channel_paused_for_longer_than_it_is_kept_is_joined_again() {
        let mut viewer = channel(300);
        viewer.press(Button::Confirm);
        viewer.wait(900);
        viewer.press(Button::Up);
        viewer.press(Button::Up);
        viewer.press(Button::Left);
        assert_eq!(viewer.playback.focus(), Some(Control::GoLive));
        assert_eq!(viewer.press(Button::Confirm), [Order::Tune(2)]);
    }

    #[test]
    fn another_channel_is_chosen_in_their_row() {
        let mut viewer = channel(300);
        viewer.press(Button::Up);
        viewer.press(Button::Up);
        assert_eq!(viewer.playback.focus(), Some(Control::Channels));
        viewer.press(Button::Confirm);
        assert_eq!(viewer.playback.chosen(), Some(2));
        assert_eq!(viewer.press(Button::Right), []);
        viewer.press(Button::Back);
        assert_eq!(viewer.playback.focus(), Some(Control::Channels));

        viewer.press(Button::Confirm);
        assert_eq!(viewer.press(Button::Confirm), [], "it already plays");
        assert_eq!(viewer.playback.chosen(), None);

        viewer.press(Button::Up);
        viewer.press(Button::Up);
        viewer.press(Button::Confirm);
        viewer.press(Button::Left);
        assert_eq!(viewer.press(Button::Confirm), [Order::Tune(1)]);

        viewer.playback.press(PAD, Button::Right, at(viewer.now));
        viewer.wait(9);
        assert_eq!(viewer.playback.chosen(), Some(39));
        viewer.playback.release(PAD, Button::Right, at(viewer.now));
        assert_eq!(viewer.wait(11), []);
        assert_eq!(viewer.playback.chosen(), None, "left open");
    }

    #[test]
    fn a_channel_never_goes_back_to_what_is_gone() {
        let mut viewer = channel(300);
        viewer.press(Button::Up);
        for _ in 0..50 {
            viewer.press(Button::Left);
        }
        assert_eq!(viewer.playback.target(), Some(305.0));
        viewer.playback.keeps(320.0..611.0, at(viewer.now));
        let orders = viewer.press(Button::Confirm);
        assert_eq!(orders, [Order::Seek(325.0), Order::Play]);
    }

    #[test]
    fn a_channel_that_stops_is_joined_again_only_behind_live() {
        let mut viewer = channel(300);
        assert_eq!(viewer.playback.rejoin(), None);
        viewer.press(Button::Confirm);
        viewer.wait(60);
        assert_eq!(viewer.playback.rejoin(), Some(Order::Tune(2)));
        assert_eq!(Viewer::at(FILM, 300.0).playback.rejoin(), None);
    }

    #[test]
    fn a_held_direction_crosses_any_number_of_channels() {
        let mut playback = Playback::default();
        let dial = Dial {
            count: 800,
            current: 0,
        };
        playback.tuned(dial, Tracks::default(), at(0));
        playback.arrived(at(0));
        let mut viewer = Viewer { playback, now: 0 };
        for button in [Button::Up, Button::Up, Button::Confirm] {
            viewer.press(button);
        }
        viewer.playback.press(PAD, Button::Right, at(viewer.now));
        viewer.wait(16);
        assert_eq!(viewer.playback.chosen(), Some(799));
    }

    /// Numbers that look random and are the same in every run.
    struct Dice(u64);

    impl Dice {
        fn roll(&mut self, sides: u64) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) % sides
        }

        fn button(&mut self) -> Button {
            BUTTONS[self.roll(BUTTONS.len() as u64) as usize]
        }
    }

    /// What a viewer may leave alone with the controller, in turn: a film, one
    /// with lists, an episode, and a channel that they have paused.
    fn left_alone(round: u64) -> Viewer {
        match round % 4 {
            0 => return Viewer::at(FILM, 300.0),
            1 => return translated_at(300.0).0,
            2 => {
                let mut viewer = Viewer::at(FILM, 300.0);
                viewer.playback.follows(among(8, 3));
                return viewer;
            }
            _ => {}
        }
        let mut behind = channel(300);
        behind.press(Button::Confirm);
        behind.wait(60);
        behind.press(Button::Confirm);
        behind.wait(6);
        assert_eq!(behind.playback.focus(), None);
        behind
    }

    /// Whether the viewer has left, after presses that must not have moved the
    /// film.
    fn has_left(orders: &[Order]) -> bool {
        assert!(
            !orders
                .iter()
                .any(|order| matches!(order, Order::Seek(_) | Order::Tune(_))),
            "{orders:?}"
        );
        orders.contains(&Order::Leave)
    }

    #[test]
    fn presses_far_apart_never_lose_the_place() {
        let mut dice = Dice(1);
        for round in 0..5000 {
            let mut viewer = left_alone(round);
            for _ in 0..4 {
                let button = dice.button();
                let mut orders = viewer.playback.press(PAD, button, at(viewer.now));
                viewer.now += 50 + dice.roll(20_000);
                orders.extend(viewer.playback.release(PAD, button, at(viewer.now)));
                if has_left(&orders) {
                    break;
                }
                assert!(!has_left(&viewer.wait(11)), "left without a press");
                assert_eq!(viewer.playback.target(), None);
            }
            assert!(viewer.playback.position() >= 300.0);
        }
    }

    #[test]
    fn a_controller_someone_sits_on_never_loses_the_place() {
        let mut dice = Dice(2);
        for round in 0..500 {
            let mut viewer = left_alone(round);
            let place = viewer.playback.position();
            let stuck = dice.button();
            let mut orders = viewer.playback.press(PAD, stuck, at(viewer.now));
            for _ in 0..40 {
                if has_left(&orders) {
                    break;
                }
                viewer.now += 160 + dice.roll(1000);
                let button = dice.button();
                if button == stuck {
                    continue;
                }
                orders.extend(viewer.playback.press(PAD, button, at(viewer.now)));
                viewer.now += 30 + dice.roll(1000);
                orders.extend(viewer.playback.release(PAD, button, at(viewer.now)));
                orders.extend(viewer.playback.tick(at(viewer.now)));
            }
            assert_eq!(viewer.playback.position(), place, "{stuck:?} stuck");
        }
    }
}
