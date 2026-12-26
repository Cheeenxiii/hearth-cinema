//! The program: puts the parts together, and runs until the reader leaves.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, anyhow};
use clap::Parser;
use cxx_qt_lib::QGuiApplication;
use hearth_design::text_entry::Arrangement;
#[cfg(not(target_os = "android"))]
use hearth_kit::hearth;
#[cfg(target_os = "android")]
use hearth_kit_ui::android;
use hearth_kit_ui::keyboard::BUTTONS;
use hearth_kit_ui::language::{languages, speak};
use hearth_kit_ui::updates::{self, Application};
use hearth_reader_core::copies::Store;
use hearth_reader_core::drive::Drives;
use hearth_reader_core::files;
use hearth_reader_core::novel::text::Text;
use hearth_reader_core::session::Session;
use hearth_reader_core::state::{DRIVES, Preferences};
use hearth_reader_core::worker::Kept;
use tracing::{error, info};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::writer::BoxMakeWriter;

use crate::bridge;
use crate::bridge::window::{self, Window};
use crate::table::Table;

// `TRANSLATIONS`, every language of the interface, and `SOURCE`, that of its
// source text.
include!(concat!(env!("OUT_DIR"), "/translations.rs"));

#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// Shows the books of these directories in place of those of the drives.
    #[arg(value_name = "DIRECTORY")]
    directories: Vec<PathBuf>,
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
    BoxMakeWriter::new(|| android::Log(c"HearthReader"))
}

/// Hears the controllers for the window.
#[cfg(not(target_os = "android"))]
fn listen(window: &Window) -> anyhow::Result<()> {
    let listener = window
        .listener()
        .ok_or_else(|| anyhow!("the window is gone"))?;
    hearth_controller::listen(BUTTONS, !hearth::swaps_confirm(), updates::before(listener))
        .context("cannot listen to the controllers")?;
    Ok(())
}

/// Hears the remote and the controllers for the window.
#[cfg(target_os = "android")]
fn listen(window: &Window) -> anyhow::Result<()> {
    let gone = || anyhow!("the window is gone");
    android::listen(
        BUTTONS,
        updates::before(window.listener().ok_or_else(gone)?),
        None,
        updates::before_going_back(window.returner().ok_or_else(gone)?),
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

fn run(cli: Cli) -> anyhow::Result<i32> {
    bridge::init();
    window::give_memory_back();
    let mut app = QGuiApplication::new();
    let (language, translation) = interface(&languages());
    speak(language, translation);
    let directory = files::state().ok_or_else(|| anyhow!("there is no home directory"))?;
    let chosen_updates = directory.join("updates.json");
    let books = files::data().ok_or_else(|| anyhow!("there is no home directory"))?;
    let store = Store::new(books.join("books"));
    let kept = Kept::new(directory);
    let places = kept
        .places()
        .context("cannot read where the books were left")?;
    let drives = Arc::new(Drives::new(DRIVES, places));
    let preferences = Preferences {
        pairs: true,
        arrangement: Arrangement::of_locale(language),
        text: Text::default(),
    };
    let covers = files::cache().and_then(|cache| files::covers(cache.join("covers")));
    let mut session = Session::open(kept, store, covers, drives, preferences)
        .context("cannot read what was kept")?;
    #[cfg(target_os = "android")]
    session.state.limit_drives(android::access_to_drives());
    if let Some(cache) = files::cache() {
        updates::start(Application {
            name: "hearth-reader",
            title: "Hearth Reader",
            language,
            version: env!("CARGO_PKG_VERSION"),
            state: chosen_updates,
            cache: cache.join("updates"),
        })
        .context("cannot start a thread")?;
    }
    if updates::are_offered() {
        session.state.offer_updates(updates::show);
    }
    let window = Window::open(Table::new(session), cli.directories)?;
    info!("the window is open");
    listen(&window)?;
    let app = app
        .as_mut()
        .ok_or_else(|| anyhow!("the Qt application could not be created"))?;
    Ok(app.exec())
}
