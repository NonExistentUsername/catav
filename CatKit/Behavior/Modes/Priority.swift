/// How strongly a transition (or a gesture) claims the cat: the tree tries transitions from the
/// highest priority down, and the first whose condition holds wins. Named bands keep behaviors from
/// different modules in a sensible order; an offset places one within its band (`.ambient + 20`).
/// Bands are 100 apart, except `.command`, halfway between `.attention` and `.safety` (it is
/// `.attention + 50`). An offset within ±40 never reaches a neighboring band; ±50 is the halfway
/// point, and around `.command` there's half the room. No two transitions in a tree may share a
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
