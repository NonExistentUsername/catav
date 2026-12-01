import Foundation

/// Collects the parts each module registers, in any order, and assembles the catalog. Parts keep
/// their registration order, and the module list's order is the global order. Layer anchors
/// resolve once every module has registered; everything is checked once, at the end.
public struct CatalogBuilder {
    /// The module registering now.
    private var module = ModuleID.core
    private var modes: [ModeSpec] = []
    private var transitions: [Transition] = []
    private var activities: [Activity] = []
    private var clips: [ClipSpec] = []
    /// The layers added without an anchor, in order; the anchored ones are placed around them.
    private var layers: [LayerSpec] = []
    private var anchored: [(layer: LayerSpec, anchor: String, after: Bool)] = []
    private var projections: [any Projection] = []
    private var reactions: [any ReactionRule] = []
    private var propSources: [any PropSource] = []
    private var props: [PropSpec] = []
    private var owners = BehaviorCatalog.Owners()

    private init() {}

    public mutating func add(_ mode: ModeSpec) {
        modes.append(mode)
        owners.modes[mode.id] = module
    }

    /// Owned by whichever module registers its target mode.
    public mutating func add(_ transition: Transition) { transitions.append(transition) }

    /// An activity (picked after those registered before it) and its clip.
    public mutating func add(_ activity: Activity, clip: ClipSpec) {
        activities.append(activity)
        owners.activities[activity.name] = module
        clips.append(clip)
    }

    /// A clip no activity brings: a gesture's, or one a mode plays.
    public mutating func add(clip: ClipSpec) { clips.append(clip) }

    public mutating func add(projection: some Projection) { projections.append(projection) }

    public mutating func add(reaction: some ReactionRule) {
        reactions.append(reaction)
        owners.reactions.append(module)
    }

    /// A layer applied after every layer added so far without an anchor.
    public mutating func add(layer: LayerSpec) { layers.append(layer) }

    /// A layer applied just before the layer named `name`, which any module may add.
    public mutating func add(layer: LayerSpec, before name: String) { anchored.append((layer: layer, anchor: name, after: false)) }

    /// A layer applied just after the layer named `name`, which any module may add.
    public mutating func add(layer: LayerSpec, after name: String) { anchored.append((layer: layer, anchor: name, after: true)) }

    public mutating func add(prop: PropSpec) { props.append(prop) }

    public mutating func add(propSource: some PropSource) {
        propSources.append(propSource)
        owners.propSources.append(module)
    }

    /// The catalog of `modules`. Stops with every problem listed if they don't fit together.
    public static func build(_ modules: [any BehaviorModule]) -> BehaviorCatalog {
        let (b, tree, problems) = assemble(modules)
        guard let tree, problems.isEmpty else {
            preconditionFailure("Invalid behavior modules: \(problems.joined(separator: "; "))")
        }
        return BehaviorCatalog(modules: modules, modes: tree, activities: b.activities, clips: b.clips,
                               layers: b.layers, projections: b.projections, reactions: b.reactions,
                               propSources: b.propSources, props: b.props, owners: b.owners)
    }

    /// Everything wrong with `modules` together; empty when they build.
    public static func problems(_ modules: [any BehaviorModule]) -> [String] { assemble(modules).problems }

    /// Every module's parts with the layers placed and the transitions owned, the tree (when it
    /// can be built) and every problem.
    private static func assemble(_ modules: [any BehaviorModule]) -> (builder: CatalogBuilder, tree: ModeTree?, problems: [String]) {
        var problems: [String] = []
        var seen = Set<ModuleID>()
        for m in modules where !seen.insert(m.id).inserted { problems.append("duplicate module \(m.id)") }

        var b = CatalogBuilder()
        for m in modules {
            b.module = m.id
            m.register(into: &b)
        }

        // Each layer comes with those anchored to it (and to them, …) just before and after it.
        var before: [String: [LayerSpec]] = [:], after: [String: [LayerSpec]] = [:]
        for a in b.anchored {
            if a.after { after[a.anchor, default: []].append(a.layer) } else { before[a.anchor, default: []].append(a.layer) }
        }
        func placed(_ l: LayerSpec) -> [LayerSpec] {
            let pre = before.removeValue(forKey: l.name) ?? [], post = after.removeValue(forKey: l.name) ?? []
            return pre.flatMap(placed) + [l] + post.flatMap(placed)
        }
        b.layers = b.layers.flatMap(placed)
        for a in b.anchored where (a.after ? after : before)[a.anchor] != nil {
            problems.append("layer \(a.layer.name): no layer \(a.anchor) to go \(a.after ? "after" : "before")")
        }

        for (i, t) in b.transitions.enumerated() {
            if let owner = b.owners.modes[t.to] { b.transitions[i].owner = owner }
            else { problems.append("transition to \(t.to): no module registers that mode") }
        }
        let transitions = b.transitions.filter { b.owners.modes[$0.to] != nil }
        let treeProblems = ModeTree.problems(specs: b.modes, transitions: transitions)
        let tree = treeProblems.isEmpty ? ModeTree(specs: b.modes, transitions: transitions) : nil
        problems += treeProblems
        problems += BehaviorCatalog.problems(modes: tree, activities: b.activities, clips: b.clips, layers: b.layers,
                                             reactions: b.reactions, propSources: b.propSources, props: b.props)
        return (b, tree, problems)
    }
}
