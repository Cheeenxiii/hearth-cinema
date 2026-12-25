//! The finger on the screen, which the system does not see meanwhile.

use std::io;
use std::sync::mpsc::Sender;
use std::thread;

use evdev::{AbsoluteAxisCode, Device, EventSummary, SynchronizationCode};
use hearth_ink::touch::{Phase, Touch};
use tracing::error;

use crate::device::Event;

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
    x: i32,
    y: i32,
    phase: Option<Phase>,
}

impl Fingers {
    /// `id` is negative once the finger is gone.
    fn track(&mut self, id: i32) {
        if id >= 0 && self.followed.is_none() {
            self.followed = Some(self.current);
            self.phase = Some(Phase::Down);
        } else if id < 0 && self.followed == Some(self.current) {
            self.followed = None;
            self.phase = Some(Phase::Up);
        }
    }

    fn go(&mut self, code: AbsoluteAxisCode, value: i32) {
        match code {
            AbsoluteAxisCode::ABS_MT_SLOT => self.current = value,
            AbsoluteAxisCode::ABS_MT_TRACKING_ID => self.track(value),
            AbsoluteAxisCode::ABS_MT_POSITION_X if self.followed == Some(self.current) => {
                self.x = value;
                self.phase = self.phase.or(Some(Phase::Move));
            }
            AbsoluteAxisCode::ABS_MT_POSITION_Y if self.followed == Some(self.current) => {
                self.y = value;
                self.phase = self.phase.or(Some(Phase::Move));
            }
            _ => {}
        }
    }
}

fn largest(panel: &Device, axis: AbsoluteAxisCode) -> io::Result<i32> {
    let mut axes = panel.get_absinfo()?;
    axes.find(|(code, _)| *code == axis)
        .map(|(_, about)| about.maximum())
        .ok_or_else(|| io::ErrorKind::Unsupported.into())
}

/// Tells what the finger does, on a thread of its own.
pub fn follow((width, height): (u16, u16), tell: Sender<Event>) -> io::Result<()> {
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
    panel.grab()?;
    let mut fingers = Fingers::default();
    let mut follow = move || -> io::Result<()> {
        loop {
            for event in panel.fetch_events()? {
                match event.destructure() {
                    EventSummary::AbsoluteAxis(_, code, value) => fingers.go(code, value),
                    EventSummary::Synchronization(_, SynchronizationCode::SYN_REPORT, _) => {
                        let Some(phase) = fingers.phase.take() else {
                            continue;
                        };
                        let touch = Touch {
                            phase,
                            x: across.on_screen(fingers.x),
                            y: down.on_screen(fingers.y),
                        };
                        if tell.send(Event::Touch(touch)).is_err() {
                            return Ok(());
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
            }
        })?;
    Ok(())
}
