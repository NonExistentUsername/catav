//! `CatKit/Render/PropLayers.swift` (`PropPart`, the `PropDrawing` protocol) and the prop half of
//! `CatRenderer.swift`: the drawings it keeps, made on first sight, drawn while their prop is in
//! the pose and hidden (not dropped) while it isn't, and what they light.
//!
//! A prop's art is a [`PropArt`], registered by `PropID` in a [`PropArtRegistry`] (the drawings
//! of `crate::props`). Where Swift's drawing kept layers it mutated (`parts`, `apply`,
//! `retheme`, `lighting`, `sceneLight`), an art returns this frame's nodes, each at its anchor,
//! and its lighting from [`PropArt::draw`], and gets the theme with every draw.
//!
//! Swift's `parts` are fixed when a drawing is made, and the renderer decides from them what a
//! drawing wears where (a neck part hides the theme's scarf or bow tie for as long as its prop is
//! shown, leaving too). Here every draw returns every part, so the last draw's anchors are the
//! drawing's; debug builds check that they never change.

use crate::color::RGBA;
use crate::display_list::Node;
use crate::props::christmas::falling_snow::FallingSnowDrawing;
use crate::props::christmas::santa_hat::SantaHatDrawing;
use crate::props::christmas::settled_snow::SettledSnowDrawing;
use crate::props::new_year::countdown::CountdownDrawing;
use crate::props::new_year::fireworks::FireworksDrawing;
use crate::props::new_year::garland::GarlandDrawing;
use crate::props::new_year::holiday_scarf::HolidayScarfDrawing;
use crate::props::new_year::sparkler::SparklerDrawing;
use crate::scene::{KeyboardLighting, PropAnchor, PropScene, SceneLight};
use crate::theme::CatTheme;
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::props::{PropID, PropState};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::math::max;
use std::collections::BTreeMap;
use std::sync::Arc;

/// What a prop's art draws this frame.
#[derive(Clone, Debug, Default)]
pub struct PropOutput {
    /// Its parts, each at its anchor, back to front. Every draw returns the same parts (Swift's
    /// fixed `parts`), at the same anchors in the same order: a part with nothing to show is an
    /// empty or transparent node, so the renderer still knows it is worn there (a `Neck` part
    /// hides the theme's scarf or bow tie).
    pub nodes: Vec<(PropAnchor, Node)>,
    /// How it lights the keyboard, if it does (a backlight, a countdown).
    pub lighting: Option<KeyboardLighting>,
    /// How it lights the whole scene, if it does (night).
    pub light: Option<SceneLight>,
}

/// Draws one prop. Made on the prop's first frame for the keyboard of the moment, and kept
/// (with its state) until the keyboard changes, while the prop is hidden too.
pub trait PropArt: Send {
    /// This frame's drawing of the prop. `state` is the prop's state as its pose carries it (`id`,
    /// `fill`, `variant`), `pose` how it is shown, `theme` the cat's (worn props match the cat and
    /// know what it already wears; a theme change reaches an art at its next draw), `clock` the
    /// frame's time (`pose.clock`, the brain's). Drawing state advances once per call.
    fn draw(
        &mut self,
        state: &PropState,
        pose: &PropPose,
        scene: &PropScene,
        theme: &CatTheme,
        clock: f64,
    ) -> PropOutput;
}

/// Makes a prop's art for a keyboard (`Prop.makeDrawing(_:)`).
pub type MakePropArt = Arc<dyn Fn(&PropScene) -> Box<dyn PropArt> + Send + Sync>;

/// The art of each prop, by `PropID`.
#[derive(Clone, Default)]
pub struct PropArtRegistry {
    makers: BTreeMap<PropID, MakePropArt>,
}

impl PropArtRegistry {
    /// No art at all.
    pub fn empty() -> PropArtRegistry {
        PropArtRegistry::default()
    }

    /// The art of the standard catalog's props, in the catalog's order.
    pub fn standard() -> PropArtRegistry {
        let mut r = PropArtRegistry::empty();
        r.register(
            PropID::SANTA_HAT,
            Arc::new(|s: &PropScene| Box::new(SantaHatDrawing::new(&s.layout))),
        );
        r.register(
            PropID::FALLING_SNOW,
            Arc::new(|s: &PropScene| Box::new(FallingSnowDrawing::new(&s.layout))),
        );
        r.register(
            PropID::SETTLED_SNOW,
            Arc::new(|s: &PropScene| Box::new(SettledSnowDrawing::new(&s.layout))),
        );
        r.register(
            PropID::GARLAND,
            Arc::new(|s: &PropScene| Box::new(GarlandDrawing::new(s))),
        );
        r.register(
            PropID::HOLIDAY_SCARF,
            Arc::new(|s: &PropScene| Box::new(HolidayScarfDrawing::new(&s.layout))),
        );
        r.register(
            PropID::FIREWORKS,
            Arc::new(|s: &PropScene| Box::new(FireworksDrawing::new(&s.layout))),
        );
        r.register(
            PropID::COUNTDOWN,
            Arc::new(|_: &PropScene| Box::new(CountdownDrawing::new())),
        );
        r.register(
            PropID::SPARKLER,
            Arc::new(|s: &PropScene| Box::new(SparklerDrawing::new(&s.layout))),
        );
        r
    }

    /// Registers (or replaces) the art for `id`.
    pub fn register(&mut self, id: PropID, make: MakePropArt) {
        self.makers.insert(id, make);
    }

    pub fn has(&self, id: PropID) -> bool {
        self.makers.contains_key(&id)
    }

    /// A new drawing of `id` for `scene`'s keyboard.
    pub fn make(&self, id: PropID, scene: &PropScene) -> Option<Box<dyn PropArt>> {
        self.makers.get(&id).map(|make| make(scene))
    }
}

impl std::fmt::Debug for PropArtRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_set().entries(self.makers.keys()).finish()
    }
}

/// A drawing the renderer keeps.
struct PropDrawing {
    /// The prop's index in the catalog: parts stack in this order in every container.
    order: usize,
    art: Box<dyn PropArt>,
    /// Its last draw.
    output: PropOutput,
    /// Whether it has been drawn yet.
    drawn: bool,
    /// Whether its prop is in this frame's pose (its parts are shown).
    shown: bool,
}

/// What the shown props do to the rest of the scene this frame (`applyProps`' last steps).
#[derive(Clone, PartialEq, Debug)]
pub struct PropEffects {
    /// The brightest backlight.
    pub backlight: f64,
    /// Every lit key, later props winning.
    pub lit: BTreeMap<KeyCode, RGBA>,
    /// The darkest night.
    pub night: f64,
    /// Something is worn at the neck: it stands in for the theme's scarf or bow tie.
    pub neck_worn: bool,
}

/// `CatRenderer.propDrawings` and the bookkeeping of `applyProps`.
pub struct PropDrawings {
    art: PropArtRegistry,
    /// The catalog's props, in its order.
    catalog: Vec<PropID>,
    drawings: BTreeMap<PropID, PropDrawing>,
}

impl PropDrawings {
    pub fn new(art: PropArtRegistry, catalog: Vec<PropID>) -> PropDrawings {
        PropDrawings {
            art,
            catalog,
            drawings: BTreeMap::new(),
        }
    }

    /// Draws this frame's props (in the pose's order), making the drawing of a prop seen for the
    /// first time, and hides the rest. `None` when there is nothing to do: no prop now and no
    /// drawing yet (Swift returns early and leaves the lighting, night and neck as they were).
    pub fn apply(
        &mut self,
        props: &[PropPose],
        scene: &PropScene,
        theme: &CatTheme,
    ) -> Option<PropEffects> {
        if props.is_empty() && self.drawings.is_empty() {
            return None;
        }
        for d in self.drawings.values_mut() {
            d.shown = false;
        }
        for p in props {
            if !self.drawings.contains_key(&p.id) {
                // A prop outside the catalog, or one without art, isn't drawn.
                let Some(order) = self.catalog.iter().position(|id| *id == p.id) else {
                    continue;
                };
                let Some(art) = self.art.make(p.id, scene) else {
                    continue;
                };
                self.drawings.insert(
                    p.id,
                    PropDrawing {
                        order,
                        art,
                        output: PropOutput::default(),
                        drawn: false,
                        shown: false,
                    },
                );
            }
            let Some(d) = self.drawings.get_mut(&p.id) else {
                continue;
            };
            d.shown = true;
            let state = PropState {
                id: p.id,
                fill: p.fill,
                variant: p.variant,
            };
            let output = d.art.draw(&state, p, scene, theme, p.clock);
            debug_assert!(
                !d.drawn || anchors(&output) == anchors(&d.output),
                "{}: an art's parts are fixed, but it drew {:?} after {:?}",
                p.id,
                anchors(&output),
                anchors(&d.output)
            );
            d.output = output;
            d.drawn = true;
        }
        // Props that light the keyboard: the brightest backlight, every lit key.
        let mut effects = PropEffects {
            backlight: 0.0,
            lit: BTreeMap::new(),
            night: 0.0,
            neck_worn: false,
        };
        for p in props {
            let Some(d) = self.drawings.get(&p.id) else {
                continue;
            };
            if let Some(l) = &d.output.lighting {
                effects.backlight = max(effects.backlight, l.backlight);
                if !l.keys.is_empty() {
                    effects.lit.extend(l.keys.iter().map(|(k, c)| (*k, *c)));
                }
            }
            // Props that light the scene (night): the darkest wins.
            effects.night = max(effects.night, d.output.light.map_or(0.0, |l| l.night));
            effects.neck_worn |= d.output.nodes.iter().any(|(a, _)| *a == PropAnchor::Neck);
        }
        Some(effects)
    }

    /// The shown parts at `anchor`, back to front: by the catalog's order (a later prop on top,
    /// whichever appeared first: the Santa hat stays over headphones put on after it), each
    /// prop's parts in its own order.
    pub fn nodes(&self, anchor: PropAnchor) -> Vec<Node> {
        let mut shown: Vec<&PropDrawing> = self.drawings.values().filter(|d| d.shown).collect();
        shown.sort_by_key(|d| d.order);
        shown
            .into_iter()
            .flat_map(|d| d.output.nodes.iter())
            .filter(|(a, _)| *a == anchor)
            .map(|(_, n)| n.clone())
            .collect()
    }

    /// Whether `id` has a drawing (it was shown since the keyboard last changed).
    pub fn has_drawing(&self, id: PropID) -> bool {
        self.drawings.contains_key(&id)
    }

    /// Where `id`'s drawing puts its parts (Swift's `parts.map(\.anchor)`), if it has a drawing.
    pub fn anchors(&self, id: PropID) -> Option<Vec<PropAnchor>> {
        self.drawings.get(&id).map(|d| anchors(&d.output))
    }

    /// Drops every drawing (a new keyboard): they're made again when next shown.
    pub fn clear(&mut self) {
        self.drawings.clear();
    }
}

/// The anchors of an output's parts, in order.
fn anchors(output: &PropOutput) -> Vec<PropAnchor> {
    output.nodes.iter().map(|(a, _)| *a).collect()
}
