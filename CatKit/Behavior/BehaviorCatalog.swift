import Foundation

/// Everything the cat can do: its modes, its activities and the clips that animate them.
/// Validated once, when built; the brain, animator and view all read the same catalog.
public struct BehaviorCatalog: Sendable {
    public let modes: ModeTree
    /// In pick order (the order affects which activity a given random draw picks).
    public let activities: [Activity]
    public let clips: [ClipID: ClipSpec]

    public init(modes: ModeTree, activities: [Activity], clips: [ClipSpec]) {
        let problems = Self.problems(modes: modes, activities: activities, clips: clips)
        precondition(problems.isEmpty, "Invalid behavior catalog: \(problems.joined(separator: "; "))")
        self.modes = modes
        self.activities = activities
        self.clips = Dictionary(uniqueKeysWithValues: clips.map { ($0.id, $0) })
    }

    /// This catalog with a different mode tree.
    public func with(modes: ModeTree) -> BehaviorCatalog {
        BehaviorCatalog(modes: modes, activities: activities, clips: Array(clips.values))
    }

    /// This catalog with one more activity (picked after the existing ones) and its clip.
    public func adding(_ activity: Activity, clip: ClipSpec) -> BehaviorCatalog {
        BehaviorCatalog(modes: modes, activities: activities + [activity], clips: Array(clips.values) + [clip])
    }

    /// Everything wrong with a catalog definition; empty when it is valid.
    public static func problems(modes: ModeTree, activities: [Activity], clips: [ClipSpec]) -> [String] {
        var out: [String] = []
        var ids = Set<ClipID>()
        for c in clips where !ids.insert(c.id).inserted { out.append("duplicate clip \(c.id)") }
        var names = Set<String>()
        for a in activities where !names.insert(a.name).inserted { out.append("duplicate activity \(a.name)") }
        if activities.isEmpty { out.append("no activities") }
        if !activities.contains(where: { $0.weight > 0 }) { out.append("no activity can be picked while awake (all weights 0)") }
        if !activities.contains(where: { $0.sleepyWeight > 0 }) { out.append("no activity can be picked when sleepy (all sleepy weights 0)") }
        for a in activities where !ids.contains(a.clip) { out.append("activity \(a.name): unknown clip \(a.clip)") }
        for g in CatBrain.emittedGestures where !ids.contains(g.clip) { out.append("gesture \(g.name): unknown clip \(g.clip)") }
        for c in clips where c.clip().id != c.id { out.append("clip \(c.id) builds a clip named \(c.clip().id)") }
        for m in modes.specs {
            let r = modes.resolved(m.id)
            let lifecycle = r[AnimationLifecycle.self]
            let used = [lifecycle.clipOnEnter].compactMap { $0 } + lifecycle.clipsClearedOnExit
                + (r[Kneading.self].after != nil ? [ClipID.knead] : [])
            for id in used where !ids.contains(id) { out.append("mode \(m.id): unknown clip \(id)") }
        }
        return out
    }
}
