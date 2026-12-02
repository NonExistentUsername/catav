//! `Behavior/Modes/ModeTree.swift`.

use super::brain_facts::BrainFacts;
use super::mode::Mode;
use super::priority::{Priority, Rank};
use super::strategies::Condition;
use super::r#trait::{AnyTrait, Trait, Traits};
use crate::behavior::module::ModuleID;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

/// "From any of these modes (or their descendants), enter this mode when the condition holds."
/// A mode lists its entries; the tree turns each into a transition to that mode.
#[derive(Clone)]
pub struct Entry {
    pub from: BTreeSet<Mode>,
    pub when: Arc<dyn Condition>,
    /// Higher priorities are tried first; see `Priority` for the bands. For a ranked entry, its band
    /// until the tree numbers it.
    pub priority: Priority,
    /// Where the entry sits relative to other moods; `None` for a fixed `priority`.
    pub rank: Option<Rank>,
}

impl Entry {
    /// A fixed priority (tests, extensions that pick a number). `from` is the root; see `with_from`.
    pub fn new(when: impl Condition + 'static, priority: Priority) -> Entry {
        Entry {
            from: BTreeSet::from([Mode::CAT]),
            when: Arc::new(when),
            priority,
            rank: None,
        }
    }

    /// A ranked entry: its band and the moods it beats or yields to; the tree numbers it.
    pub fn ranked(when: impl Condition + 'static, rank: Rank) -> Entry {
        let mut e = Entry::new(when, rank.band);
        e.rank = Some(rank);
        e
    }

    /// This entry from `from` (and their descendants) instead of the root.
    pub fn with_from(mut self, from: &[Mode]) -> Entry {
        self.from = from.iter().copied().collect();
        self
    }
}

/// One node of the behavior tree. Its traits override the same traits of its ancestors, one trait
/// at a time; traits it doesn't list are inherited, else standard.
#[derive(Clone)]
pub struct ModeSpec {
    pub id: Mode,
    pub parent: Option<Mode>,
    pub traits: Vec<AnyTrait>,
    /// When the cat enters this mode.
    pub entries: Vec<Entry>,
}

impl ModeSpec {
    /// A mode with no parent, traits or entries; see the `with_…` builders.
    pub fn new(id: Mode) -> ModeSpec {
        ModeSpec {
            id,
            parent: None,
            traits: vec![],
            entries: vec![],
        }
    }

    pub fn with_parent(mut self, parent: Mode) -> ModeSpec {
        self.parent = Some(parent);
        self
    }

    pub fn with_traits(mut self, traits: Vec<AnyTrait>) -> ModeSpec {
        self.traits = traits;
        self
    }

    pub fn with_entries(mut self, entries: Vec<Entry>) -> ModeSpec {
        self.entries = entries;
        self
    }

    /// Its entries as transitions to it.
    pub(crate) fn entry_transitions(&self) -> Vec<Transition> {
        self.entries
            .iter()
            .map(|e| Transition {
                from: e.from.clone(),
                to: self.id,
                when: e.when.clone(),
                priority: e.priority,
                rank: e.rank.clone(),
                owner: ModuleID::CORE,
            })
            .collect()
    }
}

/// A mode with its traits merged down from its ancestors. Computed once per tree.
#[derive(Clone)]
pub struct ResolvedMode {
    /// The mode, its parent, … up to the root.
    pub path: Vec<Mode>,
    pub traits: Traits,
}

impl ResolvedMode {
    pub fn id(&self) -> Mode {
        self.path[0]
    }

    /// The mode's `T`: its own, inherited, else `T::standard()`.
    pub fn get<T: Trait>(&self) -> T {
        self.traits.get::<T>()
    }
}

/// "From any of these modes (or their descendants), go to `to` when the condition holds."
#[derive(Clone)]
pub struct Transition {
    pub from: BTreeSet<Mode>,
    pub to: Mode,
    pub when: Arc<dyn Condition>,
    /// Higher priorities are tried first; see `Priority` for the bands. For a ranked transition, its
    /// band until the tree numbers it.
    pub priority: Priority,
    /// Where the transition sits relative to other moods; `None` for a fixed `priority`.
    pub rank: Option<Rank>,
    /// The module that registered the target mode (set by the tree, from `CatalogBuilder`).
    owner: ModuleID,
}

impl Transition {
    /// `from` is the root: the transition applies in every mode (see `with_from`).
    pub fn new(to: Mode, when: impl Condition + 'static, priority: Priority) -> Transition {
        Transition {
            from: BTreeSet::from([Mode::CAT]),
            to,
            when: Arc::new(when),
            priority,
            rank: None,
            owner: ModuleID::CORE,
        }
    }

    /// A ranked transition: its band and the moods it beats or yields to; the tree numbers it.
    pub fn ranked(to: Mode, when: impl Condition + 'static, rank: Rank) -> Transition {
        let mut t = Transition::new(to, when, rank.band);
        t.rank = Some(rank);
        t
    }

    /// This transition from `from` (and their descendants) instead of the root.
    pub fn with_from(mut self, from: &[Mode]) -> Transition {
        self.from = from.iter().copied().collect();
        self
    }

    /// The module that registered the target mode.
    pub fn owner(&self) -> ModuleID {
        self.owner
    }
}

/// The cat's modes as a tree, and the table of transitions between them, ordered by priority.
/// Each tick the brain takes the highest-priority transition that applies to the current mode and
/// whose condition holds. The animator, view and menu read the current mode's resolved traits.
#[derive(Clone)]
pub struct ModeTree {
    specs: Vec<ModeSpec>,
    /// Every transition, highest priority first: the modes' entries and the explicit ones.
    transitions: Vec<Transition>,
    /// The ones given beyond the modes' entries.
    explicit: Vec<Transition>,
    /// Which module registered each mode (none: core). The catalog's one record of mode owners.
    owners: HashMap<Mode, ModuleID>,
    root: Mode,
    resolved_modes: HashMap<Mode, ResolvedMode>,
    /// For each mode, the indexes of transitions whose `from` contains it or an ancestor.
    applicable: HashMap<Mode, Vec<usize>>,
}

/// An edge lower → higher in a band's ranking.
fn edge(
    higher: &mut HashMap<usize, BTreeSet<usize>>,
    indegree: &mut HashMap<usize, i64>,
    lo: usize,
    hi: usize,
) {
    if lo == hi || !higher.entry(lo).or_default().insert(hi) {
        return;
    }
    *indegree.entry(hi).or_insert(0) += 1;
}

impl ModeTree {
    /// `transitions` are in addition to each spec's entries. Panics if the tree is invalid.
    pub fn new(specs: Vec<ModeSpec>, transitions: Vec<Transition>) -> ModeTree {
        ModeTree::with_owners(specs, transitions, HashMap::new())
    }

    /// A transition's `owner` is the module that registered its target mode, where `owners` knows it.
    pub(crate) fn with_owners(
        specs: Vec<ModeSpec>,
        transitions: Vec<Transition>,
        owners: HashMap<Mode, ModuleID>,
    ) -> ModeTree {
        let problems = Self::problems(&specs, &transitions);
        assert!(
            problems.is_empty(),
            "Invalid behavior tree: {}",
            problems.join("; ")
        );
        let explicit = transitions;
        // Highest priority first; `problems` guarantees no two share one, so the order is total.
        let (mut transitions, _) = Self::ranked(Self::all(&specs, &explicit), &Self::ids(&specs));
        transitions.sort_by(|a, b| b.priority.cmp(&a.priority));
        for t in &mut transitions {
            if let Some(owner) = owners.get(&t.to) {
                t.owner = *owner;
            }
        }

        let by_id: HashMap<Mode, &ModeSpec> = specs.iter().map(|s| (s.id, s)).collect();
        let root = specs
            .iter()
            .find(|s| s.parent.is_none())
            .expect("a root")
            .id;
        let mut resolved: HashMap<Mode, ResolvedMode> = HashMap::new();
        let mut applicable: HashMap<Mode, Vec<usize>> = HashMap::new();
        for s in &specs {
            let mut path = vec![s.id];
            while let Some(p) = by_id[&path[path.len() - 1]].parent {
                path.push(p);
            }
            let traits = path.iter().rev().fold(Traits::default(), |acc, m| {
                acc.merging(&Traits::new(&by_id[m].traits))
            });
            let rows: Vec<usize> = (0..transitions.len())
                .filter(|&i| path.iter().any(|m| transitions[i].from.contains(m)))
                .collect();
            applicable.insert(s.id, rows);
            resolved.insert(s.id, ResolvedMode { path, traits });
        }
        ModeTree {
            specs,
            transitions,
            explicit,
            owners,
            root,
            resolved_modes: resolved,
            applicable,
        }
    }

    pub fn specs(&self) -> &[ModeSpec] {
        &self.specs
    }

    /// Every transition, highest priority first: the modes' entries and the explicit ones.
    pub fn transitions(&self) -> &[Transition] {
        &self.transitions
    }

    /// The explicit transitions followed by every spec's entries.
    fn all(specs: &[ModeSpec], explicit: &[Transition]) -> Vec<Transition> {
        let mut all = explicit.to_vec();
        for s in specs {
            all.extend(s.entry_transitions());
        }
        all
    }

    fn ids(specs: &[ModeSpec]) -> HashSet<Mode> {
        specs.iter().map(|s| s.id).collect()
    }

    /// The mode's traits, own and inherited. A mode the tree doesn't know gets the root's.
    pub fn resolved(&self, id: Mode) -> &ResolvedMode {
        self.resolved_modes
            .get(&id)
            .unwrap_or_else(|| &self.resolved_modes[&self.root])
    }

    /// The module that registered `mode`.
    pub(crate) fn owner(&self, mode: Mode) -> ModuleID {
        self.owners.get(&mode).copied().unwrap_or(ModuleID::CORE)
    }

    /// Whether `state` is `ancestor` or lies beneath it.
    pub fn is_in(&self, state: Mode, ancestor: Mode) -> bool {
        self.resolved_modes
            .get(&state)
            .map(|r| r.path.contains(&ancestor))
            .unwrap_or(ancestor == self.root)
    }

    /// The highest-priority transition that applies to `current` and whose condition holds, if any,
    /// skipping those owned by a module in `off`.
    pub fn winning_transition(
        &self,
        current: Mode,
        facts: &BrainFacts,
        t: f64,
        off: &BTreeSet<ModuleID>,
    ) -> Option<&Transition> {
        let rows = self
            .applicable
            .get(&current)
            .unwrap_or_else(|| &self.applicable[&self.root]);
        for &i in rows {
            let tr = &self.transitions[i];
            // Conditions only read, so checking ownership after them costs one lookup, at the winner.
            if tr.when.holds(facts, t) && (off.is_empty() || !off.contains(&tr.owner)) {
                return Some(tr);
            }
        }
        None
    }

    /// The mode to be in now: the winning transition's target, else `current`. Tests only.
    pub fn select(&self, current: Mode, facts: &BrainFacts, t: f64) -> Mode {
        self.winning_transition(current, facts, t, &BTreeSet::new())
            .map(|w| w.to)
            .unwrap_or(current)
    }

    /// This tree with one more mode. Tests only: a real mode is registered by a module.
    pub fn adding(&self, spec: ModeSpec) -> ModeTree {
        let mut specs = self.specs.clone();
        specs.push(spec);
        ModeTree::with_owners(specs, self.explicit.clone(), self.owners.clone())
    }

    /// This tree with one more transition, placed by its priority. Tests only.
    pub fn adding_transition(&self, transition: Transition) -> ModeTree {
        let mut explicit = self.explicit.clone();
        explicit.push(transition);
        ModeTree::with_owners(self.specs.clone(), explicit, self.owners.clone())
    }

    /// Everything wrong with a tree definition (the specs' entries count as transitions); empty
    /// when it is valid.
    pub fn problems(specs: &[ModeSpec], explicit: &[Transition]) -> Vec<String> {
        let (transitions, rank_problems) =
            Self::ranked(Self::all(specs, explicit), &Self::ids(specs));
        let mut out: Vec<String> = rank_problems;
        let mut by_id: HashMap<Mode, &ModeSpec> = HashMap::new();
        for s in specs {
            if by_id.contains_key(&s.id) {
                out.push(format!("duplicate mode {}", s.id));
            }
            by_id.insert(s.id, s);
        }
        let roots: Vec<&ModeSpec> = specs.iter().filter(|s| s.parent.is_none()).collect();
        if roots.len() != 1 {
            let ids: Vec<&str> = roots.iter().map(|s| s.id.name()).collect();
            out.push(format!("expected one root, found [{}]", ids.join(", ")));
        }
        for s in specs {
            if let Some(p) = s.parent
                && !by_id.contains_key(&p)
            {
                out.push(format!("{}: unknown parent {}", s.id, p));
            }
            let mut seen: HashSet<Mode> = HashSet::from([s.id]);
            let mut node = s;
            while let Some(p) = node.parent
                && let Some(next) = by_id.get(&p)
            {
                if !seen.insert(p) {
                    out.push(format!("{}: parent cycle through {}", s.id, p));
                    break;
                }
                node = next;
            }
        }
        for s in specs {
            let mut seen = HashSet::new();
            for t in &s.traits {
                if !seen.insert(t.trait_type_id()) {
                    out.push(format!("mode {} sets trait {} twice", s.id, t.name()));
                }
            }
        }
        let parents: HashSet<Mode> = specs.iter().filter_map(|s| s.parent).collect();
        for (i, t) in transitions.iter().enumerate() {
            if !by_id.contains_key(&t.to) {
                out.push(format!("transition {i}: unknown target {}", t.to));
            } else if parents.contains(&t.to) {
                out.push(format!(
                    "transition {i}: target {} is a branch, not a leaf",
                    t.to
                ));
            }
            for f in &t.from {
                if !by_id.contains_key(f) {
                    out.push(format!("transition {i}: unknown source {f}"));
                }
            }
        }
        let mut claimed: HashMap<Priority, usize> = HashMap::new();
        for (i, t) in transitions.iter().enumerate() {
            if let Some(&other) = claimed.get(&t.priority) {
                out.push(format!(
                    "transitions → {} and → {} share priority {}",
                    transitions[other].to, t.to, t.priority
                ));
            } else {
                claimed.insert(t.priority, i);
            }
        }
        out
    }

    /// The transitions with every ranked one numbered: within each band, ordered by their relations
    /// (transitively) and given the band's base, +10, +20 … (closer when a band holds more than five,
    /// never past +40). Also what stops a band being ordered. Relations to moods outside `modes`
    /// (a module this catalog doesn't have) are moot.
    pub(crate) fn ranked(
        transitions: Vec<Transition>,
        modes: &HashSet<Mode>,
    ) -> (Vec<Transition>, Vec<String>) {
        let mut out = transitions.clone();
        let mut problems: Vec<String> = vec![];
        let mut bands: HashMap<Priority, Vec<usize>> = HashMap::new();
        let mut band_order: Vec<Priority> = vec![];
        for (i, t) in transitions.iter().enumerate() {
            let Some(band) = t.rank.as_ref().map(|r| r.band) else {
                continue;
            };
            if !bands.contains_key(&band) {
                band_order.push(band);
            }
            bands.entry(band).or_default().push(i);
        }
        for &band in &band_order {
            let members = &bands[&band];
            if members.len() > 41 {
                problems.push(format!("band {band} holds more than 41 ranked entries"));
                continue;
            }
            let mut by_mode: HashMap<Mode, Vec<usize>> = HashMap::new();
            for &i in members {
                by_mode.entry(transitions[i].to).or_default().push(i);
            }
            // An edge lower → higher.
            let mut higher: HashMap<usize, BTreeSet<usize>> = HashMap::new();
            let mut indegree: HashMap<usize, i64> = members.iter().map(|&m| (m, 0)).collect();
            for &i in members {
                let r = transitions[i].rank.as_ref().expect("a ranked member");
                for (others, beats) in [(&r.above, true), (&r.below, false)] {
                    for m in others {
                        let Some(js) = by_mode.get(m) else {
                            if modes.contains(m) {
                                problems.push(format!(
                                    "{} ranks against {}, which has no entry in band {}",
                                    transitions[i].to, m, band
                                ));
                            }
                            continue;
                        };
                        for &j in js {
                            if beats {
                                edge(&mut higher, &mut indegree, j, i);
                            } else {
                                edge(&mut higher, &mut indegree, i, j);
                            }
                        }
                    }
                }
            }
            // Lowest first; two ready at once can't be told apart.
            let mut ready: Vec<usize> = members
                .iter()
                .copied()
                .filter(|m| indegree[m] == 0)
                .collect();
            let mut order: Vec<usize> = vec![];
            let mut reported = false;
            while !ready.is_empty() {
                ready.sort();
                if ready.len() > 1 && !reported {
                    problems.push(format!(
                        "{} and {} (band {}): say which wins",
                        transitions[ready[0]].to, transitions[ready[1]].to, band
                    ));
                    reported = true;
                }
                let i = ready.remove(0);
                order.push(i);
                if let Some(hs) = higher.get(&i) {
                    for &j in hs {
                        let d = indegree.get_mut(&j).expect("a member");
                        *d -= 1;
                        if *d == 0 {
                            ready.push(j);
                        }
                    }
                }
            }
            if order.len() < members.len()
                && let Some(&first) = members.iter().find(|m| !order.contains(m))
            {
                problems.push(format!(
                    "ranks cycle in band {} through {}",
                    band, transitions[first].to
                ));
                // Numbered anyway, so no tie is reported on top.
                let rest: Vec<usize> = members
                    .iter()
                    .copied()
                    .filter(|m| !order.contains(m))
                    .collect();
                order.extend(rest);
            }
            let step: i64 = if members.len() <= 5 {
                10
            } else {
                std::cmp::max(1, 40 / (members.len() as i64 - 1))
            };
            for (k, &i) in order.iter().enumerate() {
                out[i].priority = band + step * k as i64;
            }
        }
        // A fixed number among a band's ranked entries would move relative to them whenever the band's
        // numbering changes (a new entry, a new relation), without a word: say so.
        for t in transitions.iter().filter(|t| t.rank.is_none()) {
            if let Some(band) = band_order
                .iter()
                .find(|b| t.priority.value >= b.value && t.priority.value <= b.value + 40)
            {
                problems.push(format!(
                    "{} has a fixed priority {} among band {}'s ranked entries: rank it instead",
                    t.to, t.priority, band
                ));
            }
        }
        (out, problems)
    }
}
