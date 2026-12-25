//! A Kindle, through FBInk for its screen, evdev for the finger, and lipc, the
//! service of its own system, for all the rest.

mod finger;
mod lipc;
mod screen;

use std::io;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use hearth_ink::canvas::{Canvas, Rect};

use crate::device::{Device, Event, Light, MOST_LIGHT, Network, Refresh, Status};
use lipc::{Property, Watch};
use screen::Screen;

const BATTERY: Property = Property::new("com.lab126.powerd", "battLevel");
const CHARGING: Property = Property::new("com.lab126.powerd", "isCharging");
const BRIGHTNESS: Property = Property::new("com.lab126.powerd", "flIntensity");
const WARMTH: Property = Property::new("com.lab126.powerd", "currentAmberLevel");
/// Whatever it is set to, the time before the device sleeps starts again.
const STAY_AWAKE: Property = Property::new("com.lab126.powerd", "touchScreenSaverTimeout");
const WIRELESS: Property = Property::new("com.lab126.cmd", "wirelessEnable");
const WIFI: Property = Property::new("com.lab126.wifid", "enable");
const CONNECTION: Property = Property::new("com.lab126.wifid", "cmState");

const POWER_EVENTS: &str = "goingToScreenSaver,outOfScreenSaver,charging,notCharging";
const NETWORK_EVENTS: &str = "cmStateChange";

/// The system only sleeps after minutes without a finger.
const STAY_AWAKE_EVERY: Duration = Duration::from_secs(30);

pub struct Kindle {
    screen: Screen,
    has_stayed_awake: Option<Instant>,
    _watches: [Watch; 2],
}

impl Kindle {
    /// Takes the screen and the finger until it ends, and tells what happens.
    pub fn open(tell: &Sender<Event>) -> io::Result<Self> {
        let screen = Screen::open()?;
        finger::follow(screen.size(), tell.clone())?;
        let power = lipc::watch(
            "com.lab126.powerd",
            POWER_EVENTS,
            tell.clone(),
            |event| match event {
                "goingToScreenSaver" => Event::Asleep,
                "outOfScreenSaver" => Event::Awake,
                _ => Event::Status,
            },
        )?;
        let network = lipc::watch("com.lab126.wifid", NETWORK_EVENTS, tell.clone(), |_| {
            Event::Status
        })?;
        Ok(Self {
            screen,
            has_stayed_awake: None,
            _watches: [power, network],
        })
    }
}

fn step(property: Property) -> u8 {
    let step = property.number().unwrap_or(0);
    u8::try_from(step).map_or(0, |step| step.min(MOST_LIGHT))
}

impl Device for Kindle {
    fn size(&self) -> (u16, u16) {
        self.screen.size()
    }

    fn show(&mut self, canvas: &Canvas, area: Rect, refresh: Refresh) -> io::Result<()> {
        self.screen.show(canvas, area, refresh)
    }

    fn status(&self) -> Status {
        let network = if WIRELESS.number() == Some(0) {
            Network::Off
        } else if CONNECTION.text().as_deref() == Some("CONNECTED") {
            Network::Connected
        } else {
            Network::Away
        };
        let battery = BATTERY.number().and_then(|level| u8::try_from(level).ok());
        Status {
            battery: battery.filter(|level| *level <= 100),
            is_charging: CHARGING.number() == Some(1),
            network,
        }
    }

    fn light(&self) -> Light {
        Light {
            brightness: step(BRIGHTNESS),
            warmth: step(WARMTH),
        }
    }

    fn set_light(&mut self, light: Light) {
        BRIGHTNESS.set(light.brightness.into());
        WARMTH.set(light.warmth.into());
    }

    fn set_airplane(&mut self, is_on: bool) {
        if is_on {
            WIFI.set(0);
            WIRELESS.set(0);
        } else {
            WIRELESS.set(1);
            WIFI.set(1);
        }
    }

    fn stay_awake(&mut self) {
        let is_recent = |last: Instant| last.elapsed() < STAY_AWAKE_EVERY;
        if !self.has_stayed_awake.is_some_and(is_recent) {
            self.has_stayed_awake = Some(Instant::now());
            STAY_AWAKE.set(1);
        }
    }
}
