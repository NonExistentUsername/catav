//! The drawing types of `CatKit/Behavior/Props.swift`: `SceneLight`, `KeyboardLighting`,
//! `PropScene` and `PropAnchor`.

use crate::color::RGBA;
use catav_core::geom::Rect;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::KeyboardGeometry;
use catav_core::layout::CatLayout;
use std::collections::BTreeMap;

/// How a prop lights the whole scene: `night` (0 … 1) dims the cat's fur and the keyboard toward
/// black, while the eyes (which gain a glow), lit keys, the backlight and key pop-ups keep theirs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SceneLight {
    pub night: f64,
}

impl SceneLight {
    pub fn new(night: f64) -> SceneLight {
        SceneLight { night }
    }
}

/// How a prop lights the cat's keyboard this frame: a backlight (0 off … 1 full: glowing legends
/// and light between the keys) and keys lit in a color (drawn like a pressed key).
#[derive(Clone, PartialEq, Debug, Default)]
pub struct KeyboardLighting {
    pub backlight: f64,
    pub keys: BTreeMap<KeyCode, RGBA>,
}

impl KeyboardLighting {
    pub fn new(backlight: f64, keys: BTreeMap<KeyCode, RGBA>) -> KeyboardLighting {
        KeyboardLighting { backlight, keys }
    }
}

/// What a prop's drawing is made from: the cat's layout and the keyboard it sits at. A drawing
/// is made again when the keyboard layout changes (ANSI, ISO, JIS).
#[derive(Clone, Debug)]
pub struct PropScene {
    pub layout: CatLayout,
    pub geometry: KeyboardGeometry,
    /// The keyboard's outline in canvas units (its body, bezel included).
    pub keyboard: Rect,
}

impl PropScene {
    pub fn new(layout: &CatLayout, geometry: &KeyboardGeometry) -> PropScene {
        PropScene {
            layout: *layout,
            geometry: geometry.clone(),
            keyboard: layout.keyboard_base(geometry),
        }
    }

    /// A key's cap in canvas units, if the keyboard has it.
    pub fn key_rect(&self, code: KeyCode) -> Option<Rect> {
        self.geometry
            .cap(code)
            .map(|cap| self.layout.canvas_rect(cap.rect, &self.geometry))
    }
}

/// Where a part of a prop is drawn. Every part is drawn in canvas coordinates as if the cat were
/// at rest; the renderer moves it with what it's attached to.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PropAnchor {
    /// Beside the cat: between its body and the keyboard (the keyboard hides what drops below its top edge).
    Scene,
    /// On the head, following its tilt and offset.
    Head,
    /// In a paw, above it, following it from its rest position (`CatLayout::rest_paw_l` / `rest_paw_r`).
    LeftPaw,
    RightPaw,
    /// Behind the whole cat (far snowflakes).
    Backdrop,
    /// In front of everything (near snowflakes, confetti).
    Foreground,
    /// On top of the keyboard but under the paws (a snow drift, garlands).
    OnKeyboard,
    /// On an ear, turning with it when it flicks or flattens.
    LeftEar,
    RightEar,
    /// At the neck, moving with the body. While a neck part is shown it stands in for the theme's
    /// scarf or bow tie, which is hidden.
    Neck,
}

impl PropAnchor {
    /// Every anchor. The renderer keeps one slot per anchor, so adding a variant is a compile
    /// error until it is listed here: `index`'s match is exhaustive, and the assertion below
    /// checks that `ALL` lists each anchor at its own index.
    pub const ALL: [PropAnchor; 10] = [
        PropAnchor::Scene,
        PropAnchor::Head,
        PropAnchor::LeftPaw,
        PropAnchor::RightPaw,
        PropAnchor::Backdrop,
        PropAnchor::Foreground,
        PropAnchor::OnKeyboard,
        PropAnchor::LeftEar,
        PropAnchor::RightEar,
        PropAnchor::Neck,
    ];
    pub const COUNT: usize = Self::ALL.len();

    /// The anchor's slot, below `COUNT`.
    pub const fn index(self) -> usize {
        match self {
            PropAnchor::Scene => 0,
            PropAnchor::Head => 1,
            PropAnchor::LeftPaw => 2,
            PropAnchor::RightPaw => 3,
            PropAnchor::Backdrop => 4,
            PropAnchor::Foreground => 5,
            PropAnchor::OnKeyboard => 6,
            PropAnchor::LeftEar => 7,
            PropAnchor::RightEar => 8,
            PropAnchor::Neck => 9,
        }
    }
}

const _: () = {
    let mut i = 0;
    while i < PropAnchor::COUNT {
        assert!(
            PropAnchor::ALL[i].index() == i,
            "PropAnchor::ALL is out of step with index()"
        );
        i += 1;
    }
};
