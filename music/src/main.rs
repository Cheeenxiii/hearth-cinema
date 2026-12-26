//! The hearth-music program: see [`hearth_music::app`].

use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    if hearth_music::app::main(env::args_os()) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
