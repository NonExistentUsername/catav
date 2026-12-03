//! catav-snap: the Rust catsnap. It replays catsnap's scenes (`scenarios`) through `CatSession`
//! and the Rust renderer into PNG frames named like catsnap's, or into layer op streams for the
//! Mac's Core Animation executor (`snap`), and holds the Mac's drawn frames to its own with the
//! parity metric (`compare`). `scripts/ca-parity.sh` (`make ca-parity`) runs it against the executor's
//! drawing; its own frames are frozen by `tests/snap_hashes.txt`.

pub mod compare;
pub mod scenarios;
pub mod snap;
