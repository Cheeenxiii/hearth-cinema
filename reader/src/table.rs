//! What the window holds: what runs in it, and who holds which button.

use std::time::Instant;

use hearth_controller::buttons::{Button, Buttons, Device};
use hearth_controller::{Change, Hand, Heard};
use hearth_design::navigation::Direction;
use hearth_design::text_entry::{Button as Key, Input};
use hearth_reader_core::session::Session;
use hearth_reader_core::state::State;

/// What came of something that the reader did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    /// This button acted.
    Acted(Button),
    /// The on-screen keyboard took it.
    Typed,
}

pub struct Table {
    pub session: Session,
    pub hand: Hand,
    /// Whether a finger acted last, and not a button.
    pub touch: bool,
    buttons: Buttons,
    /// Those that are held on the keyboard.
    keys: Vec<Button>,
    started: Instant,
}

impl Table {
    pub fn new(session: Session) -> Self {
        Self {
            session,
            hand: Hand::default(),
            touch: false,
            buttons: Buttons::default(),
            keys: Vec::new(),
            started: Instant::now(),
        }
    }

    pub fn hear(&mut self, heard: Heard) -> Outcome {
        let now = self.started.elapsed();
        match heard {
            Heard::Hand(hand) => {
                self.hand = hand;
                Outcome::Nothing
            }
            Heard::Button(device, Change::Pressed(button)) => {
                if device == Device::Keyboard {
                    self.keys.push(button);
                }
                if self.buttons.press(device, button, now) {
                    self.act(device, button)
                } else {
                    Outcome::Nothing
                }
            }
            Heard::Button(device, Change::Released(button)) => {
                if device == Device::Keyboard {
                    self.keys.retain(|key| *key != button);
                }
                self.session.state.release(button);
                // The keyboard shows what is held.
                let released = self.type_in(Input::Released(key(button)));
                match self.buttons.release(device, button, now) {
                    Some(button) => self.act(device, button),
                    None if released == Outcome::Nothing => Outcome::Acted(button),
                    None => released,
                }
            }
        }
    }

    /// The keyboard goes to another window: the releases of its keys will not
    /// come, and they are not meant to do anything here.
    pub fn let_keys_go(&mut self) {
        let now = self.started.elapsed();
        for button in std::mem::take(&mut self.keys) {
            self.session.state.release(button);
            self.buttons.release(Device::Keyboard, button, now);
        }
        self.type_in(Input::ReleaseAll);
    }

    /// Gives what the reader does to the on-screen keyboard, if it is there.
    pub fn type_in(&mut self, input: Input) -> Outcome {
        if self.session.type_in(input) {
            Outcome::Typed
        } else {
            Outcome::Nothing
        }
    }

    fn act(&mut self, device: Device, button: Button) -> Outcome {
        self.touch = false;
        if self.session.state.is_typing() {
            return self.type_in(Input::Pressed(key(button)));
        }
        let repeats = matches!(
            button,
            Button::Up
                | Button::Down
                | Button::Left
                | Button::Right
                | Button::Previous
                | Button::Next
        );
        if repeats {
            self.buttons.repeat(device);
        }
        self.session.act(|state| state.press(button));
        Outcome::Acted(button)
    }

    /// Does what a finger asks for.
    pub fn touch(&mut self, act: impl FnOnce(&mut State)) {
        self.touch = true;
        self.session.act(act);
    }

    /// Whether [`Self::tick`] has something to do later.
    pub fn is_ticking(&self) -> bool {
        self.buttons.repeats() || self.session.state.typing_deadline_ms().is_some()
    }

    /// Repeats the button that is held, as often as it is due. False when nothing happened.
    pub fn tick(&mut self) -> bool {
        let now = self.started.elapsed();
        let mut has_acted = false;
        while let Some(repeat) = self.buttons.due(now) {
            self.session.act(|state| state.repeat(repeat));
            has_acted = true;
        }
        let deadline = self.session.state.typing_deadline_ms();
        if deadline.is_some_and(|deadline| deadline <= self.session.now_ms()) {
            self.type_in(Input::Tick);
            has_acted = true;
        }
        has_acted
    }
}

/// What a button is for the on-screen keyboard.
fn key(button: Button) -> Key {
    match button {
        Button::Up => Key::Move(Direction::Up),
        Button::Down => Key::Move(Direction::Down),
        Button::Left => Key::Move(Direction::Left),
        Button::Right => Key::Move(Direction::Right),
        Button::Confirm => Key::Accept,
        Button::Back => Key::Back,
        Button::Action => Key::Action,
        Button::Context => Key::Context,
        Button::Menu => Key::Option,
        Button::Previous => Key::L1,
        Button::Next => Key::R1,
        Button::LeftTrigger => Key::L2,
        Button::RightTrigger => Key::R2,
    }
}
