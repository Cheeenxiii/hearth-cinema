//! hearth-cinema: shows films and series over the whole screen, and plays
//! them, driven with a controller.

use std::path::{self, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, anyhow};
use clap::Parser;
use cxx_qt_lib::QGuiApplication;
use hearth_cinema::account::Account;
use hearth_cinema::bridge::{self, window, window::Window};
use hearth_cinema::controller;
use hearth_cinema::files;
use hearth_cinema::film::Film;
use hearth_cinema::places::{self, Places};
use hearth_cinema::player::PlayerRust;
use hearth_cinema::source::Source;
use tracing::{error, warn};
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// A film to play, instead of showing those of the server.
    film: Option<PathBuf>,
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

/// Films still play when their places cannot be kept.
fn places() -> Option<Places> {
    let file = places::file()?;
    Places::open(file)
        .inspect_err(|error| warn!(%error, "the places in the films are not kept"))
        .ok()
}

/// Who watches on which server, and where to keep what is read from it.
fn account() -> anyhow::Result<(Account, PathBuf)> {
    let (state, cache) = files::state()
        .zip(files::cache())
        .ok_or_else(|| anyhow!("there is no home directory"))?;
    let account = files::read(&state.join("account.json"))
        .context("cannot read the account")?
        .ok_or_else(|| anyhow!("no server is linked"))?;
    Ok((account, cache))
}

fn run(cli: Cli) -> anyhow::Result<i32> {
    bridge::init();
    let mut app = QGuiApplication::new();
    window::prepare_qt();
    window::install_translation();
    let film = Film::new().context("cannot start libmpv")?;
    let player = PlayerRust::new(film);
    let window = match cli.film {
        Some(film) => {
            // Its place is found again from any directory.
            let film = path::absolute(film).context("cannot find the film")?;
            Window::play(player, Source::file(film, places()))?
        }
        None => {
            let (account, cache) = account()?;
            Window::browse(player, account, cache)?
        }
    };
    let buttons = window
        .buttons()
        .ok_or_else(|| anyhow!("the window is gone"))?;
    controller::listen(buttons).context("cannot listen to the controllers")?;
    let app = app
        .as_mut()
        .ok_or_else(|| anyhow!("the Qt application could not be created"))?;
    Ok(app.exec())
}
