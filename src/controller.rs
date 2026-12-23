//! The controllers, read on a thread of their own. Directions come from the
//! directional pad and the left stick; the bottom button confirms and the right
//! one goes back, whatever is printed on them, as everywhere in Hearth. No other
//! button does anything.

use std::collections::HashMap;
use std::io;
use std::mem;
use std::thread;

use gilrs::{Axis, Event, EventType, Gamepad, Gilrs};
use tracing::warn;

use crate::buttons::{Button, Device};
use crate::labels::{self, Labels};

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

/// What a controller tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    Button(Device, Change),
    /// The viewer has another controller in hand, with these labels.
    Labels(Labels),
}

/// Which buttons are down on a controller, and what holds each: a direction
/// can be held on the pad and on the stick at once.
#[derive(Debug, Default)]
struct Down(HashMap<Source, Button>);

impl Down {
    fn handle(&mut self, event: EventType) -> Vec<Change> {
        match event {
            EventType::ButtonPressed(button, _) => {
                self.set(Source::Button(button), meaning(button))
            }
            EventType::ButtonReleased(button, _) => self.set(Source::Button(button), None),
            EventType::AxisChanged(axis, value, _) => self.push(axis, value),
            EventType::Disconnected => self.let_go(),
            _ => Vec::new(),
        }
    }

    fn push(&mut self, axis: Axis, value: f32) -> Vec<Change> {
        let source = Source::Stick(axis);
        let held = self.0.get(&source).copied();
        let button = direction(axis, value).filter(|button| {
            value.abs() >= STICK_PUSHED || (held == Some(*button) && value.abs() > STICK_RELEASED)
        });
        self.set(source, button)
    }

    fn let_go(&mut self) -> Vec<Change> {
        let sources: Vec<Source> = self.0.keys().copied().collect();
        sources
            .into_iter()
            .flat_map(|source| self.set(source, None))
            .collect()
    }

    fn set(&mut self, source: Source, button: Option<Button>) -> Vec<Change> {
        let before = self.0.remove(&source);
        if before == button {
            self.0.extend(button.map(|button| (source, button)));
            return Vec::new();
        }
        let released = before.filter(|button| !self.holds(*button));
        let pressed = button.filter(|button| !self.holds(*button));
        self.0.extend(button.map(|button| (source, button)));
        released
            .map(Change::Released)
            .into_iter()
            .chain(pressed.map(Change::Pressed))
            .collect()
    }

    fn holds(&self, button: Button) -> bool {
        self.0.values().any(|held| *held == button)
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

/// Calls `report` with every press and release, and with the labels of the
/// controller that was last pressed or plugged in, from another thread, as long
/// as it returns true.
pub fn listen(report: impl Fn(Heard) -> bool + Send + 'static) -> io::Result<()> {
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
            let mut down = HashMap::<usize, Down>::new();
            // Only those plugged in from now on tell it themselves.
            let mut in_hand = Labels::default();
            let first = controllers.gamepads().next().map(|(_, it)| labels_of(&it));
            if !first
                .and_then(|labels| change(&mut in_hand, labels))
                .is_none_or(&report)
            {
                return;
            }
            loop {
                // Also wakes up without an event, such as when a device that is
                // not a controller is plugged in.
                let Some(Event { id, event, .. }) = controllers.next_event_blocking(None) else {
                    continue;
                };
                let labels = labels_of(&controllers.gamepad(id));
                let id = id.into();
                let changes = down.entry(id).or_default().handle(event);
                let is_used = event == EventType::Connected
                    || changes.iter().any(|it| matches!(it, Change::Pressed(_)));
                let new = is_used.then(|| change(&mut in_hand, labels)).flatten();
                let device = Device::Controller(id);
                let buttons = changes
                    .into_iter()
                    .map(|change| Heard::Button(device, change));
                if !new.into_iter().chain(buttons).all(&report) {
                    return;
                }
            }
        })?;
    Ok(())
}

fn labels_of(controller: &Gamepad) -> Labels {
    labels::of(controller.vendor_id(), controller.product_id())
}

/// Tells the labels of the controller in hand when they are not those of the one
/// before.
fn change(in_hand: &mut Labels, labels: Labels) -> Option<Heard> {
    let before = mem::replace(in_hand, labels);
    (before != labels).then_some(Heard::Labels(labels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stick_is_a_direction_until_it_is_back_near_the_middle() {
        let mut down = Down::default();
        assert_eq!(down.push(Axis::LeftStickX, 0.6), []);
        assert_eq!(
            down.push(Axis::LeftStickX, 0.8),
            [Change::Pressed(Button::Right)]
        );
        assert_eq!(down.push(Axis::LeftStickX, 0.5), []);
        assert_eq!(
            down.push(Axis::LeftStickX, 0.3),
            [Change::Released(Button::Right)]
        );
        assert_eq!(down.push(Axis::RightStickX, 1.0), []);
    }

    #[test]
    fn a_stick_thrown_to_the_other_side_releases_the_first() {
        let mut down = Down::default();
        down.push(Axis::LeftStickY, 1.0);
        assert_eq!(
            down.push(Axis::LeftStickY, -1.0),
            [Change::Released(Button::Up), Change::Pressed(Button::Down)]
        );
    }

    #[test]
    fn a_controller_that_goes_away_releases_its_buttons() {
        let mut down = Down::default();
        down.push(Axis::LeftStickX, 1.0);
        assert_eq!(down.let_go(), [Change::Released(Button::Right)]);
        assert_eq!(down.let_go(), []);
    }

    #[test]
    fn a_direction_held_twice_is_released_once_both_are_up() {
        let pad = Source::Button(gilrs::Button::DPadRight);
        let mut down = Down::default();
        assert_eq!(
            down.push(Axis::LeftStickX, 1.0),
            [Change::Pressed(Button::Right)]
        );
        assert_eq!(down.set(pad, Some(Button::Right)), []);
        assert_eq!(down.push(Axis::LeftStickX, 0.0), []);
        assert_eq!(down.set(pad, None), [Change::Released(Button::Right)]);
    }
}
