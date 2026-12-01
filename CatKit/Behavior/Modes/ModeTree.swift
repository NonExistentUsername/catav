import Foundation

/// One node of the behavior tree. Its traits override the same traits of its ancestors, one trait
/// at a time; traits it doesn't list are inherited, else standard.
public struct ModeSpec: Sendable {
    public var id: Mode
    public var parent: Mode?
    public var traits: [any Trait]

    public init(id: Mode, parent: Mode? = nil, traits: [any Trait] = []) {
        self.id = id
        self.parent = parent
        self.traits = traits
    }
}

/// A mode with its traits merged down from its ancestors. Computed once per tree.
public struct ResolvedMode: Sendable {
    /// The mode, its parent, … up to the root.
    public let path: [Mode]
    public let traits: Traits

    public var id: Mode { path[0] }
    public subscript<T: Trait>(_ type: T.Type) -> T { traits[type] }
}

/// "From any of these modes (or their descendants), go to `to` when the condition holds."
public struct Transition: Sendable {
    public var from: Set<Mode>
    public var to: Mode
    public var when: any Condition
    /// Higher priorities are tried first; see `Priority` for the bands.
    public var priority: Priority
    /// The module that registered the target mode (set by `CatalogBuilder`).
    public var owner: ModuleID = .core

    /// `from` defaults to the root: the transition applies in every mode.
    public init(from: Set<Mode> = [.cat], to: Mode, when: some Condition, priority: Priority) {
        self.from = from
        self.to = to
        self.when = when
        self.priority = priority
    }
}

/// The cat's modes as a tree, and the table of transitions between them, ordered by priority.
/// Each tick the brain takes the highest-priority transition that applies to the current mode and
/// whose condition holds. The animator, view and menu read the current mode's resolved traits.
public struct ModeTree: Sendable {
    public let specs: [ModeSpec]
    public let transitions: [Transition]

    private let root: Mode
    private let resolvedModes: [Mode: ResolvedMode]
    /// For each mode, the indexes of transitions whose `from` contains it or an ancestor.
    private let applicable: [Mode: [Int]]

    public init(specs: [ModeSpec], transitions: [Transition]) {
        let problems = Self.problems(specs: specs, transitions: transitions)
        precondition(problems.isEmpty, "Invalid behavior tree: \(problems.joined(separator: "; "))")
        self.specs = specs
        // Highest priority first; `problems` guarantees no two share one, so the order is total.
        let transitions = transitions.sorted { $0.priority > $1.priority }
        self.transitions = transitions

        let byID = Dictionary(uniqueKeysWithValues: specs.map { ($0.id, $0) })
        root = specs.first { $0.parent == nil }!.id
        var resolved: [Mode: ResolvedMode] = [:]
        var applicable: [Mode: [Int]] = [:]
        for s in specs {
            var path = [s.id]
            while let p = byID[path[path.count - 1]]?.parent { path.append(p) }
            let chain = path.map { byID[$0]! }
            let traits = chain.reversed().reduce(Traits()) { $0.merging(Traits($1.traits)) }
            resolved[s.id] = ResolvedMode(path: path, traits: traits)
            applicable[s.id] = transitions.indices.filter { i in path.contains { transitions[i].from.contains($0) } }
        }
        resolvedModes = resolved
        self.applicable = applicable
    }

    /// The mode's traits, own and inherited. A mode the tree doesn't know gets the root's.
    public func resolved(_ id: Mode) -> ResolvedMode {
        resolvedModes[id] ?? resolvedModes[root]!
    }

    /// Whether `state` is `ancestor` or lies beneath it.
    public func isIn(_ state: Mode, _ ancestor: Mode) -> Bool {
        resolvedModes[state]?.path.contains(ancestor) ?? (ancestor == root)
    }

    /// The highest-priority transition that applies to `current` and whose condition holds, if any.
    public func winningTransition(current: Mode, facts: BrainFacts, at t: TimeInterval) -> Transition? {
        for i in applicable[current] ?? applicable[root]! where transitions[i].when.holds(facts, at: t) {
            return transitions[i]
        }
        return nil
    }

    /// The mode to be in now: the winning transition's target, else `current`.
    public func select(current: Mode, facts: BrainFacts, at t: TimeInterval) -> Mode {
        winningTransition(current: current, facts: facts, at: t)?.to ?? current
    }

    /// This tree with one more mode.
    public func adding(_ spec: ModeSpec) -> ModeTree {
        ModeTree(specs: specs + [spec], transitions: transitions)
    }

    /// This tree with one more transition, placed by its priority.
    public func adding(transition: Transition) -> ModeTree {
        ModeTree(specs: specs, transitions: transitions + [transition])
    }

    /// Everything wrong with a tree definition; empty when it is valid.
    public static func problems(specs: [ModeSpec], transitions: [Transition]) -> [String] {
        var out: [String] = []
        var byID: [Mode: ModeSpec] = [:]
        for s in specs {
            if byID[s.id] != nil { out.append("duplicate mode \(s.id)") }
            byID[s.id] = s
        }
        let roots = specs.filter { $0.parent == nil }
        if roots.count != 1 { out.append("expected one root, found \(roots.map(\.id))") }
        for s in specs {
            if let p = s.parent, byID[p] == nil { out.append("\(s.id): unknown parent \(p)") }
            var seen: Set<Mode> = [s.id]
            var node = s
            while let p = node.parent, let next = byID[p] {
                if !seen.insert(p).inserted { out.append("\(s.id): parent cycle through \(p)"); break }
                node = next
            }
        }
        for s in specs {
            var seen = Set<ObjectIdentifier>()
            for t in s.traits where !seen.insert(ObjectIdentifier(type(of: t))).inserted {
                out.append("mode \(s.id) sets trait \(type(of: t)) twice")
            }
        }
        let parents = Set(specs.compactMap(\.parent))
        for (i, t) in transitions.enumerated() {
            if byID[t.to] == nil { out.append("transition \(i): unknown target \(t.to)") }
            else if parents.contains(t.to) { out.append("transition \(i): target \(t.to) is a branch, not a leaf") }
            for f in t.from where byID[f] == nil { out.append("transition \(i): unknown source \(f)") }
        }
        var claimed: [Priority: Int] = [:]
        for (i, t) in transitions.enumerated() {
            if let other = claimed[t.priority] {
                out.append("transitions → \(transitions[other].to) and → \(t.to) share priority \(t.priority)")
            } else {
                claimed[t.priority] = i
            }
        }
        return out
    }
}
