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
    private var props: [any Prop] = []
    private var owners = BehaviorCatalog.Owners()
    /// Which module registered each mode; the tree keeps it.
    private var modeOwners: [Mode: ModuleID] = [:]

    private init() {}

    /// A mode, with its entries; the clips of the gestures its lifecycle plays come along.
    public mutating func add(_ mode: ModeSpec) {
        modes.append(mode)
        modeOwners[mode.id] = module
        for case let lifecycle as UsesLifecycle in mode.traits { add(gestures: lifecycle.strategy.gestures) }
    }

    /// Owned by whichever module registers its target mode.
    public mutating func add(_ transition: Transition) { transitions.append(transition) }

    /// An activity (picked after those registered before it), with its clip.
    public mutating func add(_ activity: Activity) {
        activities.append(activity)
        owners.activities[activity.name] = module
        clips.append(activity.clipSpec)
    }

    /// A clip no activity or gesture brings: one a mode plays.
    public mutating func add(clip: ClipSpec) { clips.append(clip) }

    public mutating func add(projection: some Projection) { projections.append(projection) }

    /// A reaction rule, with the clips of its gestures.
    public mutating func add(reaction: some ReactionRule) {
        reactions.append(reaction)
        owners.reactions.append(module)
        add(gestures: reaction.gestures)
    }

    /// The clips of gestures, once each however many rules and modes play them. A different clip
    /// under an id already taken (another gesture's, an activity's) is kept too, so the check
    /// reports it as a duplicate instead of one silently playing the other.
    private mutating func add(gestures: [Gesture]) {
        for g in gestures {
            if let taken = clips.first(where: { $0.id == g.clip }), Self.same(taken, g.clipSpec) { continue }
            clips.append(g.clipSpec)
        }
    }

    private static func same(_ a: ClipSpec, _ b: ClipSpec) -> Bool {
        a.mirrorsRandomly == b.mirrorsRandomly && a.clip() == b.clip()
    }

    /// A layer applied after every layer added so far without an anchor.
    public mutating func add(layer: LayerSpec) { layers.append(layer) }

    /// A layer applied just before the layer named `name`, which any module may add.
    public mutating func add(layer: LayerSpec, before name: String) { anchored.append((layer: layer, anchor: name, after: false)) }

    /// A layer applied just after the layer named `name`, which any module may add.
    public mutating func add(layer: LayerSpec, after name: String) { anchored.append((layer: layer, anchor: name, after: true)) }

    /// A prop (reported after those registered before it).
    public mutating func add(prop: some Prop) {
        props.append(prop)
        owners.props.append(module)
    }

    /// The catalog of `modules`. Stops with every problem listed if they don't fit together.
    public static func build(_ modules: [any BehaviorModule]) -> BehaviorCatalog {
        let (b, tree, problems) = assemble(modules)
        guard let tree, problems.isEmpty else {
            preconditionFailure("Invalid behavior modules: \(problems.joined(separator: "; "))")
        }
        return BehaviorCatalog(modules: modules, modes: tree, activities: b.activities, clips: b.clips,
                               layers: b.layers, projections: b.projections, reactions: b.reactions,
                               props: b.props, owners: b.owners)
    }

    /// Everything wrong with `modules` together; empty when they build.
    public static func problems(_ modules: [any BehaviorModule]) -> [String] { assemble(modules).problems }

    /// Every module's parts with the layers placed, the tree (when it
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

        for t in b.transitions where b.modeOwners[t.to] == nil {
            problems.append("transition to \(t.to): no module registers that mode")
        }
        let transitions = b.transitions.filter { b.modeOwners[$0.to] != nil }
        let treeProblems = ModeTree.problems(specs: b.modes, transitions: transitions)
        // Each transition, a mode's entry or not, is owned by the module that registered its target.
        let tree = treeProblems.isEmpty ? ModeTree(specs: b.modes, transitions: transitions, owners: b.modeOwners) : nil
        problems += treeProblems
        problems += BehaviorCatalog.problems(modes: tree, activities: b.activities, clips: b.clips, layers: b.layers,
                                             reactions: b.reactions, props: b.props)
        for m in modules { problems += previewProblems(m.previews) }
        return (b, tree, problems)
    }

    /// Everything wrong with one module's previews.
    private static func previewProblems(_ previews: [BehaviorPreview]) -> [String] {
        var out: [String] = []
        var ids = Set<String>()
        for p in previews {
            if !ids.insert(p.id).inserted { out.append("duplicate preview \(p.id)") }
            if p.skip > BehaviorPreview.maxSkip { out.append("preview \(p.id): skip over 15 minutes") }
            if p.skip < 0 { out.append("preview \(p.id): negative skip") }
            if p.length <= 0 { out.append("preview \(p.id): no length") }
            if p.shows.isEmpty { out.append("preview \(p.id): shows nothing") }
        }
        return out
    }
}
