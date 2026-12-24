//! Which button of a controller confirms, where no console decides it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use hearth_controller::Listener;
use hearth_kit::files;
use serde::{Deserialize, Serialize};
use tracing::warn;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConfirmButton {
    /// The one on the right of a controller of Nintendo, and the bottom one of
    /// the others.
    #[default]
    Printed,
    Bottom,
}

impl ConfirmButton {
    pub const ALL: [Self; 2] = [Self::Printed, Self::Bottom];

    /// The one that was kept in `file`.
    pub fn read(file: &Path) -> Self {
        let kept = files::read(file).unwrap_or_else(|error| {
            warn!(%error, "the button that confirms is lost");
            None
        });
        kept.unwrap_or_default()
    }

    /// As [`Listener::follow_labels`].
    pub fn follows_labels(self) -> bool {
        self == Self::Printed
    }
}

/// Changes the button for everyone who uses this installation.
pub struct Confirm {
    pub file: PathBuf,
    pub listener: Arc<Listener>,
}

impl Confirm {
    pub fn choose(&self, button: ConfirmButton) {
        self.listener.follow_labels(button.follows_labels());
        if let Err(error) = files::keep(&self.file, &button) {
            warn!(%error, "the button that confirms is not kept");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_is_found_again() -> std::io::Result<()> {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("confirm.json");
        assert_eq!(ConfirmButton::read(&file), ConfirmButton::Printed);
        files::keep(&file, &ConfirmButton::Bottom)?;
        assert_eq!(ConfirmButton::read(&file), ConfirmButton::Bottom);
        files::replace(&file, b"\"bot")?;
        assert_eq!(ConfirmButton::read(&file), ConfirmButton::Printed);
        Ok(())
    }
}
