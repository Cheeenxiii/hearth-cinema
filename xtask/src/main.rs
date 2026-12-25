//! Developer tasks, run as `cargo xtask <command>`.

use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand, ValueEnum};

mod application;
mod bundle;

use application::Application;
use bundle::android::Abi;

#[derive(Parser)]
#[command(about = "Developer tasks of the applications")]
struct Cli {
    #[command(subcommand)]
    command: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Extract the strings of the interface, and check its translations.
    #[command(subcommand)]
    Translations(Translations),
    /// Put the program, built for release, in a directory with all that a
    /// system may lack.
    #[command(subcommand)]
    Bundle(Bundle),
}

#[derive(Subcommand)]
enum Bundle {
    Android {
        application: Application,
        /// The architectures of the package.
        #[arg(long, required = true)]
        abi: Vec<Abi>,
        /// Where `packaging/android/dependencies.sh` installed what it built, in
        /// a directory for each architecture.
        #[arg(long)]
        dependencies: PathBuf,
        /// What `packaging/android/toolchain.sh` made.
        #[arg(long)]
        toolchain: PathBuf,
        /// The directory to make.
        directory: PathBuf,
    },
    Kindle {
        /// What `packaging/kindle/dependencies.sh` made.
        #[arg(long)]
        fbink: PathBuf,
        /// The directory to make.
        directory: PathBuf,
    },
    Linux {
        application: Application,
        /// Where `packaging/linux/dependencies.sh` installed what it built.
        #[arg(long)]
        dependencies: PathBuf,
        /// The directory to make.
        directory: PathBuf,
    },
    Windows {
        /// Where `packaging/windows/dependencies.sh` installed what it built.
        #[arg(long)]
        dependencies: PathBuf,
        /// The directory of llvm-mingw.
        #[arg(long)]
        toolchain: PathBuf,
        /// The directory to make.
        directory: PathBuf,
    },
}

#[derive(Subcommand)]
enum Translations {
    /// Add the new strings to the translation files, to translate by hand,
    /// and drop those the interface no longer has.
    Update,
    /// Check that the files hold the strings of the interface, all translated.
    Check,
}

fn main() -> anyhow::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    match Cli::parse().command {
        Task::Translations(task) => {
            let run = match task {
                Translations::Update => hearth_linguist::update,
                Translations::Check => hearth_linguist::check,
            };
            run(&root.join("kit-ui"), "hearth-kit-ui")?;
            let mut applications = Application::value_variants().iter();
            applications.try_for_each(|it| run(&it.directory(&root), it.name()))
        }
        Task::Bundle(Bundle::Android {
            application,
            abi,
            dependencies,
            toolchain,
            directory,
        }) => bundle::android::make(
            &root,
            application,
            &abi,
            &dependencies,
            &toolchain,
            &directory,
        ),
        Task::Bundle(Bundle::Kindle { fbink, directory }) => {
            bundle::kindle::make(&root, &fbink, &directory)
        }
        Task::Bundle(Bundle::Linux {
            application,
            dependencies,
            directory,
        }) => bundle::linux::make(&root, application, &dependencies, &directory),
        Task::Bundle(Bundle::Windows {
            dependencies,
            toolchain,
            directory,
        }) => bundle::windows::make(&root, &dependencies, &toolchain, &directory),
    }
}
