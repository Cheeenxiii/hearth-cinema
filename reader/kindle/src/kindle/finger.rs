//! The finger on the screen, which the system does not see meanwhile.

use std::collections::HashMap;
use std::io;
use std::os::fd::AsFd;
use std::sync::Arc;
use std::thread;

use evdev::{AbsoluteAxisCode, Device, EventSummary, KeyCode, SynchronizationCode};
use hearth_ink::touch::{Phase, Touch};
use tracing::error;

use crate::device::{Event, Tell};

/// The largest value of an axis of the panel, and that of the screen.
#[derive(Debug, Clone, Copy)]
struct Axis {
    panel: i32,
    screen: i32,
}

impl Axis {
    fn on_screen(self, value: i32) -> i32 {
        let value = i64::from(value) * i64::from(self.screen) / i64::from(self.panel.max(1));
        i32::try_from(value).map_or(0, |value| value.clamp(0, self.screen))
    }
}

/// The panel numbers the fingers: the first that is put is the one that counts.
#[derive(Debug, Default)]
struct Fingers {
    /// The one that the events are about.
    current: i32,
    followed: Option<i32>,
    /// Where each was last, as only what changes is told.
    places: HashMap<i32, (i32, i32)>,
    /// What happened at once, by which finger: one may leave as another comes.
    changes: Vec<(Phase, i32)>,
}

impl Fingers {
    /// `id` is negative once the finger is gone.
    fn track(&mut self, id: i32) {
        if id >= 0 && self.followed.is_none() {
            self.followed = Some(self.current);
            self.changes.push((Phase::Down, self.current));
        } else if id < 0 && self.followed == Some(self.current) {
            self.lift();
        }
    }

    /// No finger is left. Some panels tell nothing else when one goes.
    fn lift(&mut self) {
        if let Some(finger) = self.followed.take() {
            self.changes.push((Phase::Up, finger));
        }
    }

    fn go_to(&mut self, change: impl FnOnce(&mut (i32, i32))) {
        change(self.places.entry(self.current).or_default());
        let is_told = self
            .changes
            .iter()
            .any(|(_, finger)| *finger == self.current);
        if self.followed == Some(self.current) && !is_told {
            self.changes.push((Phase::Move, self.current));
        }
    }

    fn go(&mut self, code: AbsoluteAxisCode, value: i32) {
        match code {
            AbsoluteAxisCode::ABS_MT_SLOT => self.current = value,
            AbsoluteAxisCode::ABS_MT_TRACKING_ID => self.track(value),
            AbsoluteAxisCode::ABS_MT_POSITION_X => self.go_to(|place| place.0 = value),
            AbsoluteAxisCode::ABS_MT_POSITION_Y => self.go_to(|place| place.1 = value),
            _ => {}
        }
    }

    /// What happened since the last time, where the panel has it.
    fn report(&mut self) -> Vec<Touch> {
        let changes = std::mem::take(&mut self.changes).into_iter();
        let touches = changes.map(|(phase, finger)| {
            let (x, y) = self.places.get(&finger).copied().unwrap_or_default();
            Touch { phase, x, y }
        });
        touches.collect()
    }
}

/// Keeps what the finger does from the system.
pub struct Grip(Device);

impl Grip {
    pub fn take(&mut self) -> io::Result<()> {
        self.0.grab()
    }

    pub fn release(&mut self) -> io::Result<()> {
        self.0.ungrab()
    }
}

fn largest(panel: &Device, axis: AbsoluteAxisCode) -> io::Result<i32> {
    let mut axes = panel.get_absinfo()?;
    axes.find(|(code, _)| *code == axis)
        .map(|(_, about)| about.maximum())
        .ok_or_else(|| io::ErrorKind::Unsupported.into())
}

/// Tells what the finger does, on a thread of its own, and only to the application
/// until the grip is released.
pub fn follow((width, height): (u16, u16), tell: Tell) -> io::Result<Grip> {
    let is_panel = |device: &Device| {
        let axes = device.supported_absolute_axes();
        axes.is_some_and(|axes| axes.contains(AbsoluteAxisCode::ABS_MT_POSITION_X))
    };
    let mut panel = evdev::enumerate()
        .map(|(_, device)| device)
        .find(is_panel)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the screen feels no finger"))?;
    let axis = |code, size: u16| -> io::Result<Axis> {
        Ok(Axis {
            panel: largest(&panel, code)?,
            screen: i32::from(size) - 1,
        })
    };
    let across = axis(AbsoluteAxisCode::ABS_MT_POSITION_X, width)?;
    let down = axis(AbsoluteAxisCode::ABS_MT_POSITION_Y, height)?;
    // The same opening of the panel, which the thread below waits on.
    let mut grip = Grip(Device::from_fd(panel.as_fd().try_clone_to_owned()?)?);
    grip.take()?;
    let mut fingers = Fingers::default();
    let hear = Arc::clone(&tell);
    let mut follow = move || -> io::Result<()> {
        loop {
            for event in panel.fetch_events()? {
                match event.destructure() {
                    EventSummary::AbsoluteAxis(_, code, value) => fingers.go(code, value),
                    EventSummary::Key(_, KeyCode::BTN_TOUCH, 0) => fingers.lift(),
                    EventSummary::Synchronization(_, SynchronizationCode::SYN_REPORT, _) => {
                        for touch in fingers.report() {
                            hear(Event::Touch(Touch {
                                x: across.on_screen(touch.x),
                                y: down.on_screen(touch.y),
                                ..touch
                            }));
                        }
                    }
                    _ => {}
                }
            }
        }
    };
    thread::Builder::new()
        .name("finger".to_owned())
        .spawn(move || {
            if let Err(error) = follow() {
                error!(%error, "the finger is not followed any more");
                // The reader could not even leave.
                tell(Event::Quit);
            }
        })?;
    Ok(grip)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLOT: AbsoluteAxisCode = AbsoluteAxisCode::ABS_MT_SLOT;
    const ID: AbsoluteAxisCode = AbsoluteAxisCode::ABS_MT_TRACKING_ID;
    const X: AbsoluteAxisCode = AbsoluteAxisCode::ABS_MT_POSITION_X;
    const Y: AbsoluteAxisCode = AbsoluteAxisCode::ABS_MT_POSITION_Y;

    /// What is told of all this, which happened at once.
    fn at_once(fingers: &mut Fingers, events: &[(AbsoluteAxisCode, i32)]) -> Vec<Touch> {
        for &(code, value) in events {
            fingers.go(code, value);
        }
        fingers.report()
    }

    const fn touch(phase: Phase, x: i32, y: i32) -> Touch {
        Touch { phase, x, y }
    }

    #[test]
    fn the_first_finger_is_followed_and_not_the_second() {
        let mut fingers = Fingers::default();
        let told = at_once(&mut fingers, &[(ID, 7), (X, 30), (Y, 40)]);
        assert_eq!(told, [touch(Phase::Down, 30, 40)]);
        let told = at_once(&mut fingers, &[(SLOT, 1), (ID, 8), (X, 500), (Y, 600)]);
        assert_eq!(told, []);
        // Only what changed is told.
        let told = at_once(&mut fingers, &[(SLOT, 0), (Y, 45)]);
        assert_eq!(told, [touch(Phase::Move, 30, 45)]);
        assert_eq!(at_once(&mut fingers, &[(SLOT, 1), (ID, -1)]), []);
        let told = at_once(&mut fingers, &[(SLOT, 0), (ID, -1)]);
        assert_eq!(told, [touch(Phase::Up, 30, 45)]);
    }

    #[test]
    fn a_finger_that_comes_as_another_leaves_is_a_touch_of_its_own() {
        let mut fingers = Fingers::default();
        at_once(&mut fingers, &[(ID, 7), (X, 30), (Y, 40)]);
        let events = [(ID, -1), (SLOT, 1), (ID, 8), (X, 500), (Y, 600)];
        let told = [touch(Phase::Up, 30, 40), touch(Phase::Down, 500, 600)];
        assert_eq!(at_once(&mut fingers, &events), told);
    }

    #[test]
    fn a_quick_finger_that_comes_where_it_was_is_not_lost() {
        let mut fingers = Fingers::default();
        at_once(&mut fingers, &[(ID, 7), (X, 30), (Y, 40)]);
        at_once(&mut fingers, &[(ID, -1)]);
        let told = [touch(Phase::Down, 30, 40), touch(Phase::Up, 30, 40)];
        assert_eq!(at_once(&mut fingers, &[(ID, 8), (ID, -1)]), told);
    }

    #[test]
    fn a_finger_leaves_once_whichever_way_the_panel_tells_it() {
        for says_who_leaves in [true, false] {
            let mut fingers = Fingers::default();
            for _ in 0..2 {
                at_once(&mut fingers, &[(ID, 0), (X, 30), (Y, 40)]);
                if says_who_leaves {
                    fingers.go(ID, -1);
                }
                fingers.lift();
                assert_eq!(fingers.report(), [touch(Phase::Up, 30, 40)]);
            }
        }
    }

    #[test]
    fn the_panel_is_as_large_as_the_screen() {
        let axis = Axis {
            panel: 4095,
            screen: 1235,
        };
        assert_eq!(
            [0, 4095, 5000].map(|at| axis.on_screen(at)),
            [0, 1235, 1235]
        );
    }
}
