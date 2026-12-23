//! hearth-cinema: plays a film over the whole screen, driven with a
//! controller.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, anyhow};
use clap::Parser;
use cxx_qt_lib::QGuiApplication;
use hearth_cinema::bridge::{self, window, window::Window};
use hearth_cinema::controller;
use hearth_cinema::film::Film;
use hearth_cinema::player::PlayerRust;
use tracing::error;
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// The film to play.
    film: PathBuf,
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

fn run(cli: Cli) -> anyhow::Result<i32> {
    bridge::init();
    let mut app = QGuiApplication::new();
    window::prepare_qt();
    let film = Film::new().context("cannot start libmpv")?;
    let window = Window::open(PlayerRust::new(cli.film, film))?;
    let player = window
        .qt_thread()
        .ok_or_else(|| anyhow!("the player is gone"))?;
    controller::listen(move |device, change| {
        player
            .queue(move |player| player.handle(device, change))
            .is_ok()
    })
    .context("cannot listen to the controllers")?;
    let app = app
        .as_mut()
        .ok_or_else(|| anyhow!("the Qt application could not be created"))?;
    Ok(app.exec())
}
