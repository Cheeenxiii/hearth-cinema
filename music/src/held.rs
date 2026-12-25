//! What the buttons of all the devices do, one after the other.

use std::time::Instant;

use hearth_controller::buttons::{Button, Buttons, Device, Repeat};
use hearth_controller::{Change, Hand, Heard};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Press(Button),
    Repeat(Repeat),
    /// The button is up. Not every one that comes up was obeyed.
    Release(Button),
}

pub struct Held {
    hand: Hand,
    buttons: Buttons,
    /// Those that are down on the keyboard.
    keys: Vec<Button>,
    /// The device whose press acted last.
    pressed: Device,
    started: Instant,
}

impl Default for Held {
    fn default() -> Self {
        Self {
            hand: Hand::default(),
            buttons: Buttons::default(),
            keys: Vec::new(),
            pressed: Device::Keyboard,
            started: Instant::now(),
        }
    }
}

impl Held {
    /// What the listener has in hand.
    pub fn hand(&self) -> Hand {
        self.hand
    }

    /// How long this has been there, in milliseconds.
    pub fn now_ms(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    pub fn hear(&mut self, heard: Heard) -> Vec<Act> {
        let now = self.started.elapsed();
        match heard {
            Heard::Hand(hand) => {
                self.hand = hand;
                Vec::new()
            }
            Heard::Button(device, Change::Pressed(button)) => {
                if device == Device::Keyboard {
                    self.keys.push(button);
                }
                if self.buttons.press(device, button, now) {
                    vec![self.press(device, button)]
                } else {
                    Vec::new()
                }
            }
            Heard::Button(device, Change::Released(button)) => {
                if device == Device::Keyboard {
                    self.keys.retain(|key| *key != button);
                }
                let next = self.buttons.release(device, button, now);
                let mut acts = vec![Act::Release(button)];
                acts.extend(next.map(|button| self.press(device, button)));
                acts
            }
        }
    }

    /// The keyboard goes to another window: nothing will tell that its keys are
    /// up, and they are not meant to do anything here.
    pub fn let_keys_go(&mut self) -> Vec<Act> {
        let now = self.started.elapsed();
        let keys = std::mem::take(&mut self.keys);
        for key in &keys {
            self.buttons.release(Device::Keyboard, *key, now);
        }
        keys.into_iter().map(Act::Release).collect()
    }

    /// Has the button that was just pressed act again while it is held, as the
    /// directions do.
    pub fn repeat(&mut self) {
        self.buttons.repeat(self.pressed);
    }

    /// Whether [`Self::tick`] has something to do later.
    pub fn is_ticking(&self) -> bool {
        self.buttons.repeats()
    }

    /// Repeats the button that is held, as often as it is due.
    pub fn tick(&mut self) -> Vec<Act> {
        let now = self.started.elapsed();
        std::iter::from_fn(|| self.buttons.due(now))
            .map(Act::Repeat)
            .collect()
    }

    fn press(&mut self, device: Device, button: Button) -> Act {
        if matches!(
            button,
            Button::Up | Button::Down | Button::Left | Button::Right
        ) {
            self.buttons.repeat(device);
        }
        self.pressed = device;
        Act::Press(button)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(change: Change) -> Heard {
        Heard::Button(Device::Keyboard, change)
    }

    #[test]
    fn a_direction_repeats_until_it_is_up() {
        let mut held = Held::default();
        let acts = held.hear(key(Change::Pressed(Button::Confirm)));
        assert_eq!(acts, [Act::Press(Button::Confirm)]);
        assert!(!held.is_ticking());
        let acts = held.hear(key(Change::Released(Button::Confirm)));
        assert_eq!(acts, [Act::Release(Button::Confirm)]);
        held.hear(key(Change::Pressed(Button::Left)));
        assert!(held.is_ticking());
        assert_eq!(held.let_keys_go(), [Act::Release(Button::Left)]);
        assert!(!held.is_ticking());
        assert_eq!(held.let_keys_go(), []);
    }

    #[test]
    fn a_button_pressed_before_the_other_is_up_still_acts() {
        let mut held = Held::default();
        held.hear(key(Change::Pressed(Button::Left)));
        assert_eq!(held.hear(key(Change::Pressed(Button::Confirm))), []);
        let acts = held.hear(key(Change::Released(Button::Left)));
        assert_eq!(
            acts,
            [Act::Release(Button::Left), Act::Press(Button::Confirm)]
        );
    }

    #[test]
    fn another_button_repeats_when_it_is_asked_to() {
        let mut held = Held::default();
        held.hear(key(Change::Pressed(Button::Confirm)));
        held.repeat();
        assert!(held.is_ticking());
        held.hear(key(Change::Released(Button::Confirm)));
        assert!(!held.is_ticking());
    }
}
