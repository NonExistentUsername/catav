import Foundation

/// Everything the cat can do: its modes, its activities, the clips that animate them, the
/// animation layers, the projections that keep its facts current and its reaction rules.
/// Validated once, when built; the brain, animator and view all read the same catalog.
public struct BehaviorCatalog: Sendable {
    /// The modules it was built from, in order (none when built from parts).
    public let modules: [any BehaviorModule]
    public let modes: ModeTree
    /// In pick order (the order affects which activity a given random draw picks).
    public let activities: [Activity]
    public let clips: [ClipID: ClipSpec]
    /// The animator's layers, in the order they apply each frame.
    public let layers: [LayerSpec]
    /// The projections, in the order each stimulus and tick reaches them.
    public let projections: [any Projection]
    /// The reaction rules, in the order the brain asks them.
    public let reactions: [any ReactionRule]
    /// The objects the cat can have, in the order the brain reports them.
    public let props: [any Prop]
    /// Which module registered each part.
    let owners: Owners

    /// Which module registered each part (the modes' owners are the tree's). An activity with no
    /// entry belongs to core.
    struct Owners: Sendable {
        /// By activity name.
        var activities: [String: ModuleID] = [:]
        /// Parallel to `reactions`: one owner each, in the same order.
        var reactions: [ModuleID] = []
        /// Parallel to `props`: one owner each, in the same order.
        var props: [ModuleID] = []
    }

    /// A catalog from parts rather than modules; every part belongs to core, so no switch reaches
    /// it. Tests only: a real behavior is a module (`CatalogBuilder.build`).
    init(modes: ModeTree, activities: [Activity], clips: [ClipSpec], layers: [LayerSpec] = LayerSpec.standard,
         projections: [any Projection] = BehaviorCatalog.standardProjections,
         reactions: [any ReactionRule] = BehaviorCatalog.standard.reactions,
         props: [any Prop] = []) {
        self.init(modules: [], modes: modes, activities: activities, clips: clips, layers: layers,
                  projections: projections, reactions: reactions, props: props,
                  owners: Owners(reactions: reactions.map { _ in .core }, props: props.map { _ in .core }))
    }

    /// Checks the parts, then assembles them.
    init(modules: [any BehaviorModule], modes: ModeTree, activities: [Activity], clips: [ClipSpec], layers: [LayerSpec],
         projections: [any Projection], reactions: [any ReactionRule], props: [any Prop], owners: Owners) {
        let problems = Self.problems(modes: modes, activities: activities, clips: clips, layers: layers,
                                     reactions: reactions, props: props)
        precondition(problems.isEmpty, "Invalid behavior catalog: \(problems.joined(separator: "; "))")
        // The switches pair each reaction and prop with its owner; a missing owner would drop parts silently.
        precondition(owners.reactions.count == reactions.count && owners.props.count == props.count,
                     "Behavior catalog: owners misaligned with reactions or props")
        self.modules = modules
        self.modes = modes
        self.activities = activities
        self.clips = Dictionary(uniqueKeysWithValues: clips.map { ($0.id, $0) })
        self.layers = layers
        self.projections = projections
        self.reactions = reactions
        self.props = props
        self.owners = owners
    }

    /// The module that registered `mode`.
    public func owner(of mode: Mode) -> ModuleID { modes.owner(of: mode) }

    /// The module that registered `activity`.
    public func owner(of activity: Activity) -> ModuleID { owners.activities[activity.name] ?? .core }

    /// This catalog with some parts replaced; everything else, and who owns it, carried over.
    /// Parts added through `adding(…)` belong to core, so no switch reaches them: tests only.
    private func rebuilt(modes: ModeTree? = nil, activities: [Activity]? = nil, clips: [ClipSpec]? = nil,
                         layers: [LayerSpec]? = nil, projections: [any Projection]? = nil,
                         reactions: [any ReactionRule]? = nil, props: [any Prop]? = nil,
                         owners: Owners? = nil) -> BehaviorCatalog {
        BehaviorCatalog(modules: modules, modes: modes ?? self.modes, activities: activities ?? self.activities,
                        clips: clips ?? Array(self.clips.values), layers: layers ?? self.layers,
                        projections: projections ?? self.projections, reactions: reactions ?? self.reactions,
                        props: props ?? self.props, owners: owners ?? self.owners)
    }

    /// This catalog with a different mode tree. Tests only, like the `adding(…)` family.
    func with(modes: ModeTree) -> BehaviorCatalog { rebuilt(modes: modes) }

    /// This catalog with one more activity (picked after the existing ones) and its clip.
    func adding(_ activity: Activity) -> BehaviorCatalog {
        rebuilt(activities: activities + [activity], clips: Array(clips.values) + [activity.clipSpec])
    }

    /// This catalog with `layer` applied just before the layer named `name`.
    func adding(layer: LayerSpec, before name: String) -> BehaviorCatalog {
        guard let i = layers.firstIndex(where: { $0.name == name }) else { preconditionFailure("No animation layer named \(name)") }
        var layers = self.layers
        layers.insert(layer, at: i)
        return rebuilt(layers: layers)
    }

    /// This catalog with `layer` applied just after the layer named `name`.
    func adding(layer: LayerSpec, after name: String) -> BehaviorCatalog {
        guard let i = layers.firstIndex(where: { $0.name == name }) else { preconditionFailure("No animation layer named \(name)") }
        var layers = self.layers
        layers.insert(layer, at: i + 1)
        return rebuilt(layers: layers)
    }

    /// This catalog with one more projection (reached after the existing ones).
    func adding(projection: some Projection) -> BehaviorCatalog { rebuilt(projections: projections + [projection]) }

    /// This catalog with one more reaction rule (asked after the existing ones) and the clips of
    /// any new gestures it plays.
    func adding(reaction: some ReactionRule, clips: [ClipSpec] = []) -> BehaviorCatalog {
        var owners = self.owners
        owners.reactions.append(.core)
        return rebuilt(clips: Array(self.clips.values) + clips, reactions: reactions + [reaction], owners: owners)
    }

    /// This catalog with one more prop (reported after the existing ones).
    func adding(prop: some Prop) -> BehaviorCatalog {
        var owners = self.owners
        owners.props.append(.core)
        return rebuilt(props: props + [prop], owners: owners)
    }

    /// Everything wrong with a catalog definition; empty when it is valid. With no `modes` (a tree
    /// that couldn't be built), the modes' clips go unchecked. Modules are checked with
    /// `CatalogBuilder.problems`.
    static func problems(modes: ModeTree?, activities: [Activity], clips: [ClipSpec],
                         layers: [LayerSpec] = LayerSpec.standard,
                         reactions: [any ReactionRule] = BehaviorCatalog.standard.reactions,
                         props: [any Prop] = []) -> [String] {
        var out: [String] = []
        var ids = Set<ClipID>()
        for c in clips where !ids.insert(c.id).inserted { out.append("duplicate clip \(c.id)") }
        var names = Set<String>()
        for a in activities where !names.insert(a.name).inserted { out.append("duplicate activity \(a.name)") }
        if activities.isEmpty { out.append("no activities") }
        for a in activities where !ids.contains(a.clip) { out.append("activity \(a.name): unknown clip \(a.clip)") }
        for rule in reactions {
            for g in rule.gestures where !ids.contains(g.clip) {
                out.append("reaction \(type(of: rule)): gesture \(g.name): unknown clip \(g.clip)")
            }
        }
        let resolvedModes = modes.map { tree in tree.specs.map { tree.resolved($0.id) } } ?? []
        for r in resolvedModes {
            let lifecycle = r[AnimationLifecycle.self]
            let used = [lifecycle.clipOnEnter].compactMap { $0 } + lifecycle.clipsClearedOnExit
                + (r[Kneading.self].after != nil ? [ClipID.knead] : [])
            for id in used where !ids.contains(id) { out.append("mode \(r.id): unknown clip \(id)") }
            for g in r[UsesLifecycle.self].strategy.gestures where !ids.contains(g.clip) {
                out.append("mode \(r.id): gesture \(g.name): unknown clip \(g.clip)")
            }
        }
        var layerNames = Set<String>()
        for l in layers where !layerNames.insert(l.name).inserted { out.append("duplicate layer \(l.name)") }
        var propIDs = Set<PropID>()
        for p in props where !propIDs.insert(p.id).inserted { out.append("duplicate prop \(p.id)") }
        return out
    }
}
