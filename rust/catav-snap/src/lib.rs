//! catav-snap: the Rust catsnap. It replays catsnap's scenes (`scenarios`) through `CatSession`
//! and the Rust renderer into PNG frames named like catsnap's, or into layer op streams for the
//! Mac's Core Animation executor (`snap`), and holds frames to the Swift frames with the parity
//! metric (`compare`). `scripts/snap-parity.sh` runs both sides, `scripts/ca-parity.sh` the
//! Swift side against the executor's drawing; `review` makes sheets of a run for a person to
//! look over.

pub mod compare;
pub mod review;
pub mod scenarios;
pub mod snap;
