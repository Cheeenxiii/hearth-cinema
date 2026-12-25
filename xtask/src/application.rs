//! The applications that this repository makes.

use std::path::{Path, PathBuf};

use clap::ValueEnum;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Application {
    #[value(name = "hearth-cinema")]
    Cinema,
    #[value(name = "hearth-reader")]
    Reader,
}

impl Application {
    pub fn name(self) -> &'static str {
        match self {
            Self::Cinema => "hearth-cinema",
            Self::Reader => "hearth-reader",
        }
    }

    pub fn directory(self, root: &Path) -> PathBuf {
        match self {
            Self::Cinema => root.to_owned(),
            Self::Reader => root.join("reader"),
        }
    }

    /// What its programs hold that others made, with their licences.
    pub fn assets(self, root: &Path) -> PathBuf {
        match self {
            Self::Cinema => root.join("assets"),
            Self::Reader => root.join("reader/core/assets"),
        }
    }

    /// The programs that it starts, which it looks for beside its own.
    pub fn helpers(self) -> &'static [&'static str] {
        match self {
            Self::Cinema => &[],
            Self::Reader => &["hearth-reader-pdf"],
        }
    }
}
