//! What the application asks of the device that it runs on.

use std::io;

use hearth_ink::canvas::{Canvas, Rect};
use hearth_ink::touch::Touch;

/// How the ink moves. The faster it is, the more it leaves of what was there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refresh {
    /// A part of the screen: a button, a menu.
    Part,
    /// Another page.
    Page,
    /// All black, then all that is to be seen: nothing is left of what was there.
    Clean,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Network {
    /// In airplane mode.
    Off,
    Away,
    Connected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Status {
    /// Out of a hundred, where it is known.
    pub battery: Option<u8>,
    pub is_charging: bool,
    pub network: Network,
}

/// The strongest light, and the warmest.
pub const MOST_LIGHT: u8 = 24;

/// From 0 to [`MOST_LIGHT`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Light {
    pub brightness: u8,
    pub warmth: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Touch(Touch),
    /// The battery, the charger or the network is not what it was.
    Status,
    /// The device sleeps from now on, and shows what it wants.
    Asleep,
    Awake,
    /// The system wants the application to end.
    Quit,
}

pub trait Device {
    /// The width and the height of the screen, in pixels.
    fn size(&self) -> (u16, u16);
    /// Shows this area of a picture that is as large as the screen.
    fn show(&mut self, canvas: &Canvas, area: Rect, refresh: Refresh) -> io::Result<()>;
    fn status(&self) -> Status;
    fn light(&self) -> Light;
    fn set_light(&mut self, light: Light);
    fn set_airplane(&mut self, is_on: bool);
    /// The reader is there: the device is not to sleep yet.
    fn stay_awake(&mut self);
}
