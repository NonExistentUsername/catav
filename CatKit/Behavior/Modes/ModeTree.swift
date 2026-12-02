import Foundation

/// "From any of these modes (or their descendants), enter this mode when the condition holds."
/// A mode lists its entries; the tree turns each into a transition to that mode.
public struct Entry: Sendable {
    public var from: Set<Mode>
    public var when: any Condition
    /// Higher priorities are tried first; see `Priority` for the bands. For a ranked entry, its band
    /// until the tree numbers it.
    public var priority: Priority
    /// Where the entry sits relative to other moods; nil for a fixed `priority`.
    public var rank: Rank?

    /// A fixed priority (tests, extensions that pick a number). `from` defaults to the root.
    public init(from: Set<Mode> = [.cat], when: some Condition, priority: Priority) {
        self.from = from
        self.when = when
        self.priority = priority
    }

    /// A ranked entry: its band and the moods it beats or yields to; the tree numbers it.
    public init(from: Set<Mode> = [.cat], when: some Condition, rank: Rank) {
        self.init(from: from, when: when, priority: rank.band)
        self.rank = rank
    }
}

/// One node of the behavior tree. Its traits override the same traits of its ancestors, one trait
/// at a time; traits it doesn't list are inherited, else standard.
public struct ModeSpec: Sendable {
    public var id: Mode
    public var parent: Mode?
    public var traits: [any Trait]
    /// When the cat enters this mode.
    public var entries: [Entry]

    public init(id: Mode, parent: Mode? = nil, traits: [any Trait] = [], entries: [Entry] = []) {
        self.id = id
        self.parent = parent
        self.traits = traits
        self.entries = entries
    }

    /// Its entries as transitions to it.
    var entryTransitions: [Transition] {
        entries.map { e in
            var t = Transition(from: e.from, to: id, when: e.when, priority: e.priority)
            t.rank = e.rank
            return t
        }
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
    /// Higher priorities are tried first; see `Priority` for the bands. For a ranked transition, its
    /// band until the tree numbers it.
    public var priority: Priority
    /// Where the transition sits relative to other moods; nil for a fixed `priority`.
    public var rank: Rank?
    /// The module that registered the target mode (set by the tree, from `CatalogBuilder`).
    public internal(set) var owner: ModuleID = .core

    /// `from` defaults to the root: the transition applies in every mode.
    public init(from: Set<Mode> = [.cat], to: Mode, when: some Condition, priority: Priority) {
        self.from = from
        self.to = to
        self.when = when
        self.priority = priority
    }

    /// A ranked transition: its band and the moods it beats or yields to; the tree numbers it.
    public init(from: Set<Mode> = [.cat], to: Mode, when: some Condition, rank: Rank) {
        self.init(from: from, to: to, when: when, priority: rank.band)
        self.rank = rank
    }
}

/// The cat's modes as a tree, and the table of transitions between them, ordered by priority.
/// Each tick the brain takes the highest-priority transition that applies to the current mode and
/// whose condition holds. The animator, view and menu read the current mode's resolved traits.
public struct ModeTree: Sendable {
    public let specs: [ModeSpec]
    /// Every transition, highest priority first: the modes' entries and the explicit ones.
    public let transitions: [Transition]
    /// The ones given beyond the modes' entries.
    private let explicit: [Transition]
    /// Which module registered each mode (none: core). The catalog's one record of mode owners.
    private let owners: [Mode: ModuleID]

    private let root: Mode
    private let resolvedModes: [Mode: ResolvedMode]
    /// For each mode, the indexes of transitions whose `from` contains it or an ancestor.
    private let applicable: [Mode: [Int]]

    /// `transitions` are in addition to each spec's entries.
    public init(specs: [ModeSpec], transitions: [Transition] = []) {
        self.init(specs: specs, transitions: transitions, owners: [:])
    }

    /// A transition's `owner` is the module that registered its target mode, where `owners` knows it.
    init(specs: [ModeSpec], transitions: [Transition], owners: [Mode: ModuleID]) {
        let problems = Self.problems(specs: specs, transitions: transitions)
        precondition(problems.isEmpty, "Invalid behavior tree: \(problems.joined(separator: "; "))")
        self.specs = specs
        self.explicit = transitions
        self.owners = owners
        // Highest priority first; `problems` guarantees no two share one, so the order is total.
        var transitions = Self.ranked(transitions + specs.flatMap(\.entryTransitions), modes: Set(specs.map(\.id)))
            .transitions.sorted { $0.priority > $1.priority }
        for i in transitions.indices { if let owner = owners[transitions[i].to] { transitions[i].owner = owner } }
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

    /// The module that registered `mode`.
    func owner(of mode: Mode) -> ModuleID { owners[mode] ?? .core }

    /// Whether `state` is `ancestor` or lies beneath it.
    public func isIn(_ state: Mode, _ ancestor: Mode) -> Bool {
        resolvedModes[state]?.path.contains(ancestor) ?? (ancestor == root)
    }

    /// The highest-priority transition that applies to `current` and whose condition holds, if any,
    /// skipping those owned by a module in `off`.
    public func winningTransition(current: Mode, facts: BrainFacts, at t: TimeInterval,
                                  off: Set<ModuleID> = []) -> Transition? {
        for i in applicable[current] ?? applicable[root]! where transitions[i].when.holds(facts, at: t) {
            // Conditions only read, so checking ownership after them costs one lookup, at the winner.
            if off.isEmpty || !off.contains(transitions[i].owner) { return transitions[i] }
        }
        return nil
    }

    /// The mode to be in now: the winning transition's target, else `current`. Tests only.
    func select(current: Mode, facts: BrainFacts, at t: TimeInterval) -> Mode {
        winningTransition(current: current, facts: facts, at: t)?.to ?? current
    }

    /// This tree with one more mode. Tests only: a real mode is registered by a module.
    func adding(_ spec: ModeSpec) -> ModeTree {
        ModeTree(specs: specs + [spec], transitions: explicit, owners: owners)
    }

    /// This tree with one more transition, placed by its priority. Tests only.
    func adding(transition: Transition) -> ModeTree {
        ModeTree(specs: specs, transitions: explicit + [transition], owners: owners)
    }

    /// Everything wrong with a tree definition (the specs' entries count as transitions); empty when it is valid.
    public static func problems(specs: [ModeSpec], transitions explicit: [Transition]) -> [String] {
        let (transitions, rankProblems) = ranked(explicit + specs.flatMap(\.entryTransitions), modes: Set(specs.map(\.id)))
        var out: [String] = rankProblems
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

    /// The transitions with every ranked one numbered: within each band, ordered by their relations
    /// (transitively) and given the band's base, +10, +20 … (closer when a band holds more than five,
    /// never past +40). Also what stops a band being ordered. Relations to moods outside `modes`
    /// (a module this catalog doesn't have) are moot.
    static func ranked(_ transitions: [Transition], modes: Set<Mode>) -> (transitions: [Transition], problems: [String]) {
        var out = transitions
        var problems: [String] = []
        var bands: [Priority: [Int]] = [:]
        var bandOrder: [Priority] = []
        for (i, t) in transitions.enumerated() {
            guard let band = t.rank?.band else { continue }
            if bands[band] == nil { bandOrder.append(band) }
            bands[band, default: []].append(i)
        }
        for band in bandOrder {
            let members = bands[band]!
            if members.count > 41 { problems.append("band \(band) holds more than 41 ranked entries"); continue }
            var byMode: [Mode: [Int]] = [:]
            for i in members { byMode[transitions[i].to, default: []].append(i) }
            // An edge lower → higher.
            var higher: [Int: Set<Int>] = [:], indegree = Dictionary(uniqueKeysWithValues: members.map { ($0, 0) })
            func edge(_ lo: Int, _ hi: Int) {
                guard lo != hi, higher[lo, default: []].insert(hi).inserted else { return }
                indegree[hi, default: 0] += 1
            }
            for i in members {
                let r = transitions[i].rank!
                for (others, beats) in [(r.above, true), (r.below, false)] {
                    for m in others {
                        guard let js = byMode[m] else {
                            if modes.contains(m) {
                                problems.append("\(transitions[i].to) ranks against \(m), which has no entry in band \(band)")
                            }
                            continue
                        }
                        for j in js { if beats { edge(j, i) } else { edge(i, j) } }
                    }
                }
            }
            // Lowest first; two ready at once can't be told apart.
            var ready = members.filter { indegree[$0] == 0 }, order: [Int] = [], reported = false
            while !ready.isEmpty {
                ready.sort()
                if ready.count > 1, !reported {
                    problems.append("\(transitions[ready[0]].to) and \(transitions[ready[1]].to) (band \(band)): say which wins")
                    reported = true
                }
                let i = ready.removeFirst()
                order.append(i)
                for j in higher[i] ?? [] {
                    indegree[j]! -= 1
                    if indegree[j] == 0 { ready.append(j) }
                }
            }
            if order.count < members.count, let first = members.first(where: { !order.contains($0) }) {
                problems.append("ranks cycle in band \(band) through \(transitions[first].to)")
                order += members.filter { !order.contains($0) }   // numbered anyway, so no tie is reported on top
            }
            let step = members.count <= 5 ? 10 : max(1, 40 / (members.count - 1))
            for (k, i) in order.enumerated() { out[i].priority = band + step * k }
        }
        // A fixed number among a band's ranked entries would move relative to them whenever the band's
        // numbering changes (a new entry, a new relation), without a word: say so.
        for t in transitions where t.rank == nil {
            if let band = bandOrder.first(where: { t.priority.value >= $0.value && t.priority.value <= $0.value + 40 }) {
                problems.append("\(t.to) has a fixed priority \(t.priority) among band \(band)'s ranked entries: rank it instead")
            }
        }
        return (out, problems)
    }
}
