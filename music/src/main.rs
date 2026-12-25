//! hearth-music: shows and plays the listener's music over the whole screen.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Context;
use clap::Parser;
use cxx_qt_lib::QGuiApplication;
use hearth_controller::buttons::Button;
use hearth_kit::{files, hearth};
use hearth_kit_ui::language::{languages, speak};
use hearth_music::bridge::{self, window::Window};
use hearth_music::stage::{Place, Stage};
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

// `TRANSLATIONS`, every language of the interface, and `SOURCE`, that of its
// source text.
include!(concat!(env!("OUT_DIR"), "/translations.rs"));

const BUTTONS: &[Button] = &[
    Button::Up,
    Button::Down,
    Button::Left,
    Button::Right,
    Button::Confirm,
    Button::Back,
    Button::Action,
];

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

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();
    match run(Cli::parse()) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(code) => {
            error!(code, "the event loop failed");
            ExitCode::FAILURE
        }
        Err(error) => {
            error!("{error:#}");
            ExitCode::FAILURE
        }
    }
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

fn run(cli: Cli) -> anyhow::Result<i32> {
    bridge::init();
    let mut app = QGuiApplication::new();
    let (language, translation) = interface(&languages());
    speak(language, translation);
    let place = match cli.directories {
        none if none.is_empty() => Place::Drives,
        directories => Place::Directories(directories),
    };
    let played = files::state("hearth-music").map(|state| state.join("played.json"));
    let mut stage = Stage::default();
    if cli.play {
        stage.play_all();
    }
    let window = Window::open(stage, place, played)?;
    info!("the window is open");
    let listener = window.listener().context("the window is gone")?;
    hearth_controller::listen(BUTTONS, !hearth::swaps_confirm(), listener)
        .context("cannot listen to the controllers")?;
    let app = app
        .as_mut()
        .context("the Qt application could not be created")?;
    Ok(app.exec())
}
