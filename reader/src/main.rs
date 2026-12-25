//! The hearth-reader program: see [`hearth_reader::app`].

use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    if hearth_reader::app::main(env::args_os()) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
