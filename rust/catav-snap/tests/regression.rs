//! Regression hashes: every scene catav-snap renders (`catav-snap --list`: the named scenes, each
//! activity, each preview) at 140 pt, drawn as for parity (`on_screen: false`) but without text,
//! each frame's pixels hashed and held to `tests/snap_hashes.txt`. Parity holds the frames near the
//! Mac's Core Animation drawing; this holds them to themselves, bit for bit, so a change that moves
//! any pixel shows here even when it stays within the metric.
//!
//! Text is left out because its glyphs come from the Mac's own font files, which a system update
//! may change. Like the golden traces' exact comparison it runs on macOS only: the pixels go
//! through the platform's libm.
//!
//! **Re-recording:** `CATAV_RECORD_SNAPS=1 cargo test -p catav-snap --test regression` writes the
//! hashes of what is drawn now. That is legitimate only when a change is meant to move pixels
//! (the renderer fixed or improved, a prop redrawn, a scene changed) and `make ca-parity`
//! still passes with it: then commit the new hashes with the change and say why in its message.
//! A hash that changes when no pixel was meant to is a regression or nondeterminism to find,
//! never a reason to re-record.
#![cfg(target_os = "macos")]

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_draw::renderer::RenderOptions;
use catav_draw::theme::CatTheme;
use catav_snap::scenarios;
use catav_snap::snap::{self, Frame, Snapshot};
use std::collections::BTreeMap;
use std::path::PathBuf;

const OPTIONS: RenderOptions = RenderOptions {
    on_screen: false,
    text: false,
    core_animation: false,
};

const SIZE: f64 = 140.0;

fn hashes_file() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/snap_hashes.txt")
}

/// FNV-1a (64-bit) over the frame's size and premultiplied pixels.
fn hash(frame: &Frame) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let size = [frame.image.width(), frame.image.height()];
    for b in size
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .chain(frame.image.data().iter().copied())
    {
        h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// One scene's frames, named as catav-snap names its files (`action-wave-01`, …).
fn render(name: &str, catalog: &std::sync::Arc<BehaviorCatalog>) -> Vec<(String, u64)> {
    let snapshot = Snapshot::new(SIZE).unwrap();
    let frames = match name.strip_prefix("preview:") {
        Some(preview) => {
            let player = snap::preview_player(preview, catalog).unwrap();
            snap::run_preview_with(player, CatTheme::INK, catalog, snapshot, OPTIONS).0
        }
        None => {
            let sc = scenarios::named(name, catalog).unwrap();
            snap::run_scenario_with(&sc, CatTheme::INK, catalog, snapshot, OPTIONS)
        }
    };
    frames
        .iter()
        .enumerate()
        .map(|(i, f)| (format!("{}-{:02}", snap::safe(name), i + 1), hash(f)))
        .collect()
}

/// Every frame's hash, the scenes spread over the machine's cores.
fn render_all() -> BTreeMap<String, u64> {
    let catalog = BehaviorCatalog::standard();
    let names = scenarios::list(&catalog);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut out = BTreeMap::new();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let catalog = BehaviorCatalog::standard();
                    let mut mine = vec![];
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(name) = names.get(i) else {
                            break;
                        };
                        mine.extend(render(name, &catalog));
                    }
                    mine
                })
            })
            .collect();
        for w in workers {
            out.extend(w.join().unwrap());
        }
    });
    out
}

fn read_hashes() -> BTreeMap<String, u64> {
    let text = std::fs::read_to_string(hashes_file()).unwrap_or_default();
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let (name, h) = l.split_once(' ').unwrap();
            (name.to_string(), u64::from_str_radix(h.trim(), 16).unwrap())
        })
        .collect()
}

fn write_hashes(hashes: &BTreeMap<String, u64>) {
    let mut s = String::from(
        "# catav-snap's frames at 140 pt, drawn for parity without text: FNV-1a of each frame's\n\
         # size and pixels. Held by tests/regression.rs; re-recorded with CATAV_RECORD_SNAPS=1 only\n\
         # when a change is meant to move pixels and `make ca-parity` still passes (see the test).\n",
    );
    for (name, h) in hashes {
        s.push_str(&format!("{name} {h:016x}\n"));
    }
    std::fs::write(hashes_file(), s).unwrap();
}

#[test]
fn every_frame_is_drawn_as_recorded() {
    let now = render_all();
    assert!(now.len() > 1000, "{} frames", now.len());
    if std::env::var("CATAV_RECORD_SNAPS").as_deref() == Ok("1") {
        write_hashes(&now);
        return;
    }
    let recorded = read_hashes();
    let mut changed = vec![];
    for (name, h) in &now {
        match recorded.get(name) {
            Some(r) if r == h => {}
            Some(_) => changed.push(format!("{name}: pixels changed")),
            None => changed.push(format!("{name}: not recorded")),
        }
    }
    for name in recorded.keys().filter(|n| !now.contains_key(*n)) {
        changed.push(format!("{name}: recorded but no longer drawn"));
    }
    assert!(
        changed.is_empty(),
        "{} of {} frames differ from tests/snap_hashes.txt (first: {:?}). If the change is meant \
         to move pixels and `make ca-parity` passes, re-record with CATAV_RECORD_SNAPS=1 (see \
         this test's doc); otherwise find what moved them.",
        changed.len(),
        now.len(),
        &changed[..changed.len().min(8)]
    );
}

/// Two renders of the same scene hash alike: the hashes can pin the frames.
#[test]
fn frames_hash_the_same_every_time() {
    let catalog = BehaviorCatalog::standard();
    for name in ["typing", "preview:newYear.garland"] {
        assert_eq!(render(name, &catalog), render(name, &catalog), "{name}");
    }
}
