//! What the window shows of the playback, and what it asks of it.

use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QList, QString};
use tracing::error;

use crate::bridge::player::ffi::{Button as ViewButton, Control as ViewControl, Player};
use crate::buttons::{Button, Device};
use crate::controller::Change;
use crate::film::{Film, Report};
use crate::icons;
use crate::playback::{self, Control, Order, Playback};
use crate::source::Source;
use crate::thumbnails::{self, Thumbnails};

/// Stands for a position that there is none of.
const NOWHERE: f64 = -1.0;

/// Where the view finds the thumbnails, which each film has its own of.
pub type Shelf = Arc<Mutex<Arc<Thumbnails>>>;

pub struct PlayerRust {
    film: Film,
    source: Option<Source>,
    /// Whether films can be drawn; `None` until the window has tried.
    drawable: Option<bool>,
    /// Those of the film that plays.
    thumbnails: Shelf,
    playback: Playback,
    title: QString,
    /// The film has a picture.
    visible: bool,
    failed: bool,
    started: Instant,
}

impl PlayerRust {
    pub fn new(film: Film) -> Self {
        Self {
            film,
            source: None,
            drawable: None,
            thumbnails: Shelf::default(),
            playback: Playback::default(),
            title: QString::default(),
            visible: false,
            failed: false,
            started: Instant::now(),
        }
    }

    pub fn film(&self) -> &Film {
        &self.film
    }

    pub fn shelf(&self) -> &Shelf {
        &self.thumbnails
    }

    fn thumbnails(&self) -> Arc<Thumbnails> {
        Arc::clone(
            &self
                .thumbnails
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        )
    }

    /// Nothing plays any more.
    fn close(&mut self) {
        self.source = None;
        self.playback = Playback::default();
        self.title = QString::default();
        self.visible = false;
        self.failed = false;
        *self
            .thumbnails
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Arc::default();
    }

    fn keep(&mut self, place: Option<f64>) {
        if let (Some(source), Some(place)) = (&mut self.source, place) {
            source.memory.keep(place);
        }
    }

    fn now(&self) -> Duration {
        self.started.elapsed()
    }
}

impl Player {
    pub fn title(&self) -> QString {
        self.rust().title.clone()
    }

    pub fn failed(&self) -> bool {
        self.rust().failed
    }

    pub fn visible(&self) -> bool {
        self.rust().visible
    }

    pub fn length(&self) -> f64 {
        self.rust().playback.length()
    }

    pub fn position(&self) -> f64 {
        self.rust().playback.position()
    }

    pub fn target(&self) -> f64 {
        self.rust().playback.target().unwrap_or(NOWHERE)
    }

    pub fn mark(&self) -> f64 {
        self.rust().playback.mark().unwrap_or(NOWHERE)
    }

    pub fn seekable(&self) -> bool {
        self.rust().playback.seekable()
    }

    pub fn paused(&self) -> bool {
        self.rust().playback.paused()
    }

    pub fn ticking(&self) -> bool {
        self.rust().playback.ticking()
    }

    pub fn focus(&self) -> ViewControl {
        match self.rust().playback.focus() {
            None => ViewControl::NoControl,
            Some(Control::Bar) => ViewControl::Bar,
            Some(Control::Restart) => ViewControl::Restart,
        }
    }

    pub fn scenes(&self) -> QList<f64> {
        self.rust().playback.scenes().iter().copied().collect()
    }

    pub fn thumbnail_count(&self) -> i32 {
        i32::try_from(self.rust().thumbnails().count()).unwrap_or(i32::MAX)
    }

    pub fn thumbnail_at(&self, position: f64) -> i32 {
        i32::try_from(thumbnails::index_at(position)).unwrap_or(i32::MAX)
    }

    pub fn has_thumbnail(&self, index: i32) -> bool {
        usize::try_from(index).is_ok_and(|index| self.rust().thumbnails().get(index).is_some())
    }

    pub fn scene_at(&self, position: f64) -> i32 {
        self.rust()
            .playback
            .scene(position)
            .and_then(|scene| i32::try_from(scene).ok())
            .unwrap_or_default()
    }

    pub fn clock(&self, seconds: f64) -> QString {
        playback::clock(seconds).into()
    }

    pub fn icon(&self, name: &QString) -> QString {
        icons::path(&name.to_string()).into()
    }

    /// Follows the films, from the start on.
    pub fn follow_films(mut self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        let followed = self.as_mut().rust_mut().film.follow(move |report| {
            // Nothing is left to follow once the window has closed.
            let _ = thread.queue(move |player| player.follow(report));
        });
        if let Err(error) = followed {
            error!(%error, "no film can be played");
            self.set_drawable(false);
        }
    }

    /// Plays this from now on, once it can be drawn.
    pub fn play(mut self: Pin<&mut Self>, source: Source) {
        let mut state = self.as_mut().rust_mut();
        state.close();
        state.source = Some(source);
        self.as_mut().changed();
        self.open();
    }

    pub fn set_drawable(mut self: Pin<&mut Self>, drawable: bool) {
        self.as_mut().rust_mut().drawable = Some(drawable);
        self.open();
    }

    fn open(self: Pin<&mut Self>) {
        let state = self.rust();
        let (Some(source), Some(drawable)) = (&state.source, state.drawable) else {
            return;
        };
        if !drawable {
            self.fail();
            return;
        }
        if let Err(error) = state.film.open(&source.location, source.start) {
            error!(%error, "cannot open the film");
            self.fail();
        }
    }

    fn fail(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        let place = state.playback.place();
        state.keep(place);
        state.playback = Playback::default();
        state.visible = false;
        state.failed = true;
        if let Err(error) = state.film.obey(Order::Leave) {
            error!(%error, "the film did not stop");
        }
        self.changed();
    }

    pub fn press(self: Pin<&mut Self>, button: ViewButton) {
        if let Some(button) = button.meaning() {
            self.handle(Device::Keyboard, Change::Pressed(button));
        }
    }

    pub fn release(self: Pin<&mut Self>, button: ViewButton) {
        if let Some(button) = button.meaning() {
            self.handle(Device::Keyboard, Change::Released(button));
        }
    }

    pub fn handle(mut self: Pin<&mut Self>, device: Device, change: Change) {
        let now = self.rust().now();
        let playback = &mut self.as_mut().rust_mut().playback;
        let orders = match change {
            Change::Pressed(button) => playback.press(device, button, now),
            Change::Released(button) => playback.release(device, button, now),
        };
        self.obey(orders);
    }

    pub fn tick(mut self: Pin<&mut Self>) {
        let now = self.rust().now();
        let before = (self.target(), self.focus());
        let orders = self.as_mut().rust_mut().playback.tick(now);
        if !orders.is_empty() || before != (self.target(), self.focus()) {
            self.obey(orders);
        }
    }

    fn obey(mut self: Pin<&mut Self>, orders: Vec<Order>) {
        for order in orders {
            if order == Order::Leave {
                let place = self.rust().playback.place();
                self.as_mut().rust_mut().keep(place);
            }
            if let Err(error) = self.rust().film.obey(order) {
                error!(?order, %error, "the film did not obey");
                if matches!(order, Order::Seek(_)) {
                    self.as_mut().rust_mut().playback.refused();
                }
            }
            if order == Order::Leave {
                self.as_mut().rust_mut().close();
                self.as_mut().left();
            }
        }
        let state = self.rust();
        let playback = &state.playback;
        state
            .thumbnails()
            .want(playback.target().unwrap_or(playback.position()));
        self.as_mut().position_changed();
        self.changed();
    }

    fn make_thumbnails(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        let state = self.rust();
        let Some(file) = state.source.as_ref().and_then(|source| source.file.clone()) else {
            return;
        };
        let length = state.playback.length();
        let made = state.thumbnails().make(file, length, move |index| {
            let index = i32::try_from(index).unwrap_or(i32::MAX);
            // Nothing shows it once the window has closed.
            let _ = thread.queue(move |player| player.thumbnail_made(index));
        });
        if let Err(error) = made {
            error!(%error, "the seek bar has no thumbnails");
        }
    }

    fn follow(mut self: Pin<&mut Self>, report: Report) {
        // The film was left while the report was on its way.
        if self.rust().source.is_none() {
            return;
        }
        let now = self.rust().now();
        match report {
            Report::Opened(film) => {
                let mut state = self.as_mut().rust_mut();
                let Some(source) = &state.source else {
                    return;
                };
                let (start, title) = (source.start, source.title.clone());
                state.title = title.unwrap_or(film.title).into();
                state
                    .playback
                    .opened(start, film.seekable, film.scenes, now);
                self.changed();
            }
            Report::Lasts(length) => {
                self.as_mut().rust_mut().playback.lasts(length);
                self.as_mut().make_thumbnails();
                self.changed();
            }
            Report::Reached(position) => {
                let before = self.mark();
                let mut state = self.as_mut().rust_mut();
                state.playback.reached(position);
                let place = state.playback.due_place();
                state.keep(place);
                self.as_mut().position_changed();
                if self.mark() != before {
                    self.changed();
                }
            }
            Report::Arrived => {
                let mut state = self.as_mut().rust_mut();
                state.playback.arrived();
                state.visible = true;
                self.as_mut().position_changed();
                self.changed();
            }
            Report::Ended => {
                if self.rust().playback.is_over() {
                    let mut state = self.as_mut().rust_mut();
                    let length = state.playback.length();
                    if let Some(source) = &mut state.source {
                        source.memory.finish(length);
                    }
                    state.close();
                    self.as_mut().changed();
                    self.left();
                } else {
                    self.fail();
                }
            }
            Report::Failed => self.fail(),
        }
    }
}

impl ViewButton {
    /// The button of a controller that a key stands for.
    pub fn meaning(self) -> Option<Button> {
        match self {
            Self::Up => Some(Button::Up),
            Self::Down => Some(Button::Down),
            Self::Left => Some(Button::Left),
            Self::Right => Some(Button::Right),
            Self::Confirm => Some(Button::Confirm),
            Self::Back => Some(Button::Back),
            _ => None,
        }
    }
}
