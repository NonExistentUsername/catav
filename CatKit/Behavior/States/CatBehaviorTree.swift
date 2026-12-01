import Foundation

/// One node of the behavior tree. Any strategy left `nil` is inherited from the nearest ancestor
/// that sets it; the root sets them all.
public struct StateSpec: Sendable {
    public var id: CatMood
    public var parent: CatMood?

    // Brain.
    public var lifecycle: (any StateLifecycle)?
    public var idleActions: (any IdleActionStrategy)?
    public var gaze: (any GazeStrategy)?
    public var purrs: Bool?
    /// Reports the in-the-zone focus while in this state.
    public var showsFocus: Bool?

    // Animator.
    public var pose: (any PoseStrategy)?
    public var life: LifeProfile?
    public var animation: AnimationLifecycle?

    // View and menu.
    public var frameRate: FrameRatePreference?
    public var statusText: String?

    public init(id: CatMood, parent: CatMood? = nil,
                lifecycle: (any StateLifecycle)? = nil, idleActions: (any IdleActionStrategy)? = nil,
                gaze: (any GazeStrategy)? = nil, purrs: Bool? = nil, showsFocus: Bool? = nil,
                pose: (any PoseStrategy)? = nil, life: LifeProfile? = nil, animation: AnimationLifecycle? = nil,
                frameRate: FrameRatePreference? = nil, statusText: String? = nil) {
        self.id = id
        self.parent = parent
        self.lifecycle = lifecycle
        self.idleActions = idleActions
        self.gaze = gaze
        self.purrs = purrs
        self.showsFocus = showsFocus
        self.pose = pose
        self.life = life
        self.animation = animation
        self.frameRate = frameRate
        self.statusText = statusText
    }
}

/// A state with every strategy filled in from its ancestors. Computed once per tree.
public struct ResolvedState: Sendable {
    /// The state, its parent, … up to the root.
    public let path: [CatMood]
    public let lifecycle: any StateLifecycle
    public let idleActions: any IdleActionStrategy
    public let gaze: any GazeStrategy
    public let purrs: Bool
    public let showsFocus: Bool
    public let pose: any PoseStrategy
    public let life: LifeProfile
    public let animation: AnimationLifecycle
    public let frameRate: FrameRatePreference
    public let statusText: String

    public var id: CatMood { path[0] }
}

/// "From any of these states (or their descendants), go to `to` when the guard holds."
public struct Transition: Sendable {
    public var from: Set<CatMood>
    public var to: CatMood
    public var when: any TransitionGuard

    /// `from` defaults to the root: the transition applies in every state.
    public init(from: Set<CatMood> = [.cat], to: CatMood, when: some TransitionGuard) {
        self.from = from
        self.to = to
        self.when = when
    }
}

/// The cat's states as a tree, and the ordered table of transitions between them.
/// Each tick the brain takes the first transition that applies to the current state and whose
/// guard holds. The animator, view and menu read the current state's resolved strategies.
public struct CatBehaviorTree: Sendable {
    public let states: [StateSpec]
    public let transitions: [Transition]

    private let root: CatMood
    private let resolvedStates: [CatMood: ResolvedState]
    /// For each state, the indexes of transitions whose `from` contains it or an ancestor.
    private let applicable: [CatMood: [Int]]

    public init(states: [StateSpec], transitions: [Transition]) {
        let problems = Self.problems(states: states, transitions: transitions)
        precondition(problems.isEmpty, "Invalid behavior tree: \(problems.joined(separator: "; "))")
        self.states = states
        self.transitions = transitions

        let byID = Dictionary(uniqueKeysWithValues: states.map { ($0.id, $0) })
        root = states.first { $0.parent == nil }!.id
        var resolved: [CatMood: ResolvedState] = [:]
        var applicable: [CatMood: [Int]] = [:]
        for s in states {
            var path = [s.id]
            while let p = byID[path[path.count - 1]]?.parent { path.append(p) }
            let chain = path.map { byID[$0]! }
            func first<T>(_ field: (StateSpec) -> T?) -> T { chain.lazy.compactMap(field).first! }
            resolved[s.id] = ResolvedState(
                path: path,
                lifecycle: first(\.lifecycle), idleActions: first(\.idleActions), gaze: first(\.gaze),
                purrs: first(\.purrs), showsFocus: first(\.showsFocus),
                pose: first(\.pose), life: first(\.life), animation: first(\.animation),
                frameRate: first(\.frameRate), statusText: first(\.statusText))
            applicable[s.id] = transitions.indices.filter { i in path.contains { transitions[i].from.contains($0) } }
        }
        resolvedStates = resolved
        self.applicable = applicable
    }

    /// The state's strategies. A state the tree doesn't know gets the root's.
    public func resolved(_ id: CatMood) -> ResolvedState {
        resolvedStates[id] ?? resolvedStates[root]!
    }

    /// Whether `state` is `ancestor` or lies beneath it.
    public func isIn(_ state: CatMood, _ ancestor: CatMood) -> Bool {
        resolvedStates[state]?.path.contains(ancestor) ?? (ancestor == root)
    }

    /// The state to be in now: the first applicable transition whose guard holds, else `current`.
    /// Guards run in table order and may update `facts`, so only the ones reached are evaluated.
    public func select(current: CatMood, facts: inout BrainFacts, at t: TimeInterval) -> CatMood {
        for i in applicable[current] ?? applicable[root]! where transitions[i].when.holds(&facts, at: t) {
            return transitions[i].to
        }
        return current
    }

    /// This tree with one more state.
    public func adding(_ spec: StateSpec) -> CatBehaviorTree {
        CatBehaviorTree(states: states + [spec], transitions: transitions)
    }

    /// This tree with `transition` inserted into the table at `index` (earlier = higher priority).
    public func inserting(_ transition: Transition, at index: Int) -> CatBehaviorTree {
        var table = transitions
        table.insert(transition, at: index)
        return CatBehaviorTree(states: states, transitions: table)
    }

    /// Everything wrong with a tree definition; empty when it is valid.
    public static func problems(states: [StateSpec], transitions: [Transition]) -> [String] {
        var out: [String] = []
        var byID: [CatMood: StateSpec] = [:]
        for s in states {
            if byID[s.id] != nil { out.append("duplicate state \(s.id)") }
            byID[s.id] = s
        }
        let roots = states.filter { $0.parent == nil }
        if roots.count != 1 { out.append("expected one root, found \(roots.map(\.id))") }
        for s in states {
            if let p = s.parent, byID[p] == nil { out.append("\(s.id): unknown parent \(p)") }
            var seen: Set<CatMood> = [s.id]
            var node = s
            while let p = node.parent, let next = byID[p] {
                if !seen.insert(p).inserted { out.append("\(s.id): parent cycle through \(p)"); break }
                node = next
            }
        }
        if let r = roots.first {
            let missing = [("lifecycle", r.lifecycle == nil), ("idleActions", r.idleActions == nil), ("gaze", r.gaze == nil),
                           ("purrs", r.purrs == nil), ("showsFocus", r.showsFocus == nil), ("pose", r.pose == nil),
                           ("life", r.life == nil), ("animation", r.animation == nil),
                           ("frameRate", r.frameRate == nil), ("statusText", r.statusText == nil)]
                .filter(\.1).map(\.0)
            if !missing.isEmpty { out.append("root \(r.id) must set \(missing.joined(separator: ", "))") }
        }
        let parents = Set(states.compactMap(\.parent))
        for (i, t) in transitions.enumerated() {
            if byID[t.to] == nil { out.append("transition \(i): unknown target \(t.to)") }
            else if parents.contains(t.to) { out.append("transition \(i): target \(t.to) is a branch, not a leaf") }
            for f in t.from where byID[f] == nil { out.append("transition \(i): unknown source \(f)") }
        }
        return out
    }
}
