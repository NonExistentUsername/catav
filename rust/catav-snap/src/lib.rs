//! catav-snap: the Rust catsnap. It replays catsnap's scenes (`scenarios`) through `CatSession`
//! and the Rust renderer into PNG frames named like catsnap's (`snap`), and holds them to the
//! Swift frames with the parity metric (`compare`). `scripts/snap-parity.sh` runs both sides;
//! `review` makes sheets of a run for a person to look over.

pub mod compare;
pub mod review;
pub mod scenarios;
pub mod snap;
