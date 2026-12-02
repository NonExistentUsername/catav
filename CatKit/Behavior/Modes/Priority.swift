/// How strongly a transition (or a gesture) claims the cat: the tree tries transitions from the
/// highest priority down, and the first whose condition holds wins. Named bands keep behaviors from
/// different modules in a sensible order. Within a band, a mood's entry is placed by `Rank` (the
/// moods it beats and yields to) and numbered by the tree, from the band's base up to +40, so it
/// never reaches the next band. Bands are 100 apart, except `.command`, halfway between
/// `.attention` and `.safety` (it is `.attention + 50`). A fixed number (`.ambient - 40`) is for
/// tests and gestures; outside a band's ranked range. No two transitions in a tree may share a
/// priority: a tie is rejected when the catalog is built.
public struct Priority: Comparable, Hashable, Sendable, CustomStringConvertible {
    public let value: Int

    public init(_ value: Int) { self.value = value }

    /// The cat is being handled (carried).
    public static let physical = Priority(900)
    /// Privacy and safety (eyes covered at a password).
    public static let safety = Priority(800)
    /// A command from the person (Nap Now): outranks every mood, below only being carried and privacy.
    public static let command = Priority(750)
    /// The person engages the cat directly (petting).
    public static let attention = Priority(700)
    /// Looking after the person (break nudge).
    public static let wellbeing = Priority(600)
    /// Typing along.
    public static let work = Priority(500)
    /// Sleep.
    public static let rest = Priority(400)
    /// Background moods (drowsy, and later evening, music …).
    public static let ambient = Priority(300)
    /// What the cat does when nothing else applies (idle).
    public static let fallback = Priority(100)

    public static func + (p: Priority, offset: Int) -> Priority { Priority(p.value + offset) }
    public static func - (p: Priority, offset: Int) -> Priority { Priority(p.value - offset) }
    public static func < (a: Priority, b: Priority) -> Bool { a.value < b.value }

    public var description: String { "\(value)" }
}

/// Where a mood's entry sits: a band, and the moods (with entries in the same band) it beats or
/// yields to — `.rest.above(.asleep).below(.watchingVideo)`. The tree numbers each band's ranked
/// entries from the band's base upward and reports any two it can't order ("say which wins").
/// A relation to a mood this catalog doesn't have (its module isn't in it) is moot.
public struct Rank: Sendable, CustomStringConvertible {
    public let band: Priority
    /// Moods this entry beats.
    public private(set) var above: [Mode] = []
    /// Moods this entry yields to.
    public private(set) var below: [Mode] = []

    public init(_ band: Priority) { self.band = band }

    public func above(_ modes: Mode...) -> Rank { var r = self; r.above += modes; return r }
    public func below(_ modes: Mode...) -> Rank { var r = self; r.below += modes; return r }

    public var description: String {
        var s = "\(band)"
        if !above.isEmpty { s += " above \(above.map(\.name).joined(separator: ", "))" }
        if !below.isEmpty { s += " below \(below.map(\.name).joined(separator: ", "))" }
        return s
    }
}

public extension Priority {
    /// This band, beating `modes`.
    func above(_ modes: Mode...) -> Rank { var r = Rank(self); for m in modes { r = r.above(m) }; return r }
    /// This band, yielding to `modes`.
    func below(_ modes: Mode...) -> Rank { var r = Rank(self); for m in modes { r = r.below(m) }; return r }
}

public extension Rank {
    static let physical = Rank(.physical)
    static let safety = Rank(.safety)
    static let command = Rank(.command)
    static let attention = Rank(.attention)
    static let wellbeing = Rank(.wellbeing)
    static let work = Rank(.work)
    static let rest = Rank(.rest)
    static let ambient = Rank(.ambient)
    static let fallback = Rank(.fallback)
}
