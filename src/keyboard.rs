//! What the on-screen keyboard is told, and what it leaves from one run to the
//! next.

use std::path::PathBuf;

use hearth_controller::buttons::Button;
use hearth_design::navigation::Direction;
use hearth_design::text_entry::{Arrangement, Button as Key};
use hearth_kit::files;
use tracing::warn;

use crate::language::Language;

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

/// Where the letters stand, for everyone who uses this installation.
#[derive(Debug)]
pub struct Letters {
    file: PathBuf,
    arrangement: Arrangement,
}

impl Letters {
    /// As they were left in `file`, or else as those who speak `language` know
    /// them.
    pub fn open(file: PathBuf, language: Option<&Language>) -> Self {
        let kept = files::read(&file).unwrap_or_else(|error| {
            warn!(%error, "the arrangement of the letters is lost");
            None
        });
        let locale = language.map(Language::locale).unwrap_or_default();
        Self {
            file,
            arrangement: kept.unwrap_or_else(|| Arrangement::of_locale(&locale)),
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
    use super::*;

    #[test]
    fn the_letters_stay_where_the_viewer_puts_them() -> std::io::Result<()> {
        let directory = tempfile::tempdir()?;
        let open = |code| {
            let file = directory.path().join("state/letters.json");
            Letters::open(file, Language::read(code).as_ref()).arrangement()
        };
        for (code, arrangement) in [
            ("", Arrangement::Qwerty),
            ("fr-CA", Arrangement::Qwerty),
            ("fr-Latn-FR", Arrangement::Azerty),
        ] {
            assert_eq!(open(code), arrangement, "{code}");
        }
        let file = directory.path().join("state/letters.json");
        Letters::open(file, None).arrange(Arrangement::Qwertz);
        assert_eq!(open("fr-FR"), Arrangement::Qwertz);
        Ok(())
    }
}
