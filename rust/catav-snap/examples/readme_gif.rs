//! The README's GIF: the cat asleep, woken by a key, typing "hello catav" (each key on its own
//! keyboard, with the app's pop-ups), Return, then dozing off again, so the loop is seamless.
//! Drawn as the app draws it on screen (pop-ups, the Zzz, shadows), on a light card that reads on
//! GitHub's light and dark themes. Writes numbered PNG frames; `scripts/make-readme-gif.sh` turns
//! them into the GIF.
//!
//! ```text
//! cargo run --release -q -p catav-snap --example readme_gif -- <out-dir> [fps]
//! ```

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::keyboard::demo_keys::DemoKeys;
use catav_core::keyboard::key_code::KeyCode;
use catav_draw::renderer::RenderOptions;
use catav_draw::theme::CatTheme;
use catav_snap::scenarios::{Scenario, TimedEv, key};
use catav_snap::snap::{Snapshot, run_scenario_with};
use std::path::PathBuf;
use tiny_skia::{Color, Pixmap, PixmapPaint, Transform};

/// The cat's size in points (the frame is twice that in pixels: 400 × 344).
const SIZE: f64 = 200.0;
/// Seconds without a key before the cat dozes off (the app's default is minutes).
const SLEEP_DELAY: f64 = 3.0;
/// The scene starts here, the cat already asleep (dozed off at `SLEEP_DELAY`).
const START: f64 = 7.0;
/// The text typed, and the gap before each key (a person's uneven rhythm, in seconds).
const TEXT: &str = "hello catav";
const GAPS: [f64; 11] = [
    0.9, 0.17, 0.13, 0.15, 0.2, 0.24, 0.14, 0.16, 0.12, 0.18, 0.15,
];
/// After the last key: Return, then the scene runs on until the cat is asleep again.
const RETURN_AFTER: f64 = 0.45;
const TAIL: f64 = 7.5;
/// The card behind the cat (a warm light grey, as a desktop would be).
const BACKGROUND: (u8, u8, u8) = (0xEE, 0xEB, 0xE5);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let Some(out) = args.get(1).map(PathBuf::from) else {
        eprintln!("usage: readme_gif <out-dir> [fps]");
        std::process::exit(2);
    };
    let fps: f64 = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(20.0);
    std::fs::create_dir_all(&out).expect("the output folder can be made");

    let mut events: Vec<TimedEv> = vec![];
    let mut t = START;
    for (ch, gap) in TEXT.chars().zip(GAPS) {
        t += gap;
        if let Some(code) = DemoKeys::code(ch) {
            events.extend(key(code, &ch.to_string(), t));
        }
    }
    t += RETURN_AFTER;
    events.extend(key(KeyCode::RETURN, "\r", t));
    let end = t + TAIL;

    let frames = (end - START) * fps;
    let captures: Vec<f64> = (0..frames.round() as u32)
        .map(|i| START + f64::from(i) / fps)
        .collect();
    let mut config = BrainConfig::new();
    config.set_sleep_delay(SLEEP_DELAY);
    let scenario = Scenario {
        events,
        fps: 60.0,
        config,
        theme: Some(CatTheme::INK),
        ..Scenario::new("readme", captures)
    };

    let catalog = BehaviorCatalog::standard();
    let snapshot = Snapshot::new(SIZE).expect("the size draws pixels");
    let on_screen = RenderOptions {
        on_screen: true,
        text: true,
        core_animation: false,
    };
    let shots = run_scenario_with(&scenario, CatTheme::INK, &catalog, snapshot, on_screen);
    let (r, g, b) = BACKGROUND;
    let cards: Vec<Pixmap> = shots
        .iter()
        .map(|shot| {
            let mut card = Pixmap::new(shot.image.width(), shot.image.height()).expect("same size");
            card.fill(Color::from_rgba8(r, g, b, 255));
            card.draw_pixmap(
                0,
                0,
                shot.image.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
            card
        })
        .collect();

    // The loop ends where the sleeping cat comes back closest to the first frame (it sways as it
    // breathes), searched from the point it has dozed off again, so the GIF repeats without a jump.
    let asleep_again = ((t + SLEEP_DELAY + 3.0 - START) * fps) as usize;
    let length = (asleep_again..cards.len())
        .min_by_key(|&i| difference(&cards[0], &cards[i]))
        .unwrap_or(cards.len());
    for (i, card) in cards.iter().take(length).enumerate() {
        card.save_png(out.join(format!("frame-{i:04}.png")))
            .expect("the frame can be written");
    }
    println!(
        "{length} frames, {:.1} s at {fps} fps (the loop closes at frame {length}) → {}",
        length as f64 / fps,
        out.display()
    );
}

/// The summed squared difference of two same-sized images' bytes.
fn difference(a: &Pixmap, b: &Pixmap) -> u64 {
    a.data()
        .iter()
        .zip(b.data())
        .map(|(&x, &y)| u64::from(x.abs_diff(y)).pow(2))
        .sum()
}
