import Foundation

/// Everything the cat can do: its modes, its activities, the clips that animate them, the
/// animation layers, the projections that keep its facts current and its reaction rules.
/// Validated once, when built; the brain, animator and view all read the same catalog.
public struct BehaviorCatalog: Sendable {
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
    /// What decides, from facts, which props are beside the cat.
    public let propSources: [any PropSource]
    /// How each prop is drawn.
    public let props: [PropID: PropSpec]

    public init(modes: ModeTree, activities: [Activity], clips: [ClipSpec], layers: [LayerSpec] = LayerSpec.standard,
                projections: [any Projection] = BehaviorCatalog.standardProjections,
                reactions: [any ReactionRule] = BehaviorCatalog.standardReactions,
                propSources: [any PropSource] = [], props: [PropSpec] = []) {
        let problems = Self.problems(modes: modes, activities: activities, clips: clips, layers: layers,
                                     reactions: reactions, propSources: propSources, props: props)
        precondition(problems.isEmpty, "Invalid behavior catalog: \(problems.joined(separator: "; "))")
        self.modes = modes
        self.activities = activities
        self.clips = Dictionary(uniqueKeysWithValues: clips.map { ($0.id, $0) })
        self.layers = layers
        self.projections = projections
        self.reactions = reactions
        self.propSources = propSources
        self.props = Dictionary(uniqueKeysWithValues: props.map { ($0.id, $0) })
    }

    /// This catalog with some parts replaced; everything else carried over.
    private func rebuilt(modes: ModeTree? = nil, activities: [Activity]? = nil, clips: [ClipSpec]? = nil,
                         layers: [LayerSpec]? = nil, projections: [any Projection]? = nil,
                         reactions: [any ReactionRule]? = nil, propSources: [any PropSource]? = nil,
                         props: [PropSpec]? = nil) -> BehaviorCatalog {
        BehaviorCatalog(modes: modes ?? self.modes, activities: activities ?? self.activities,
                        clips: clips ?? Array(self.clips.values), layers: layers ?? self.layers,
                        projections: projections ?? self.projections, reactions: reactions ?? self.reactions,
                        propSources: propSources ?? self.propSources, props: props ?? Array(self.props.values))
    }

    /// This catalog with a different mode tree.
    public func with(modes: ModeTree) -> BehaviorCatalog { rebuilt(modes: modes) }

    /// This catalog with one more activity (picked after the existing ones) and its clip.
    public func adding(_ activity: Activity, clip: ClipSpec) -> BehaviorCatalog {
        rebuilt(activities: activities + [activity], clips: Array(clips.values) + [clip])
    }

    /// This catalog with `layer` applied just before the layer named `name`.
    public func adding(layer: LayerSpec, before name: String) -> BehaviorCatalog {
        guard let i = layers.firstIndex(where: { $0.name == name }) else { preconditionFailure("No animation layer named \(name)") }
        var layers = self.layers
        layers.insert(layer, at: i)
        return rebuilt(layers: layers)
    }

    /// This catalog with `layer` applied just after the layer named `name`.
    public func adding(layer: LayerSpec, after name: String) -> BehaviorCatalog {
        guard let i = layers.firstIndex(where: { $0.name == name }) else { preconditionFailure("No animation layer named \(name)") }
        var layers = self.layers
        layers.insert(layer, at: i + 1)
        return rebuilt(layers: layers)
    }

    /// This catalog with one more projection (reached after the existing ones).
    public func adding(projection: some Projection) -> BehaviorCatalog { rebuilt(projections: projections + [projection]) }

    /// This catalog with one more reaction rule (asked after the existing ones) and the clips of
    /// any new gestures it plays.
    public func adding(reaction: some ReactionRule, clips: [ClipSpec] = []) -> BehaviorCatalog {
        rebuilt(clips: Array(self.clips.values) + clips, reactions: reactions + [reaction])
    }

    /// This catalog with one more prop source.
    public func adding(propSource: some PropSource) -> BehaviorCatalog { rebuilt(propSources: propSources + [propSource]) }

    /// This catalog with one more prop drawing.
    public func adding(prop: PropSpec) -> BehaviorCatalog { rebuilt(props: Array(props.values) + [prop]) }

    /// Everything wrong with a catalog definition; empty when it is valid.
    public static func problems(modes: ModeTree, activities: [Activity], clips: [ClipSpec],
                                layers: [LayerSpec] = LayerSpec.standard,
                                reactions: [any ReactionRule] = BehaviorCatalog.standardReactions,
                                propSources: [any PropSource] = [], props: [PropSpec] = []) -> [String] {
        var out: [String] = []
        var ids = Set<ClipID>()
        for c in clips where !ids.insert(c.id).inserted { out.append("duplicate clip \(c.id)") }
        var names = Set<String>()
        for a in activities where !names.insert(a.name).inserted { out.append("duplicate activity \(a.name)") }
        if activities.isEmpty { out.append("no activities") }
        if !activities.contains(where: { $0.weight > 0 }) { out.append("no activity can be picked while awake (all weights 0)") }
        if !activities.contains(where: { $0.sleepyWeight > 0 }) { out.append("no activity can be picked when sleepy (all sleepy weights 0)") }
        for a in activities where !ids.contains(a.clip) { out.append("activity \(a.name): unknown clip \(a.clip)") }
        for rule in reactions {
            for g in rule.gestures where !ids.contains(g.clip) {
                out.append("reaction \(type(of: rule)): gesture \(g.name): unknown clip \(g.clip)")
            }
        }
        for c in clips where c.clip().id != c.id { out.append("clip \(c.id) builds a clip named \(c.clip().id)") }
        for m in modes.specs {
            let r = modes.resolved(m.id)
            let lifecycle = r[AnimationLifecycle.self]
            let used = [lifecycle.clipOnEnter].compactMap { $0 } + lifecycle.clipsClearedOnExit
                + (r[Kneading.self].after != nil ? [ClipID.knead] : [])
            for id in used where !ids.contains(id) { out.append("mode \(m.id): unknown clip \(id)") }
            for g in r[UsesLifecycle.self].strategy.gestures where !ids.contains(g.clip) {
                out.append("mode \(m.id): gesture \(g.name): unknown clip \(g.clip)")
            }
        }
        var layerNames = Set<String>()
        for l in layers where !layerNames.insert(l.name).inserted { out.append("duplicate layer \(l.name)") }
        var propIDs = Set<PropID>()
        for p in props where !propIDs.insert(p.id).inserted { out.append("duplicate prop \(p.id)") }
        for source in propSources {
            for id in source.props where !propIDs.contains(id) { out.append("prop source \(type(of: source)): unknown prop \(id)") }
        }
        return out
    }
}
