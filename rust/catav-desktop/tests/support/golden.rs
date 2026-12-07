//! The windows' golden PNGs (`tests/golden/ui/`), shared by the UI tests: a frame matches its PNG
//! within 1/255 a channel on 99.9 % of the pixels (GL and the CPU raster differ by at most that,
//! spike §1). `CATAV_RECORD_UI=1` records the PNGs again. A frame that doesn't match is kept in
//! the build's scratch folder (`target/tmp/ui-actual/`), which CI uploads when the goldens fail.

use std::path::PathBuf;
use tiny_skia::Pixmap;

/// Whether this run records the PNGs rather than checking them.
pub fn recording() -> bool {
    std::env::var("CATAV_RECORD_UI").is_ok_and(|v| v == "1")
}

/// The golden PNG `name`.
pub fn path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/ui")
        .join(name)
}

/// Checks `shot` against the golden PNG `name` (or records it): opaque, the PNG's size, within
/// 1/255 a channel on 99.9 % of the pixels.
pub fn check(name: &str, shot: &Pixmap) {
    assert!(
        shot.data().chunks_exact(4).all(|p| p[3] == 255),
        "{name}: the frame isn't opaque"
    );
    let path = path(name);
    if recording() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        shot.save_png(&path).unwrap();
        return;
    }
    let want = Pixmap::load_png(&path)
        .unwrap_or_else(|e| panic!("{}: {e} (record with CATAV_RECORD_UI=1)", path.display()));
    if (shot.width(), shot.height()) != (want.width(), want.height()) {
        keep(name, shot);
        panic!(
            "{name}: {}x{} px, the golden {}x{}",
            shot.width(),
            shot.height(),
            want.width(),
            want.height()
        );
    }
    let total = want.data().len() / 4;
    let (mut off, mut worst) = (0, 0);
    for (a, b) in shot.data().chunks_exact(4).zip(want.data().chunks_exact(4)) {
        let d = a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap();
        worst = worst.max(d);
        if d > 1 {
            off += 1;
        }
    }
    if off * 1000 > total {
        keep(name, shot);
        panic!("{name}: {off} of {total} pixels differ by more than 1/255 (worst {worst}/255)");
    }
}

/// Keeps a frame that didn't match, for a look.
fn keep(name: &str, shot: &Pixmap) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("ui-actual");
    if std::fs::create_dir_all(&dir).is_ok() && shot.save_png(dir.join(name)).is_ok() {
        eprintln!("{name}: this run's frame is {}", dir.join(name).display());
    }
}
