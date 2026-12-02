//! The theme parts of `CatKitTests/RendererTests.swift` (`themeChangeRecolorsFur`, as palette
//! values) and the 14 themes catsnap's `gallery` builds (`Scenarios.galleryThemes`).

use catav_draw::color::RGBA;
use catav_draw::theme::{Accessory, CatTheme, EyeColor, FurColor, KeyboardFinish};

#[test]
fn theme_change_recolors_fur() {
    let ink = CatTheme::default().palette();
    let ginger = CatTheme {
        fur: FurColor::Ginger,
        ..CatTheme::default()
    }
    .palette();
    assert_eq!(ink.fur, RGBA::hex(0x1F1F22, 1.0));
    assert_eq!(ginger.fur, RGBA::hex(0xE39A5E, 1.0));
    assert!(ginger.has_muzzle && ginger.has_stripes && !ginger.has_patches);
    assert!(!ink.has_muzzle);
}

fn gallery_themes() -> Vec<(String, CatTheme)> {
    let mut out = Vec::new();
    for fur in FurColor::ALL {
        out.push((
            fur.display_name().to_string(),
            CatTheme {
                fur,
                ..CatTheme::default()
            },
        ));
    }
    for accessory in Accessory::ALL {
        if accessory != Accessory::None {
            out.push((
                accessory.display_name().to_string(),
                CatTheme {
                    accessory,
                    ..CatTheme::default()
                },
            ));
        }
    }
    for eyes in EyeColor::ALL {
        if eyes != EyeColor::Gold {
            out.push((
                format!("{} eyes", eyes.display_name()),
                CatTheme {
                    eyes,
                    ..CatTheme::default()
                },
            ));
        }
    }
    for keyboard in KeyboardFinish::ALL {
        if keyboard != KeyboardFinish::SpaceGray {
            out.push((
                keyboard.display_name().to_string(),
                CatTheme {
                    fur: FurColor::Ginger,
                    keyboard,
                    ..CatTheme::default()
                },
            ));
        }
    }
    out
}

#[test]
fn gallery_themes_exist() {
    let names: Vec<String> = gallery_themes().into_iter().map(|(n, _)| n).collect();
    assert_eq!(
        names,
        [
            "Ink",
            "Smoke",
            "Ginger",
            "Snow",
            "Calico",
            "Headphones",
            "Scarf",
            "Bow Tie",
            "Glasses",
            "Green eyes",
            "Blue eyes",
            "Copper eyes",
            "Silver",
            "Midnight"
        ]
    );
}

#[test]
fn gray_converts_cgs_generic_gray_to_srgb() {
    assert_eq!(RGBA::gray(0.0, 0.5), RGBA::white(0.0, 0.5));
    assert_eq!(RGBA::gray(1.0, 1.0), RGBA::white(1.0, 1.0));
    // Generic Gray is γ 1.8: CG converts 0.95 to sRGB 0.960185 (245/255). The whole curve is
    // pinned against CG in tests/primitives.rs (`gray_matches_core_graphics`).
    let g = RGBA::gray(0.95, 0.3);
    assert!((g.r - 0.960_185).abs() < 1e-5, "{}", g.r);
    assert_eq!((g.r, g.g, g.b, g.a), (g.r, g.r, g.r, 0.3));
}

#[test]
fn night_dims_toward_black_but_eyes_stay() {
    let p = CatTheme::default().palette();
    let d = p.dimmed(0.5);
    assert!(d.kb_key.r < p.kb_key.r && d.fur.a == p.fur.a);
    assert_eq!(d.iris, p.iris);
    assert_eq!(d.key_down, p.key_down);
    assert_eq!(p.dimmed(0.0), p);
}

#[test]
fn accessories_and_contrast_recolor() {
    let t = |accessory, fur| CatTheme {
        accessory,
        fur,
        ..CatTheme::default()
    };
    assert_eq!(
        t(Accessory::Glasses, FurColor::Ink)
            .palette()
            .accessory_main,
        RGBA::hex(0xD1D1D6, 1.0)
    );
    assert_eq!(
        t(Accessory::Glasses, FurColor::Snow)
            .palette()
            .accessory_main,
        RGBA::hex(0x2C2C2E, 1.0)
    );
    let hi = CatTheme {
        increase_contrast: true,
        ..CatTheme::default()
    };
    assert!((hi.palette().rim_top.a - 0.32 * 2.2).abs() < 1e-12);
}

#[test]
fn raw_values_are_swifts() {
    let furs: Vec<&str> = FurColor::ALL.iter().map(|f| f.raw_value()).collect();
    assert_eq!(furs, ["ink", "smoke", "ginger", "snow", "calico"]);
    let eyes: Vec<&str> = EyeColor::ALL.iter().map(|e| e.raw_value()).collect();
    assert_eq!(eyes, ["gold", "green", "blue", "copper"]);
    let accessories: Vec<&str> = Accessory::ALL.iter().map(|a| a.raw_value()).collect();
    assert_eq!(
        accessories,
        ["none", "headphones", "scarf", "bowTie", "glasses"]
    );
    let keyboards: Vec<&str> = KeyboardFinish::ALL.iter().map(|k| k.raw_value()).collect();
    assert_eq!(keyboards, ["spaceGray", "silver", "midnight"]);
    for f in FurColor::ALL {
        assert_eq!(FurColor::from_raw_value(f.raw_value()), Some(f));
    }
    assert_eq!(Accessory::from_raw_value("bowTie"), Some(Accessory::BowTie));
    assert_eq!(KeyboardFinish::from_raw_value("Silver"), None);
    assert_eq!(EyeColor::from_raw_value(""), None);
}
