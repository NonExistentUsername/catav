//! `CatKit/Render/CatTheme.swift`: the look options and the palette they resolve to. A theme's
//! JSON is Swift's `Codable` form (what Catav 1.0.0 stored in `catav.theme`): every key, the
//! options as their raw values, `{"fur","eyes","accessory","keyboard","increaseContrast"}`.

use crate::color::RGBA;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FurColor {
    Ink,
    Smoke,
    Ginger,
    Snow,
    Calico,
}

impl FurColor {
    pub const ALL: [FurColor; 5] = [
        FurColor::Ink,
        FurColor::Smoke,
        FurColor::Ginger,
        FurColor::Snow,
        FurColor::Calico,
    ];

    /// Swift's `rawValue`: the case's name.
    pub fn raw_value(self) -> &'static str {
        match self {
            FurColor::Ink => "ink",
            FurColor::Smoke => "smoke",
            FurColor::Ginger => "ginger",
            FurColor::Snow => "snow",
            FurColor::Calico => "calico",
        }
    }

    /// Swift's `init(rawValue:)`.
    pub fn from_raw_value(raw: &str) -> Option<FurColor> {
        FurColor::ALL.into_iter().find(|c| c.raw_value() == raw)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            FurColor::Ink => "Ink",
            FurColor::Smoke => "Smoke",
            FurColor::Ginger => "Ginger",
            FurColor::Snow => "Snow",
            FurColor::Calico => "Calico",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EyeColor {
    Gold,
    Green,
    Blue,
    Copper,
}

impl EyeColor {
    pub const ALL: [EyeColor; 4] = [
        EyeColor::Gold,
        EyeColor::Green,
        EyeColor::Blue,
        EyeColor::Copper,
    ];

    /// Swift's `rawValue`: the case's name.
    pub fn raw_value(self) -> &'static str {
        match self {
            EyeColor::Gold => "gold",
            EyeColor::Green => "green",
            EyeColor::Blue => "blue",
            EyeColor::Copper => "copper",
        }
    }

    /// Swift's `init(rawValue:)`.
    pub fn from_raw_value(raw: &str) -> Option<EyeColor> {
        EyeColor::ALL.into_iter().find(|c| c.raw_value() == raw)
    }

    /// Swift: `rawValue.capitalized`.
    pub fn display_name(self) -> &'static str {
        match self {
            EyeColor::Gold => "Gold",
            EyeColor::Green => "Green",
            EyeColor::Blue => "Blue",
            EyeColor::Copper => "Copper",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Accessory {
    None,
    Headphones,
    Scarf,
    BowTie,
    Glasses,
}

impl Accessory {
    pub const ALL: [Accessory; 5] = [
        Accessory::None,
        Accessory::Headphones,
        Accessory::Scarf,
        Accessory::BowTie,
        Accessory::Glasses,
    ];

    /// Swift's `rawValue`: the case's name.
    pub fn raw_value(self) -> &'static str {
        match self {
            Accessory::None => "none",
            Accessory::Headphones => "headphones",
            Accessory::Scarf => "scarf",
            Accessory::BowTie => "bowTie",
            Accessory::Glasses => "glasses",
        }
    }

    /// Swift's `init(rawValue:)`.
    pub fn from_raw_value(raw: &str) -> Option<Accessory> {
        Accessory::ALL.into_iter().find(|c| c.raw_value() == raw)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Accessory::None => "None",
            Accessory::Headphones => "Headphones",
            Accessory::Scarf => "Scarf",
            Accessory::BowTie => "Bow Tie",
            Accessory::Glasses => "Glasses",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyboardFinish {
    SpaceGray,
    Silver,
    Midnight,
}

impl KeyboardFinish {
    pub const ALL: [KeyboardFinish; 3] = [
        KeyboardFinish::SpaceGray,
        KeyboardFinish::Silver,
        KeyboardFinish::Midnight,
    ];

    /// Swift's `rawValue`: the case's name.
    pub fn raw_value(self) -> &'static str {
        match self {
            KeyboardFinish::SpaceGray => "spaceGray",
            KeyboardFinish::Silver => "silver",
            KeyboardFinish::Midnight => "midnight",
        }
    }

    /// Swift's `init(rawValue:)`.
    pub fn from_raw_value(raw: &str) -> Option<KeyboardFinish> {
        KeyboardFinish::ALL
            .into_iter()
            .find(|c| c.raw_value() == raw)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            KeyboardFinish::SpaceGray => "Space Gray",
            KeyboardFinish::Silver => "Silver",
            KeyboardFinish::Midnight => "Midnight",
        }
    }
}

/// Every color the renderer uses, resolved from a theme.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CatPalette {
    pub fur: RGBA,
    pub fur_shade: RGBA,
    pub ear_inner: RGBA,
    pub muzzle: RGBA,
    pub stripe: RGBA,
    pub patch_a: RGBA,
    pub patch_b: RGBA,
    pub iris: RGBA,
    pub pupil: RGBA,
    pub glint: RGBA,
    pub lid_line: RGBA,
    pub nose: RGBA,
    pub mouth: RGBA,
    pub mouth_inside: RGBA,
    pub tongue: RGBA,
    pub whisker: RGBA,
    pub toe: RGBA,
    pub kb_body: RGBA,
    pub kb_edge: RGBA,
    pub kb_lip: RGBA,
    pub kb_key: RGBA,
    pub kb_key_edge: RGBA,
    pub kb_label: RGBA,
    pub key_down: RGBA,
    pub key_down_label: RGBA,
    pub popup_fill: RGBA,
    pub popup_text: RGBA,
    pub zzz: RGBA,
    pub shadow: RGBA,
    pub accessory_main: RGBA,
    pub accessory_accent: RGBA,
    /// Dark edge on the lower side of forelegs and paws.
    pub arm_edge: RGBA,
    /// Outline for paws raised over the face/body (must read against fur).
    pub raised_edge: RGBA,
    /// The one interior line kept: the chin over the chest.
    pub chin_line: RGBA,
    /// Directional rim light (top-left bright → bottom-right faint) and upper-lid edge.
    pub rim_top: RGBA,
    pub rim_bottom: RGBA,
    pub lid_edge: RGBA,
    /// Soft volume: top light and bottom shade overlays on head and body.
    pub volume_light: RGBA,
    pub volume_shade: RGBA,
    pub has_muzzle: bool,
    pub has_stripes: bool,
    pub has_patches: bool,
}

impl CatPalette {
    /// The palette at night: the fur, the face's details and the keyboard toward black by `n`; the
    /// eyes, pressed keys, pop-ups and the Zzz keep their colors.
    pub fn dimmed(&self, n: f64) -> CatPalette {
        if n <= 0.0 {
            return *self;
        }
        let mut p = *self;
        let black = RGBA::white(0.0, 1.0);
        let dim = |c: RGBA| {
            let mut d = RGBA::mix(c, black, n);
            d.a = c.a;
            d
        };
        p.fur = dim(self.fur);
        p.fur_shade = dim(self.fur_shade);
        p.ear_inner = dim(self.ear_inner);
        p.muzzle = dim(self.muzzle);
        p.stripe = dim(self.stripe);
        p.patch_a = dim(self.patch_a);
        p.patch_b = dim(self.patch_b);
        p.nose = dim(self.nose);
        p.mouth = dim(self.mouth);
        p.mouth_inside = dim(self.mouth_inside);
        p.tongue = dim(self.tongue);
        p.whisker = dim(self.whisker);
        p.toe = dim(self.toe);
        p.kb_body = dim(self.kb_body);
        p.kb_edge = dim(self.kb_edge);
        p.kb_lip = dim(self.kb_lip);
        p.kb_key = dim(self.kb_key);
        p.kb_key_edge = dim(self.kb_key_edge);
        p.kb_label = dim(self.kb_label);
        p.accessory_main = dim(self.accessory_main);
        p.accessory_accent = dim(self.accessory_accent);
        p.arm_edge = dim(self.arm_edge);
        p.raised_edge = dim(self.raised_edge);
        p.chin_line = dim(self.chin_line);
        p.rim_top = dim(self.rim_top);
        p.rim_bottom = dim(self.rim_bottom);
        p.lid_edge = dim(self.lid_edge);
        p.volume_light = dim(self.volume_light);
        p.volume_shade = dim(self.volume_shade);
        p
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatTheme {
    pub fur: FurColor,
    pub eyes: EyeColor,
    pub accessory: Accessory,
    pub keyboard: KeyboardFinish,
    pub increase_contrast: bool,
}

impl Default for CatTheme {
    /// The default "Ink" cat: black fur, gold eyes, space-gray keyboard.
    fn default() -> CatTheme {
        CatTheme {
            fur: FurColor::Ink,
            eyes: EyeColor::Gold,
            accessory: Accessory::None,
            keyboard: KeyboardFinish::SpaceGray,
            increase_contrast: false,
        }
    }
}

fn h(hex: u32) -> RGBA {
    RGBA::hex(hex, 1.0)
}

fn ha(hex: u32, alpha: f64) -> RGBA {
    RGBA::hex(hex, alpha)
}

fn w(white: f64, alpha: f64) -> RGBA {
    RGBA::white(white, alpha)
}

impl CatTheme {
    /// Swift's `CatTheme.ink`.
    pub const INK: CatTheme = CatTheme {
        fur: FurColor::Ink,
        eyes: EyeColor::Gold,
        accessory: Accessory::None,
        keyboard: KeyboardFinish::SpaceGray,
        increase_contrast: false,
    };

    pub fn palette(&self) -> CatPalette {
        let iris = match self.eyes {
            EyeColor::Gold => h(0xE9D85A),
            EyeColor::Green => h(0x9CCF6A),
            EyeColor::Blue => h(0x86BDF2),
            EyeColor::Copper => h(0xDB8F45),
        };
        let boost = if self.increase_contrast { 2.2 } else { 1.0 };

        let mut p = CatPalette {
            fur: h(0x1F1F22),
            fur_shade: h(0x17171A),
            ear_inner: h(0x3B3036),
            muzzle: h(0x1F1F22),
            stripe: h(0x1F1F22),
            patch_a: h(0x1F1F22),
            patch_b: h(0x1F1F22),
            iris,
            pupil: h(0x141416),
            glint: ha(0xFFFFFF, 0.95),
            lid_line: h(0x8E8E93),
            nose: h(0x4A3A40),
            mouth: h(0x5A5A60),
            mouth_inside: h(0x2A171C),
            tongue: h(0xE07A86),
            whisker: w(1.0, 0.38),
            toe: w(1.0, 0.18),
            kb_body: h(0x333336),
            kb_edge: w(1.0, 0.10),
            kb_lip: h(0x1E1E20),
            kb_key: h(0x48484B),
            kb_key_edge: w(0.0, 0.30),
            kb_label: ha(0xEBEBF0, 0.7),
            key_down: iris,
            key_down_label: h(0x1C1C1E),
            popup_fill: iris,
            popup_text: h(0x1C1C1E),
            zzz: w(1.0, 0.75),
            shadow: w(0.0, 0.22),
            accessory_main: h(0x2C2C2E),
            accessory_accent: iris,
            arm_edge: h(0x0B0B0D),
            raised_edge: w(1.0, 0.30),
            chin_line: h(0x101012),
            rim_top: w(1.0, 0.32 * boost),
            rim_bottom: w(1.0, 0.06 * boost),
            lid_edge: w(1.0, 0.22),
            volume_light: w(1.0, 0.05),
            volume_shade: w(0.0, 0.16),
            has_muzzle: false,
            has_stripes: false,
            has_patches: false,
        };

        match self.fur {
            FurColor::Ink => {}
            FurColor::Smoke => {
                p.fur = h(0x6B6E76);
                p.fur_shade = h(0x5C5F66);
                p.arm_edge = h(0x4A4D54);
                p.chin_line = h(0x4A4D54);
                p.lid_edge = w(1.0, 0.28);
                p.raised_edge = w(1.0, 0.38);
                p.ear_inner = h(0x8F7C84);
                p.nose = h(0x8E6F78);
                p.mouth = h(0x45474D);
                p.whisker = w(1.0, 0.55);
                p.lid_line = h(0x3A3B40);
                p.toe = w(0.0, 0.18);
            }
            FurColor::Ginger => {
                p.fur = h(0xE39A5E);
                p.fur_shade = h(0xCF8650);
                p.arm_edge = h(0xB06A36);
                p.chin_line = h(0xB06A36);
                p.lid_edge = ha(0x6B3F2A, 0.6);
                p.raised_edge = h(0x9A5A30);
                p.volume_shade = w(0.0, 0.10);
                p.ear_inner = h(0xF2B2A6);
                p.muzzle = h(0xFFF3E6);
                p.stripe = h(0xC4723C);
                p.nose = h(0xE98C8C);
                p.mouth = h(0x6B3F2A);
                p.whisker = w(1.0, 0.75);
                p.lid_line = h(0x6B3F2A);
                p.toe = ha(0x9A5A30, 0.35);
                p.has_muzzle = true;
                p.has_stripes = true;
            }
            FurColor::Snow => {
                p.fur = h(0xF4F2EF);
                p.fur_shade = h(0xE3E0DB);
                p.arm_edge = h(0xCEC8C0);
                p.chin_line = h(0xCEC8C0);
                p.lid_edge = ha(0x6E6E73, 0.6);
                p.raised_edge = h(0xBDB5AA);
                p.rim_top = w(0.0, 0.16 * boost);
                p.rim_bottom = w(0.0, 0.22 * boost);
                p.zzz = h(0x8E8E93);
                p.volume_shade = w(0.0, 0.07);
                p.ear_inner = h(0xF4B9B4);
                p.nose = h(0xF0A3A8);
                p.mouth = h(0x8E8E93);
                p.whisker = w(0.0, 0.22);
                p.lid_line = h(0x6E6E73);
                p.toe = w(0.0, 0.12);
            }
            FurColor::Calico => {
                p.fur = h(0xF4F0EA);
                p.fur_shade = h(0xE4DED5);
                p.arm_edge = h(0xCFC7BB);
                p.chin_line = h(0xCFC7BB);
                p.lid_edge = ha(0x6E6E73, 0.6);
                p.raised_edge = h(0xBDB5AA);
                p.rim_top = w(0.0, 0.14 * boost);
                p.rim_bottom = w(0.0, 0.20 * boost);
                p.zzz = h(0x8E8E93);
                p.volume_shade = w(0.0, 0.07);
                p.patch_a = h(0xE08A4C);
                p.patch_b = h(0x2B2B2E);
                p.ear_inner = h(0xF2B2A6);
                p.nose = h(0xEFA0A6);
                p.mouth = h(0x8E8E93);
                p.whisker = w(0.0, 0.22);
                p.lid_line = h(0x6E6E73);
                p.toe = w(0.0, 0.12);
                p.has_patches = true;
            }
        }

        match self.keyboard {
            KeyboardFinish::SpaceGray => {}
            KeyboardFinish::Silver => {
                p.kb_body = h(0xE2E2E6);
                p.kb_edge = w(0.0, 0.08);
                p.kb_lip = h(0xC4C4CA);
                p.kb_key = h(0xFBFBFD);
                p.kb_key_edge = w(0.0, 0.16);
                p.kb_label = h(0x6E6E73);
                p.zzz = h(0x8E8E93);
            }
            KeyboardFinish::Midnight => {
                p.kb_body = h(0x1E2533);
                p.kb_edge = w(1.0, 0.08);
                p.kb_lip = h(0x141925);
                p.kb_key = h(0x2A3346);
                p.kb_key_edge = w(0.0, 0.4);
                p.kb_label = h(0xC7D0E0);
            }
        }

        match self.accessory {
            Accessory::Scarf | Accessory::BowTie => {
                p.accessory_main = h(0xC8453B);
                p.accessory_accent = h(0x9E3029);
            }
            Accessory::Headphones => {
                p.accessory_main = h(0x3A3A3C);
                p.accessory_accent = h(0x1C1C1E);
            }
            Accessory::Glasses => {
                p.accessory_main = h(
                    if self.fur == FurColor::Ink || self.fur == FurColor::Smoke {
                        0xD1D1D6
                    } else {
                        0x2C2C2E
                    },
                );
            }
            Accessory::None => {}
        }
        p
    }
}
