//! hearth-cinema: shows films and series over the whole screen, and plays
//! them, driven with a controller.

// Windows would open a console with it.
#![windows_subsystem = "windows"]

use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    if hearth_cinema::app::main(env::args_os()) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
