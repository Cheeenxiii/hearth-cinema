//! The controllers, read on a thread of their own. Directions come from the
//! directional pad and the left stick; the south button confirms and the east
//! one goes back. No other button does anything.

use std::collections::HashMap;
use std::hash::Hash;
use std::io;
use std::thread;

use gilrs::{Axis, Event, EventType, Gilrs};
use tracing::warn;

use crate::buttons::Button;

/// A stick at rest may drift: it counts as a direction once pushed past the
/// first distance, until it is back under the second.
const STICK_PUSHED: f32 = 0.7;
const STICK_RELEASED: f32 = 0.4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Source {
    Button(gilrs::Button),
    Stick(Axis),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Pressed(Button),
    Released(Button),
}

/// Which buttons are down on every controller.
#[derive(Debug)]
struct Down<Pad>(HashMap<(Pad, Source), Button>);

impl<Pad: Copy + Eq + Hash> Down<Pad> {
    fn new() -> Self {
        Self(HashMap::new())
    }

    fn handle(&mut self, pad: Pad, event: EventType) -> Vec<Change> {
        match event {
            EventType::ButtonPressed(button, _) => {
                self.set(pad, Source::Button(button), meaning(button))
            }
            EventType::ButtonReleased(button, _) => self.set(pad, Source::Button(button), None),
            EventType::AxisChanged(axis, value, _) => self.push(pad, axis, value),
            EventType::Disconnected => self.disconnect(pad),
            _ => Vec::new(),
        }
    }

    fn push(&mut self, pad: Pad, axis: Axis, value: f32) -> Vec<Change> {
        let source = Source::Stick(axis);
        let held = self.0.get(&(pad, source)).copied();
        let button = direction(axis, value).filter(|button| {
            value.abs() >= STICK_PUSHED || (held == Some(*button) && value.abs() > STICK_RELEASED)
        });
        self.set(pad, source, button)
    }

    fn disconnect(&mut self, pad: Pad) -> Vec<Change> {
        self.0
            .extract_if(|(other, _), _| *other == pad)
            .map(|(_, button)| Change::Released(button))
            .collect()
    }

    fn set(&mut self, pad: Pad, source: Source, button: Option<Button>) -> Vec<Change> {
        let before = match button {
            Some(button) => self.0.insert((pad, source), button),
            None => self.0.remove(&(pad, source)),
        };
        if before == button {
            return Vec::new();
        }
        before
            .map(Change::Released)
            .into_iter()
            .chain(button.map(Change::Pressed))
            .collect()
    }
}

fn meaning(button: gilrs::Button) -> Option<Button> {
    match button {
        gilrs::Button::DPadUp => Some(Button::Up),
        gilrs::Button::DPadDown => Some(Button::Down),
        gilrs::Button::DPadLeft => Some(Button::Left),
        gilrs::Button::DPadRight => Some(Button::Right),
        gilrs::Button::South => Some(Button::Confirm),
        gilrs::Button::East => Some(Button::Back),
        _ => None,
    }
}

fn direction(axis: Axis, value: f32) -> Option<Button> {
    match axis {
        Axis::LeftStickX if value < 0.0 => Some(Button::Left),
        Axis::LeftStickX => Some(Button::Right),
        Axis::LeftStickY if value < 0.0 => Some(Button::Down),
        Axis::LeftStickY => Some(Button::Up),
        _ => None,
    }
}

/// Calls `report` with every press and release, from another thread, as long
/// as it returns true.
pub fn listen(report: impl Fn(Change) -> bool + Send + 'static) -> io::Result<()> {
    thread::Builder::new()
        .name("controller".into())
        .spawn(move || {
            let mut controllers = match Gilrs::new() {
                Ok(controllers) => controllers,
                Err(error) => {
                    warn!(%error, "no controller can be read");
                    return;
                }
            };
            let mut down = Down::new();
            while let Some(Event { id, event, .. }) = controllers.next_event_blocking(None) {
                for change in down.handle(id, event) {
                    if !report(change) {
                        return;
                    }
                }
            }
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stick_is_a_direction_until_it_is_back_near_the_middle() {
        let mut down = Down::new();
        assert_eq!(down.push(0, Axis::LeftStickX, 0.6), []);
        assert_eq!(
            down.push(0, Axis::LeftStickX, 0.8),
            [Change::Pressed(Button::Right)]
        );
        assert_eq!(down.push(0, Axis::LeftStickX, 0.5), []);
        assert_eq!(
            down.push(0, Axis::LeftStickX, 0.3),
            [Change::Released(Button::Right)]
        );
        assert_eq!(down.push(0, Axis::RightStickX, 1.0), []);
    }

    #[test]
    fn a_stick_thrown_to_the_other_side_releases_the_first() {
        let mut down = Down::new();
        down.push(0, Axis::LeftStickY, 1.0);
        assert_eq!(
            down.push(0, Axis::LeftStickY, -1.0),
            [Change::Released(Button::Up), Change::Pressed(Button::Down)]
        );
    }

    #[test]
    fn a_controller_that_goes_away_releases_its_buttons() {
        let mut down = Down::new();
        down.push(0, Axis::LeftStickX, 1.0);
        down.push(1, Axis::LeftStickX, -1.0);
        assert_eq!(down.disconnect(0), [Change::Released(Button::Right)]);
        assert_eq!(down.disconnect(0), []);
        assert_eq!(down.disconnect(1), [Change::Released(Button::Left)]);
    }
}
