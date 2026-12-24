//! hearth-cinema: shows films and series over the whole screen, and plays
//! them, driven with a controller.

// Windows would open a console with it.
#![windows_subsystem = "windows"]

use std::fs::{self, File};
use std::io;
use std::path::{self, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use anyhow::{Context, anyhow};
use clap::Parser;
use cxx_qt_lib::QGuiApplication;
use hearth_cinema::BUTTONS;
use hearth_cinema::account::Account;
use hearth_cinema::bridge::{self, window, window::Window};
use hearth_cinema::browser::Remembered;
use hearth_cinema::confirm::{Confirm, ConfirmButton};
use hearth_cinema::files::{self, Directories};
use hearth_cinema::film::Film;
use hearth_cinema::hearth;
use hearth_cinema::keyboard::{self, Letters};
use hearth_cinema::language::{self, Language, Names};
use hearth_cinema::notes::Notes;
use hearth_cinema::owed::Owed;
use hearth_cinema::places::Places;
use hearth_cinema::player::PlayerRust;
use hearth_cinema::settings::Settings;
use hearth_cinema::source::{Notebook, Source};
use hearth_cinema::tracks::Wishes;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tracing::{error, warn};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::writer::BoxMakeWriter;

/// The one that `Hearth.Design` names, and leaves to each program to bring.
const TYPEFACE: &[u8] = include_bytes!("../assets/manrope/Manrope.ttf");
/// What the viewer chose for each film and series.
const CHOICES: &str = "choices.json";
/// Where each viewer is in the videos of the drives.
const DRIVES: &str = "drives.json";
/// What a server was not told of where its viewers are.
const OWED: &str = "owed.json";
/// The button that confirms.
const CONFIRM: &str = "confirm.json";
/// Where the letters of the keyboard stand.
const LETTERS: &str = "letters.json";
/// What happened since the application was opened.
const LOG: &str = "log.txt";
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
        .with_writer(log())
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

/// Where to write what happens: Windows shows the standard error to nobody.
fn log() -> BoxMakeWriter {
    let file = Directories::of_the_user()
        .filter(|_| cfg!(windows))
        .and_then(|kept_in| {
            fs::create_dir_all(&kept_in.state).ok()?;
            File::create(kept_in.state.join(LOG)).ok()
        });
    match file {
        Some(file) => BoxMakeWriter::new(Mutex::new(file)),
        None => BoxMakeWriter::new(io::stderr),
    }
}

/// Films still play when nothing can be remembered of them.
fn notes<T>(kept_in: Option<&Directories>, file: &str) -> Option<Notes<T>>
where
    T: Clone + PartialEq + Serialize + DeserializeOwned,
{
    Notes::open(kept_in?.state.join(file))
        .inspect_err(|error| warn!(%error, file, "nothing is remembered in this file"))
        .ok()
}

/// Who watches on which server. One that is lost is linked again.
fn account(kept_in: &Directories) -> Option<Account> {
    files::read(&kept_in.account()).unwrap_or_else(|error| {
        warn!(%error, "the account is lost");
        None
    })
}

fn run(cli: Cli) -> anyhow::Result<i32> {
    #[cfg(windows)]
    bridge::volumes::never_ask();
    bridge::init();
    let mut app = QGuiApplication::new();
    window::prepare_qt();
    let languages = window::languages();
    let interface = language::interface(&languages);
    window::install_translation(interface.translation);
    window::install_typeface(TYPEFACE);
    let console = languages.first().and_then(|code| Language::read(code));
    let film = Film::new().context("cannot start libmpv")?;
    let names = Names::of(interface);
    let player = PlayerRust::new(film, names.clone());
    let kept_in = Directories::of_the_user();
    let confirm_file = kept_in.as_ref().map(|kept_in| kept_in.state.join(CONFIRM));
    // `None` where the console decides it.
    let confirm_button = (!hearth::swaps_confirm()).then(|| {
        let kept = confirm_file.as_deref().map(ConfirmButton::read);
        kept.unwrap_or_default()
    });
    let (mut window, buttons) = match cli.film {
        Some(film) => {
            // Its place is found again from any directory.
            let film = path::absolute(film).context("cannot find the film")?;
            let notebook = Notebook {
                places: notes(kept_in.as_ref(), "places.json"),
                choices: notes(kept_in.as_ref(), CHOICES),
            };
            let wishes = Wishes {
                console,
                ..Wishes::default()
            };
            let film = Source::file(film, notebook, wishes);
            (Window::play(player, film)?, BUTTONS)
        }
        None => {
            let kept_in = kept_in.ok_or_else(|| anyhow!("there is no home directory"))?;
            let places = notes(Some(&kept_in), DRIVES)
                .map(Places::new)
                .transpose()
                .context("cannot start a thread")?;
            let remembered = Remembered {
                choices: notes(Some(&kept_in), CHOICES).map(|notes| Arc::new(Mutex::new(notes))),
                places: places.map(Arc::new),
                owed: notes(Some(&kept_in), OWED).map(|notes| Arc::new(Owed::new(notes))),
                preferences: notes(Some(&kept_in), PREFERENCES),
            };
            let letters = Letters::open(kept_in.state.join(LETTERS), console.as_ref());
            let settings = Settings::new(console, names, confirm_button);
            let account = account(&kept_in);
            let window = Window::browse(player, account, kept_in, settings, remembered, letters)?;
            (window, keyboard::BUTTONS)
        }
    };
    let listener = window
        .listener()
        .ok_or_else(|| anyhow!("the window is gone"))?;
    let follows_labels = confirm_button.is_some_and(ConfirmButton::follows_labels);
    let listener = hearth_controller::listen(buttons, follows_labels, listener)
        .context("cannot listen to the controllers")?;
    if let Some(file) = confirm_file.filter(|_| confirm_button.is_some()) {
        window.set_confirm(Confirm { file, listener });
    }
    let app = app
        .as_mut()
        .ok_or_else(|| anyhow!("the Qt application could not be created"))?;
    Ok(app.exec())
}
