//! hearth-reader-kindle: shows comics and novels on the screen of a Kindle.

#[cfg(all(target_os = "linux", target_arch = "arm"))]
mod run {
    use std::env;
    use std::path::PathBuf;
    use std::sync::{Arc, mpsc};

    use anyhow::{Context, anyhow};
    use clap::Parser;
    use hearth_reader_kindle::app::{self, App, Happening};
    use hearth_reader_kindle::device::Tell;
    use hearth_reader_kindle::kindle::Kindle;
    use hearth_reader_kindle::words::Language;

    #[derive(Debug, Parser)]
    #[command(version, about)]
    struct Cli {
        /// Where the places of the reader, the account and the downloads are kept.
        #[arg(long)]
        kept: PathBuf,
        /// Shows the books of these directories.
        #[arg(value_name = "DIRECTORY", required = true)]
        directories: Vec<PathBuf>,
    }

    pub fn run() -> anyhow::Result<()> {
        let cli = Cli::parse();
        let locale = env::var("LANG").unwrap_or_default();
        let (tell, happenings) = mpsc::channel();
        let session = app::open(&cli.kept, &locale)?;
        let events = tell.clone();
        // Once the application has ended, nobody waits for them any more.
        let hear: Tell = Arc::new(move |event| {
            events.send(Happening::Device(event)).ok();
        });
        let device = Kindle::open(&hear).context("cannot take the screen")?;
        let words = Language::of_locale(&locale).words();
        App::start(device, words, session, cli.directories, &tell)?
            .run(&happenings)
            .map_err(|error| anyhow!(error).context("the screen shows nothing any more"))
    }
}

#[cfg(all(target_os = "linux", target_arch = "arm"))]
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;

    use tracing_subscriber::EnvFilter;

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();
    match run::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(all(target_os = "linux", target_arch = "arm")))]
fn main() {
    eprintln!("hearth-reader-kindle only runs on a Kindle");
}
