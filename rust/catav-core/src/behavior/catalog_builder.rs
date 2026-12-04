//! `Behavior/CatalogBuilder.swift`.

use super::activity::Activity;
use super::behavior_catalog::{BehaviorCatalog, Owners};
use super::behavior_preview::BehaviorPreview;
use super::gesture::Gesture;
use super::modes::mode::Mode;
use super::modes::mode_traits::UsesLifecycle;
use super::modes::mode_tree::{ModeSpec, ModeTree, Transition};
use super::module::{BehaviorModule, ModuleID};
use super::props::Prop;
use super::reactions::reaction_rule::ReactionRule;
use super::senses::projection::Projection;
use crate::animation::animation_layer::LayerSpec;
use crate::animation::clips::ClipSpec;
use crate::platform::{Availability, Platform};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// A layer placed relative to another, by name.
struct Anchored {
    layer: LayerSpec,
    anchor: &'static str,
    after: bool,
}

/// Collects the parts each module registers, in any order, and assembles the catalog. Parts keep
/// their registration order, and the module list's order is the global order. Layer anchors
/// resolve once every module has registered; everything is checked once, at the end.
pub struct CatalogBuilder {
    /// The module registering now.
    module: ModuleID,
    modes: Vec<ModeSpec>,
    transitions: Vec<Transition>,
    activities: Vec<Activity>,
    clips: Vec<ClipSpec>,
    /// The layers added without an anchor, in order; the anchored ones are placed around them.
    layers: Vec<LayerSpec>,
    anchored: Vec<Anchored>,
    projections: Vec<Box<dyn Projection>>,
    reactions: Vec<Arc<dyn ReactionRule>>,
    props: Vec<Arc<dyn Prop>>,
    owners: Owners,
    /// Which module registered each mode; the tree keeps it.
    mode_owners: HashMap<Mode, ModuleID>,
}

impl CatalogBuilder {
    fn new() -> CatalogBuilder {
        CatalogBuilder {
            module: ModuleID::CORE,
            modes: vec![],
            transitions: vec![],
            activities: vec![],
            clips: vec![],
            layers: vec![],
            anchored: vec![],
            projections: vec![],
            reactions: vec![],
            props: vec![],
            owners: Owners::default(),
            mode_owners: HashMap::new(),
        }
    }

    /// A mode, with its entries; the clips of the gestures its lifecycle plays come along.
    pub fn add_mode(&mut self, mode: ModeSpec) {
        self.mode_owners.insert(mode.id, self.module);
        let gestures: Vec<Gesture> = mode
            .traits
            .iter()
            .filter_map(|t| t.get::<UsesLifecycle>())
            .flat_map(|l| l.strategy.gestures())
            .collect();
        self.modes.push(mode);
        self.add_gestures(gestures);
    }

    /// Owned by whichever module registers its target mode.
    pub fn add_transition(&mut self, transition: Transition) {
        self.transitions.push(transition);
    }

    /// An activity (picked after those registered before it), with its clip.
    pub fn add_activity(&mut self, activity: Activity) {
        self.owners.activities.insert(activity.name, self.module);
        self.clips.push(activity.clip_spec.clone());
        self.activities.push(activity);
    }

    /// A clip no activity or gesture brings: one a mode plays.
    pub fn add_clip(&mut self, clip: ClipSpec) {
        self.clips.push(clip);
    }

    pub fn add_projection(&mut self, projection: impl Projection + 'static) {
        self.projections.push(Box::new(projection));
    }

    /// A projection already boxed (the core senses come as a list).
    pub(crate) fn add_boxed_projection(&mut self, projection: Box<dyn Projection>) {
        self.projections.push(projection);
    }

    /// A reaction rule, with the clips of its gestures.
    pub fn add_reaction(&mut self, reaction: impl ReactionRule + 'static) {
        let gestures = reaction.gestures();
        self.reactions.push(Arc::new(reaction));
        self.owners.reactions.push(self.module);
        self.add_gestures(gestures);
    }

    /// The clips of gestures, once each however many rules and modes play them. A different clip
    /// under an id already taken (another gesture's, an activity's) is kept too, so the check
    /// reports it as a duplicate instead of one silently playing the other.
    fn add_gestures(&mut self, gestures: Vec<Gesture>) {
        for g in gestures {
            if let Some(taken) = self.clips.iter().find(|c| c.id == g.clip)
                && Self::same(taken, &g.clip_spec)
            {
                continue;
            }
            self.clips.push(g.clip_spec);
        }
    }

    fn same(a: &ClipSpec, b: &ClipSpec) -> bool {
        a.mirrors_randomly == b.mirrors_randomly && a.clip() == b.clip()
    }

    /// A layer applied after every layer added so far without an anchor.
    pub fn add_layer(&mut self, layer: LayerSpec) {
        self.layers.push(layer);
    }

    /// A layer applied just before the layer named `name`, which any module may add.
    pub fn add_layer_before(&mut self, layer: LayerSpec, name: &'static str) {
        self.anchored.push(Anchored {
            layer,
            anchor: name,
            after: false,
        });
    }

    /// A layer applied just after the layer named `name`, which any module may add.
    pub fn add_layer_after(&mut self, layer: LayerSpec, name: &'static str) {
        self.anchored.push(Anchored {
            layer,
            anchor: name,
            after: true,
        });
    }

    /// A prop (reported after those registered before it).
    pub fn add_prop(&mut self, prop: impl Prop + 'static) {
        self.props.push(Arc::new(prop));
        self.owners.props.push(self.module);
    }

    /// The catalog of `modules`, on the Mac. Panics with every problem listed if they don't fit
    /// together.
    pub fn build(modules: Vec<Arc<dyn BehaviorModule>>) -> BehaviorCatalog {
        Self::build_on(modules, Platform::Mac, Availability::all())
    }

    /// The catalog of `modules` for `platform`, which can serve `availability`: the same parts,
    /// its previews checked as they play there. Panics with every problem listed if they don't fit
    /// together.
    pub fn build_on(
        modules: Vec<Arc<dyn BehaviorModule>>,
        platform: Platform,
        availability: Availability,
    ) -> BehaviorCatalog {
        let (b, tree, problems) = Self::assemble(&modules, platform);
        let Some(tree) = tree.filter(|_| problems.is_empty()) else {
            panic!("Invalid behavior modules: {}", problems.join("; "));
        };
        BehaviorCatalog::new(
            modules,
            tree,
            b.activities,
            b.clips,
            b.layers,
            b.projections,
            b.reactions,
            b.props,
            b.owners,
        )
        .on(platform, availability)
    }

    /// Everything wrong with `modules` together, on the Mac; empty when they build.
    pub fn problems(modules: &[Arc<dyn BehaviorModule>]) -> Vec<String> {
        Self::assemble(modules, Platform::Mac).2
    }

    /// Each layer with those anchored to it (and to them, …) just before and after it.
    fn placed(
        l: LayerSpec,
        before: &mut HashMap<&'static str, Vec<LayerSpec>>,
        after: &mut HashMap<&'static str, Vec<LayerSpec>>,
    ) -> Vec<LayerSpec> {
        let pre = before.remove(l.name).unwrap_or_default();
        let post = after.remove(l.name).unwrap_or_default();
        let mut out: Vec<LayerSpec> = vec![];
        for p in pre {
            out.extend(Self::placed(p, before, after));
        }
        out.push(l);
        for p in post {
            out.extend(Self::placed(p, before, after));
        }
        out
    }

    /// Every module's parts with the layers placed, the tree (when it can be built) and every
    /// problem.
    fn assemble(
        modules: &[Arc<dyn BehaviorModule>],
        platform: Platform,
    ) -> (CatalogBuilder, Option<ModeTree>, Vec<String>) {
        let mut problems: Vec<String> = vec![];
        let mut seen: HashSet<ModuleID> = HashSet::new();
        for m in modules {
            if !seen.insert(m.id()) {
                problems.push(format!("duplicate module {}", m.id()));
            }
        }

        let mut b = CatalogBuilder::new();
        for m in modules {
            b.module = m.id();
            m.register(&mut b);
        }

        // Each layer comes with those anchored to it (and to them, …) just before and after it.
        let mut before: HashMap<&'static str, Vec<LayerSpec>> = HashMap::new();
        let mut after: HashMap<&'static str, Vec<LayerSpec>> = HashMap::new();
        for a in &b.anchored {
            let side = if a.after { &mut after } else { &mut before };
            side.entry(a.anchor).or_default().push(a.layer.clone());
        }
        let unanchored = std::mem::take(&mut b.layers);
        for l in unanchored {
            let placed = Self::placed(l, &mut before, &mut after);
            b.layers.extend(placed);
        }
        for a in &b.anchored {
            let side = if a.after { &after } else { &before };
            if side.contains_key(a.anchor) {
                problems.push(format!(
                    "layer {}: no layer {} to go {}",
                    a.layer.name,
                    a.anchor,
                    if a.after { "after" } else { "before" }
                ));
            }
        }

        for t in &b.transitions {
            if !b.mode_owners.contains_key(&t.to) {
                problems.push(format!(
                    "transition to {}: no module registers that mode",
                    t.to
                ));
            }
        }
        let transitions: Vec<Transition> = b
            .transitions
            .iter()
            .filter(|t| b.mode_owners.contains_key(&t.to))
            .cloned()
            .collect();
        let tree_problems = ModeTree::problems(&b.modes, &transitions);
        // Each transition, a mode's entry or not, is owned by the module that registered its target.
        let tree = if tree_problems.is_empty() {
            Some(ModeTree::with_owners(
                b.modes.clone(),
                transitions,
                b.mode_owners.clone(),
            ))
        } else {
            None
        };
        problems.extend(tree_problems);
        problems.extend(BehaviorCatalog::problems(
            tree.as_ref(),
            &b.activities,
            &b.clips,
            &b.layers,
            &b.reactions,
            &b.props,
        ));
        for m in modules {
            problems.extend(Self::preview_problems(&m.previews_on(platform)));
        }
        (b, tree, problems)
    }

    /// Everything wrong with one module's previews.
    fn preview_problems(previews: &[BehaviorPreview]) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        let mut ids: HashSet<&str> = HashSet::new();
        for p in previews {
            if !ids.insert(p.id) {
                out.push(format!("duplicate preview {}", p.id));
            }
            if p.skip > BehaviorPreview::MAX_SKIP {
                out.push(format!("preview {}: skip over 15 minutes", p.id));
            }
            if p.skip < 0.0 {
                out.push(format!("preview {}: negative skip", p.id));
            }
            if p.length <= 0.0 {
                out.push(format!("preview {}: no length", p.id));
            }
            if p.shows.is_empty() {
                out.push(format!("preview {}: shows nothing", p.id));
            }
        }
        out
    }
}
