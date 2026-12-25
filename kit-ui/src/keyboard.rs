//! What the on-screen keyboard is told, and what it leaves from one run to the
//! next.

use std::path::PathBuf;

use hearth_controller::buttons::Button;
use hearth_design::navigation::Direction;
use hearth_design::text_entry::{Arrangement, Button as Key, Edit, Input, TextEntry};
use hearth_kit::files;
use tracing::warn;

/// The buttons of a controller that press a key while the viewer types.
pub const BUTTONS: &[Button] = &[
    Button::Up,
    Button::Down,
    Button::Left,
    Button::Right,
    Button::Confirm,
    Button::Back,
    Button::Action,
    Button::Context,
    Button::Menu,
    Button::Previous,
    Button::Next,
    Button::LeftTrigger,
    Button::RightTrigger,
];

pub fn key(button: Button) -> Key {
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

/// What puts `text`, which the keyboard of the system gives whole, in place of
/// what this entry holds.
pub fn retype(entry: &TextEntry, text: &str) -> Vec<Input> {
    let count = entry.text().chars().count();
    let erase = [true, false].map(|pressed| Input::Edit {
        edit: Edit::Backspace,
        pressed,
    });
    let mut inputs = vec![Input::PlaceCaret(count)];
    inputs.extend((0..count).flat_map(|_| erase));
    inputs.extend(text.chars().map(Input::Typed));
    inputs
}

/// Where the letters stand, for everyone who uses this installation.
#[derive(Debug)]
pub struct Letters {
    file: PathBuf,
    arrangement: Arrangement,
}

impl Letters {
    /// As they were left in `file`, or else as those who live in `locale` know
    /// them: `fr`, `fr_FR`.
    pub fn open(file: PathBuf, locale: &str) -> Self {
        let kept = files::read(&file).unwrap_or_else(|error| {
            warn!(%error, "the arrangement of the letters is lost");
            None
        });
        Self {
            file,
            arrangement: kept.unwrap_or_else(|| Arrangement::of_locale(locale)),
        }
    }

    pub fn arrangement(&self) -> Arrangement {
        self.arrangement
    }

    pub fn arrange(&mut self, arrangement: Arrangement) {
        self.arrangement = arrangement;
        if let Err(error) = files::keep(&self.file, &arrangement) {
            warn!(%error, "the arrangement of the letters is not kept");
        }
    }
}

#[cfg(test)]
mod tests {
    use hearth_design::text_entry::{Charset, Kind, Limit, Request};

    use super::*;

    #[test]
    fn what_the_system_types_replaces_the_text() {
        for (kind, text) in [(Kind::Password, "été 42"), (Kind::Text, "")] {
            let request = Request {
                text: "before".to_owned(),
                kind,
                min_chars: 0,
                max: Limit::Chars(20),
                charset: Charset::Any,
            };
            let mut entry = TextEntry::new(request, Arrangement::Qwerty);
            for input in retype(&entry, text) {
                entry.handle(0, input);
            }
            assert_eq!(entry.given_back(), text);
        }
    }

    #[test]
    fn the_letters_stay_where_the_viewer_puts_them() -> std::io::Result<()> {
        let directory = tempfile::tempdir()?;
        let open = |locale| {
            let file = directory.path().join("state/letters.json");
            Letters::open(file, locale).arrangement()
        };
        for (locale, arrangement) in [
            ("", Arrangement::Qwerty),
            ("fr_CA", Arrangement::Qwerty),
            ("fr_FR", Arrangement::Azerty),
        ] {
            assert_eq!(open(locale), arrangement, "{locale}");
        }
        let file = directory.path().join("state/letters.json");
        Letters::open(file, "").arrange(Arrangement::Qwertz);
        assert_eq!(open("fr_FR"), Arrangement::Qwertz);
        Ok(())
    }
}
