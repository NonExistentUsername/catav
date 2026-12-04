//! `catav-desktop [--probe <preset> [--seconds N] [--screenshot file.png]]`.

use catav_desktop::probe::{Command, USAGE, parse_args};
use std::process::ExitCode;

fn main() -> ExitCode {
    let command = match parse_args(std::env::args().skip(1)) {
        Ok(Command::Help) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Ok(command) => command,
        Err(e) => {
            eprintln!("catav-desktop: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    run(command)
}

#[cfg(any(windows, target_os = "linux"))]
fn run(command: Command) -> ExitCode {
    match catav_desktop::app::run(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("catav-desktop: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn run(_command: Command) -> ExitCode {
    eprintln!("catav-desktop runs on Windows and Linux; the Mac has Catav.app");
    ExitCode::FAILURE
}
