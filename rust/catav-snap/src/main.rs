//! `catsnap/main.swift`'s entry point, plus `compare`.
//!
//! ```text
//! catav-snap --scenario <name> [--size <pt>] [--theme fur:eyes:accessory:keyboard] [--out <dir>]
//! catav-snap --scenario <name> [--size <pt>] [--theme …] --ops <dir>
//! catav-snap --list
//! catav-snap --list-gallery
//! catav-snap compare <swift_dir> <rust_dir> [--diff <dir>] [--known <list> --size <pt>]
//! catav-snap review [--parity <dir>] [--size <pt>] [--out <dir>]
//! ```

use catav_snap::{compare, review, snap::Snap};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("compare") => std::process::exit(compare::run(&args[2..])),
        Some("review") => std::process::exit(review::run(&args[2..])),
        _ => {}
    }
    if let Err(e) = Snap::new(&args).run() {
        eprintln!("catav-snap: {e}");
        std::process::exit(e.exit_code());
    }
}
