//! The program: puts the parts together, and runs until the listener leaves.

use std::ffi::OsString;
use std::path::PathBuf;

use anyhow::Context;
use clap::Parser;
use cxx_qt_lib::QGuiApplication;
use hearth_kit::files;
#[cfg(not(target_os = "android"))]
use hearth_kit::hearth;
use hearth_kit::releases::Line;
#[cfg(target_os = "android")]
use hearth_kit_ui::android;
use hearth_kit_ui::keyboard::BUTTONS;
use hearth_kit_ui::language::{languages, speak};
use hearth_kit_ui::updates::{self, Application};
use tracing::{error, info};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::writer::BoxMakeWriter;

use crate::bridge::{self, window::Window};
use crate::device::Device;
use crate::sources::Place;
use crate::stage::Stage;

// `TRANSLATIONS`, every language of the interface, and `SOURCE`, that of its
// source text.
include!(concat!(env!("OUT_DIR"), "/translations.rs"));

#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// Shows the songs of these directories, and not those of the drives that are
    /// plugged in.
    #[arg(value_name = "DIRECTORY")]
    directories: Vec<PathBuf>,
    /// Plays all of them, album after album.
    #[arg(long)]
    play: bool,
}

/// Runs with these arguments, the first being the name of the program. Tells
/// whether nothing failed.
pub fn main(arguments: impl IntoIterator<Item = OsString>) -> bool {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(log())
        .with_ansi(false)
        .init();
    match run(Cli::parse_from(arguments)) {
        Ok(0) => true,
        Ok(code) => {
            error!(code, "the event loop failed");
            false
        }
        Err(error) => {
            error!("{error:#}");
            false
        }
    }
}

/// Where to write what happens.
#[cfg(not(target_os = "android"))]
fn log() -> BoxMakeWriter {
    BoxMakeWriter::new(std::io::stderr)
}

/// Where to write what happens: Android shows the standard error to nobody.
#[cfg(target_os = "android")]
fn log() -> BoxMakeWriter {
    BoxMakeWriter::new(|| android::Log(c"HearthMusic"))
}

/// Hears the controllers for the window.
#[cfg(not(target_os = "android"))]
fn listen(window: &Window) -> anyhow::Result<()> {
    let listener = window.listener().context("the window is gone")?;
    hearth_controller::listen(BUTTONS, !hearth::swaps_confirm(), updates::before(listener))
        .context("cannot listen to the controllers")?;
    Ok(())
}

/// Hears the remote and the controllers for the window.
#[cfg(target_os = "android")]
fn listen(window: &Window) -> anyhow::Result<()> {
    const GONE: &str = "the window is gone";
    android::listen(
        BUTTONS,
        updates::before(window.listener().context(GONE)?),
        None,
        updates::before_going_back(window.returner().context(GONE)?),
    );
    Ok(())
}

/// The first of these languages that the interface speaks, and its translation.
fn interface(preferred: &[String]) -> (&'static str, &'static [u8]) {
    preferred
        .iter()
        .map(|tag| tag.split('-').next().unwrap_or(tag))
        .find_map(|language| TRANSLATIONS.iter().find(|(name, _)| *name == language))
        .copied()
        .unwrap_or(TRANSLATIONS[SOURCE])
}

/// The one that runs the application, where its system knows its songs.
fn device() -> Option<Device> {
    #[cfg(target_os = "android")]
    return Some(bridge::device::this());
    #[cfg(not(target_os = "android"))]
    None
}

fn run(cli: Cli) -> anyhow::Result<i32> {
    bridge::init();
    let mut app = QGuiApplication::new();
    let (language, translation) = interface(&languages());
    speak(language, translation);
    let place = match cli.directories {
        none if none.is_empty() => Place::Drives(device()),
        directories => Place::Directories(directories),
    };
    let kept_in = files::state("hearth-music").context("there is no home directory")?;
    let downloaded_in = files::data("hearth-music").context("there is no home directory")?;
    let mut stage = Stage::default();
    #[cfg(target_os = "android")]
    stage.limit_drives(android::access_to_drives());
    if let Some(cache) = files::cache("hearth-music") {
        updates::start(Application {
            line: Line {
                tag: "music-v",
                application: "hearth-music",
            },
            version: env!("CARGO_PKG_VERSION"),
            state: kept_in.join("updates.json"),
            cache: cache.join("updates"),
        })
        .context("cannot start a thread")?;
    }
    if updates::are_offered() {
        stage.offer_updates(updates::show);
    }
    if cli.play {
        stage.play_all();
    }
    let window = Window::open(stage, place, kept_in, downloaded_in, language)?;
    info!("the window is open");
    listen(&window)?;
    let app = app
        .as_mut()
        .context("the Qt application could not be created")?;
    Ok(app.exec())
}
