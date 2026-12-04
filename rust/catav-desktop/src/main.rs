//! `catav-desktop [--probe <preset> [--seconds N] [--screenshot file.png]]`. On Windows a
//! Windows-subsystem program: no console window; the probe's and the usage's text go to the
//! console it was started from (`console::attach_parent_console`).
//!
//! One cat a person: a launch while another runs asks that one to show its cat and ends with 0
//! (`instance`). The probe doesn't take part.

#![cfg_attr(windows, windows_subsystem = "windows")]

use catav_desktop::console::attach_parent_console;
use catav_desktop::probe::{Command, USAGE, parse_args};
use std::process::ExitCode;

fn main() -> ExitCode {
    let command = match parse_args(std::env::args().skip(1)) {
        Ok(Command::Help) => {
            attach_parent_console();
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Ok(command) => command,
        Err(e) => {
            attach_parent_console();
            eprintln!("catav-desktop: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if matches!(command, Command::Probe(_)) {
        attach_parent_console();
    }
    run(command)
}

#[cfg(any(windows, target_os = "linux"))]
fn run(command: Command) -> ExitCode {
    use catav_desktop::instance::{Claim, claim, instance_name, user_name};
    let instance = match command {
        Command::Run => match claim(&instance_name(&user_name(), cfg!(windows))) {
            Claim::First(listener) => Some(listener),
            Claim::Signalled => return ExitCode::SUCCESS,
            Claim::Unavailable(why) => {
                eprintln!("catav-desktop: no single instance ({why}); running anyway");
                None
            }
        },
        Command::Probe(_) | Command::Help => None,
    };
    match catav_desktop::app::run(command, instance) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            attach_parent_console();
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
