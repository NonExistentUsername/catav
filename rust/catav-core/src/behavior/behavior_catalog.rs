//! `Behavior/BehaviorCatalog.swift`.

use super::activity::Activity;
use super::modes::mode::Mode;
use super::modes::mode_traits::UsesLifecycle;
use super::modes::mode_tree::ModeTree;
use super::modes::strategies::AnimationLifecycle;
use super::module::{BehaviorModule, ModuleID};
use super::props::{Prop, PropID};
use super::reactions::reaction_rule::ReactionRule;
use super::senses::projection::Projection;
use crate::animation::animation_layer::LayerSpec;
use crate::animation::clips::{ClipID, ClipSpec};
use crate::animation::layers::clip_layer::Kneading;
use crate::platform::{Availability, Platform};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

/// Which module registered each part (the modes' owners are the tree's). An activity with no
/// entry belongs to core.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Owners {
    /// By activity name.
    pub activities: HashMap<&'static str, ModuleID>,
    /// Parallel to `reactions`: one owner each, in the same order.
    pub reactions: Vec<ModuleID>,
    /// Parallel to `props`: one owner each, in the same order.
    pub props: Vec<ModuleID>,
}

/// Everything the cat can do: its modes, its activities, the clips that animate them, the
/// animation layers, the projections that keep its facts current and its reaction rules.
/// Validated once, when built; the brain, animator and view all read the same catalog.
#[derive(Clone)]
pub struct BehaviorCatalog {
    /// The modules it was built from, in order (none when built from parts).
    modules: Vec<Arc<dyn BehaviorModule>>,
    modes: ModeTree,
    /// In pick order (the order affects which activity a given random draw picks).
    activities: Vec<Activity>,
    clips: BTreeMap<ClipID, ClipSpec>,
    /// The animator's layers, in the order they apply each frame.
    layers: Vec<LayerSpec>,
    /// The projections, in the order each stimulus and tick reaches them (prototypes: each brain
    /// works on its own copies).
    projections: Vec<Box<dyn Projection>>,
    /// The reaction rules, in the order the brain asks them.
    reactions: Vec<Arc<dyn ReactionRule>>,
    /// The objects the cat can have, in the order the brain reports them.
    props: Vec<Arc<dyn Prop>>,
    /// Which module registered each part.
    owners: Owners,
    /// The computer it was built for: how Settings words its features and how its previews
    /// play (`BehaviorModule::settings_on`, `previews_on`), and whether AltGr text types.
    platform: Platform,
    /// The features that computer can serve; the others read as off (`ModuleSettings::is_on`).
    availability: Availability,
}

impl BehaviorCatalog {
    /// Checks the parts, then assembles them. Panics, listing every problem, if they don't fit.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        modules: Vec<Arc<dyn BehaviorModule>>,
        modes: ModeTree,
        activities: Vec<Activity>,
        clips: Vec<ClipSpec>,
        layers: Vec<LayerSpec>,
        projections: Vec<Box<dyn Projection>>,
        reactions: Vec<Arc<dyn ReactionRule>>,
        props: Vec<Arc<dyn Prop>>,
        owners: Owners,
    ) -> BehaviorCatalog {
        let problems = Self::problems(
            Some(&modes),
            &activities,
            &clips,
            &layers,
            &reactions,
            &props,
        );
        assert!(
            problems.is_empty(),
            "Invalid behavior catalog: {}",
            problems.join("; ")
        );
        // The switches pair each reaction and prop with its owner; a missing owner would drop parts silently.
        assert!(
            owners.reactions.len() == reactions.len() && owners.props.len() == props.len(),
            "Behavior catalog: owners misaligned with reactions or props"
        );
        BehaviorCatalog {
            modules,
            modes,
            activities,
            clips: clips.into_iter().map(|c| (c.id, c)).collect(),
            layers,
            projections,
            reactions,
            props,
            owners,
            platform: Platform::Mac,
            availability: Availability::all(),
        }
    }

    /// The same catalog for `platform`, which can serve `availability`.
    pub(crate) fn on(mut self, platform: Platform, availability: Availability) -> BehaviorCatalog {
        self.platform = platform;
        self.availability = availability;
        self
    }

    /// The computer it was built for (the Mac, unless built with `CatalogBuilder::build_on`).
    pub fn platform(&self) -> Platform {
        self.platform
    }

    /// The features that computer can serve (all, unless built with `CatalogBuilder::build_on`).
    pub fn availability(&self) -> &Availability {
        &self.availability
    }

    /// A catalog from parts rather than modules; every part belongs to core, so no switch reaches
    /// it. Tests only: a real behavior is a module (`CatalogBuilder::build`).
    pub fn from_parts(
        modes: ModeTree,
        activities: Vec<Activity>,
        clips: Vec<ClipSpec>,
        layers: Vec<LayerSpec>,
        projections: Vec<Box<dyn Projection>>,
        reactions: Vec<Arc<dyn ReactionRule>>,
        props: Vec<Arc<dyn Prop>>,
    ) -> BehaviorCatalog {
        let owners = Owners {
            activities: HashMap::new(),
            reactions: reactions.iter().map(|_| ModuleID::CORE).collect(),
            props: props.iter().map(|_| ModuleID::CORE).collect(),
        };
        BehaviorCatalog::new(
            vec![],
            modes,
            activities,
            clips,
            layers,
            projections,
            reactions,
            props,
            owners,
        )
    }

    /// The modules it was built from, in order (none when built from parts).
    pub fn modules(&self) -> &[Arc<dyn BehaviorModule>] {
        &self.modules
    }

    pub fn modes(&self) -> &ModeTree {
        &self.modes
    }

    /// In pick order (the order affects which activity a given random draw picks).
    pub fn activities(&self) -> &[Activity] {
        &self.activities
    }

    pub fn clips(&self) -> &BTreeMap<ClipID, ClipSpec> {
        &self.clips
    }

    /// The animator's layers, in the order they apply each frame.
    pub fn layers(&self) -> &[LayerSpec] {
        &self.layers
    }

    /// The projections, in the order each stimulus and tick reaches them (prototypes).
    pub fn projections(&self) -> &[Box<dyn Projection>] {
        &self.projections
    }

    /// The reaction rules, in the order the brain asks them.
    pub fn reactions(&self) -> &[Arc<dyn ReactionRule>] {
        &self.reactions
    }

    /// The objects the cat can have, in the order the brain reports them.
    pub fn props(&self) -> &[Arc<dyn Prop>] {
        &self.props
    }

    /// Which module registered each part.
    pub fn owners(&self) -> &Owners {
        &self.owners
    }

    /// The module that registered `mode`.
    pub fn owner_of_mode(&self, mode: Mode) -> ModuleID {
        self.modes.owner(mode)
    }

    /// The module that registered `activity`.
    pub fn owner_of_activity(&self, activity: &Activity) -> ModuleID {
        self.owners
            .activities
            .get(activity.name)
            .copied()
            .unwrap_or(ModuleID::CORE)
    }

    fn clip_list(&self) -> Vec<ClipSpec> {
        self.clips.values().cloned().collect()
    }

    /// This catalog with a different mode tree. Tests only, like the `adding_…` family.
    pub fn with_modes(&self, modes: ModeTree) -> BehaviorCatalog {
        let mut c = self.clone();
        c.modes = modes;
        c.rebuilt()
    }

    /// This catalog with one more activity (picked after the existing ones) and its clip. Parts
    /// added through `adding_…` belong to core, so no switch reaches them: tests only.
    pub fn adding_activity(&self, activity: Activity) -> BehaviorCatalog {
        let mut c = self.clone();
        let mut clips = self.clip_list();
        clips.push(activity.clip_spec.clone());
        c.activities.push(activity);
        c.rebuilt_with_clips(clips)
    }

    /// This catalog with `layer` applied just before the layer named `name`.
    pub fn adding_layer_before(&self, layer: LayerSpec, name: &str) -> BehaviorCatalog {
        let i = self.layer_index(name);
        let mut c = self.clone();
        c.layers.insert(i, layer);
        c.rebuilt()
    }

    /// This catalog with `layer` applied just after the layer named `name`.
    pub fn adding_layer_after(&self, layer: LayerSpec, name: &str) -> BehaviorCatalog {
        let i = self.layer_index(name);
        let mut c = self.clone();
        c.layers.insert(i + 1, layer);
        c.rebuilt()
    }

    fn layer_index(&self, name: &str) -> usize {
        self.layers
            .iter()
            .position(|l| l.name == name)
            .unwrap_or_else(|| panic!("No animation layer named {name}"))
    }

    /// This catalog with one more projection (reached after the existing ones).
    pub fn adding_projection(&self, projection: impl Projection + 'static) -> BehaviorCatalog {
        let mut c = self.clone();
        c.projections.push(Box::new(projection));
        c.rebuilt()
    }

    /// This catalog with one more reaction rule (asked after the existing ones) and the clips of
    /// any new gestures it plays.
    pub fn adding_reaction(
        &self,
        reaction: impl ReactionRule + 'static,
        clips: Vec<ClipSpec>,
    ) -> BehaviorCatalog {
        let mut c = self.clone();
        c.owners.reactions.push(ModuleID::CORE);
        c.reactions.push(Arc::new(reaction));
        let mut all = self.clip_list();
        all.extend(clips);
        c.rebuilt_with_clips(all)
    }

    /// This catalog with one more prop (reported after the existing ones).
    pub fn adding_prop(&self, prop: impl Prop + 'static) -> BehaviorCatalog {
        let mut c = self.clone();
        c.owners.props.push(ModuleID::CORE);
        c.props.push(Arc::new(prop));
        c.rebuilt()
    }

    /// This catalog checked and assembled again (Swift's `rebuilt`).
    fn rebuilt(self) -> BehaviorCatalog {
        let clips = self.clip_list();
        self.rebuilt_with_clips(clips)
    }

    fn rebuilt_with_clips(self, clips: Vec<ClipSpec>) -> BehaviorCatalog {
        BehaviorCatalog::new(
            self.modules,
            self.modes,
            self.activities,
            clips,
            self.layers,
            self.projections,
            self.reactions,
            self.props,
            self.owners,
        )
        .on(self.platform, self.availability)
    }

    /// Everything wrong with a catalog definition; empty when it is valid. With no `modes` (a tree
    /// that couldn't be built), the modes' clips go unchecked. Modules are checked with
    /// `CatalogBuilder::problems`.
    pub fn problems(
        modes: Option<&ModeTree>,
        activities: &[Activity],
        clips: &[ClipSpec],
        layers: &[LayerSpec],
        reactions: &[Arc<dyn ReactionRule>],
        props: &[Arc<dyn Prop>],
    ) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        let mut ids: HashSet<ClipID> = HashSet::new();
        for c in clips {
            if !ids.insert(c.id) {
                out.push(format!("duplicate clip {}", c.id));
            }
        }
        let mut names: HashSet<&str> = HashSet::new();
        for a in activities {
            if !names.insert(a.name) {
                out.push(format!("duplicate activity {}", a.name));
            }
        }
        if activities.is_empty() {
            out.push("no activities".to_string());
        }
        for a in activities {
            if !ids.contains(&a.clip) {
                out.push(format!("activity {}: unknown clip {}", a.name, a.clip));
            }
        }
        for rule in reactions {
            for g in rule.gestures() {
                if !ids.contains(&g.clip) {
                    out.push(format!(
                        "reaction {}: gesture {}: unknown clip {}",
                        rule.name(),
                        g.name,
                        g.clip
                    ));
                }
            }
        }
        if let Some(tree) = modes {
            for spec in tree.specs() {
                let r = tree.resolved(spec.id);
                let lifecycle = r.get::<AnimationLifecycle>();
                let mut used: Vec<ClipID> = lifecycle.clip_on_enter.into_iter().collect();
                used.extend(lifecycle.clips_cleared_on_exit.iter().copied());
                if r.get::<Kneading>().after.is_some() {
                    used.push(ClipID::KNEAD);
                }
                for id in used {
                    if !ids.contains(&id) {
                        out.push(format!("mode {}: unknown clip {}", r.id(), id));
                    }
                }
                for g in r.get::<UsesLifecycle>().strategy.gestures() {
                    if !ids.contains(&g.clip) {
                        out.push(format!(
                            "mode {}: gesture {}: unknown clip {}",
                            r.id(),
                            g.name,
                            g.clip
                        ));
                    }
                }
            }
        }
        let mut layer_names: HashSet<&str> = HashSet::new();
        for l in layers {
            if !layer_names.insert(l.name) {
                out.push(format!("duplicate layer {}", l.name));
            }
        }
        let mut prop_ids: HashSet<PropID> = HashSet::new();
        for p in props {
            if !prop_ids.insert(p.id()) {
                out.push(format!("duplicate prop {}", p.id()));
            }
        }
        out
    }
}
