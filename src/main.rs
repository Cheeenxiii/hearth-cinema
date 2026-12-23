//! hearth-cinema: shows films and series over the whole screen, and plays
//! them, driven with a controller.

use std::path::{self, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use anyhow::{Context, anyhow};
use clap::Parser;
use cxx_qt_lib::QGuiApplication;
use hearth_cinema::account::Account;
use hearth_cinema::bridge::{self, window, window::Window};
use hearth_cinema::controller;
use hearth_cinema::files;
use hearth_cinema::film::Film;
use hearth_cinema::hearth;
use hearth_cinema::language::{self, Language, Names};
use hearth_cinema::notes::Notes;
use hearth_cinema::player::PlayerRust;
use hearth_cinema::settings::Settings;
use hearth_cinema::source::{Notebook, Source};
use hearth_cinema::tracks::Wishes;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tracing::{error, warn};
use tracing_subscriber::EnvFilter;

/// What the viewer chose for each film and series.
const CHOICES: &str = "choices.json";
/// What each viewer likes in all of them.
const PREFERENCES: &str = "preferences.json";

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

/// Films still play when nothing can be remembered of them.
fn notes<T>(file: &str) -> Option<Notes<T>>
where
    T: Clone + PartialEq + Serialize + DeserializeOwned,
{
    Notes::open(files::state()?.join(file))
        .inspect_err(|error| warn!(%error, file, "nothing is remembered in this file"))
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
    let languages = window::languages();
    let interface = language::interface(&languages);
    window::install_translation(interface.translation);
    let console = languages.first().and_then(|code| Language::read(code));
    let film = Film::new().context("cannot start libmpv")?;
    let names = Names::of(interface);
    let player = PlayerRust::new(film, names.clone());
    let window = match cli.film {
        Some(film) => {
            // Its place is found again from any directory.
            let film = path::absolute(film).context("cannot find the film")?;
            let notebook = Notebook {
                places: notes("places.json"),
                choices: notes(CHOICES),
            };
            let wishes = Wishes {
                console,
                ..Wishes::default()
            };
            Window::play(player, Source::file(film, notebook, wishes))?
        }
        None => {
            let (account, cache) = account()?;
            let choices = notes(CHOICES).map(|choices| Arc::new(Mutex::new(choices)));
            let settings = Settings::new(console, names);
            Window::browse(
                player,
                account,
                cache,
                settings,
                choices,
                notes(PREFERENCES),
            )?
        }
    };
    let listener = window
        .listener()
        .ok_or_else(|| anyhow!("the window is gone"))?;
    controller::listen(!hearth::swaps_confirm(), listener)
        .context("cannot listen to the controllers")?;
    let app = app
        .as_mut()
        .ok_or_else(|| anyhow!("the Qt application could not be created"))?;
    Ok(app.exec())
}
