//! What the window shows of the playback, and what it asks of it.

use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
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
use crate::thumbnails::{self, Thumbnails};

/// Stands for a position that there is none of.
const NOWHERE: f64 = -1.0;

pub struct PlayerRust {
    path: PathBuf,
    film: Film,
    thumbnails: Arc<Thumbnails>,
    playback: Playback,
    title: QString,
    failed: bool,
    started: Instant,
}

impl PlayerRust {
    /// Plays the film at `path`, once it is opened.
    pub fn new(path: PathBuf, film: Film) -> Self {
        Self {
            path,
            film,
            thumbnails: Arc::default(),
            playback: Playback::default(),
            title: QString::default(),
            failed: false,
            started: Instant::now(),
        }
    }

    pub fn film(&self) -> &Film {
        &self.film
    }

    pub fn thumbnails(&self) -> &Arc<Thumbnails> {
        &self.thumbnails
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
        match self.rust().playback.length() {
            length if length > 0.0 => i32::try_from(thumbnails::count(length)).unwrap_or(i32::MAX),
            _ => 0,
        }
    }

    pub fn thumbnail_at(&self, position: f64) -> i32 {
        i32::try_from(thumbnails::index_at(position)).unwrap_or(i32::MAX)
    }

    pub fn has_thumbnail(&self, index: i32) -> bool {
        usize::try_from(index).is_ok_and(|index| self.rust().thumbnails.get(index).is_some())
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

    /// Opens the film, once there is a surface to draw it on.
    pub fn open(mut self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        let path = self.rust().path.clone();
        let opened = self.as_mut().rust_mut().film.open(&path, move |report| {
            // Nothing is left to follow once the window has closed.
            let _ = thread.queue(move |player| player.follow(report));
        });
        if let Err(error) = opened {
            error!(%error, "cannot open the film");
            self.fail();
        }
    }

    pub fn fail(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        state.playback = Playback::default();
        state.failed = true;
        if let Err(error) = state.film.obey(Order::Leave) {
            error!(%error, "the film did not stop");
        }
        self.changed();
    }

    pub fn press(self: Pin<&mut Self>, button: ViewButton) {
        if let Some(button) = pressed(button) {
            self.handle(Device::Keyboard, Change::Pressed(button));
        }
    }

    pub fn release(self: Pin<&mut Self>, button: ViewButton) {
        if let Some(button) = pressed(button) {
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
            if let Err(error) = self.rust().film.obey(order) {
                error!(?order, %error, "the film did not obey");
                if matches!(order, Order::Seek(_)) {
                    self.as_mut().rust_mut().playback.refused();
                }
            }
            if order == Order::Leave {
                self.as_mut().left();
            }
        }
        let state = self.rust();
        let playback = &state.playback;
        state
            .thumbnails
            .want(playback.target().unwrap_or(playback.position()));
        self.as_mut().position_changed();
        self.changed();
    }

    fn make_thumbnails(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        let state = self.rust();
        let made =
            state
                .thumbnails
                .make(state.path.clone(), state.playback.length(), move |index| {
                    let index = i32::try_from(index).unwrap_or(i32::MAX);
                    // Nothing shows it once the window has closed.
                    let _ = thread.queue(move |player| player.thumbnail_made(index));
                });
        if let Err(error) = made {
            error!(%error, "the seek bar has no thumbnails");
        }
    }

    fn follow(mut self: Pin<&mut Self>, report: Report) {
        let now = self.rust().now();
        match report {
            Report::Opened(film) => {
                let mut state = self.as_mut().rust_mut();
                state.title = film.title.into();
                state.playback.opened(film.seekable, film.scenes, now);
                self.changed();
            }
            Report::Lasts(length) => {
                self.as_mut().rust_mut().playback.lasts(length);
                self.as_mut().make_thumbnails();
                self.changed();
            }
            Report::Reached(position) => {
                let before = self.mark();
                self.as_mut().rust_mut().playback.reached(position);
                self.as_mut().position_changed();
                if self.mark() != before {
                    self.changed();
                }
            }
            Report::Arrived => {
                self.as_mut().rust_mut().playback.arrived();
                self.position_changed();
            }
            Report::Ended => self.left(),
            Report::Failed => self.fail(),
        }
    }
}

fn pressed(button: ViewButton) -> Option<Button> {
    match button {
        ViewButton::Up => Some(Button::Up),
        ViewButton::Down => Some(Button::Down),
        ViewButton::Left => Some(Button::Left),
        ViewButton::Right => Some(Button::Right),
        ViewButton::Confirm => Some(Button::Confirm),
        ViewButton::Back => Some(Button::Back),
        _ => None,
    }
}
