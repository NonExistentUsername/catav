import Foundation

/// Names a node of the behavior tree (a mirror of CatKit's `Mode`). Leaves are what the brain
/// reports as the cat's mode (`catav_cat_mode`); branch nodes group them. Task 7 adds
/// `statusText`.
public struct Mode: Hashable, Sendable, CustomStringConvertible {
    public let name: String
    public init(_ name: String) { self.name = name }
    public var description: String { name }

    // Leaves.
    public static let typing = Mode("typing")
    public static let idle = Mode("idle")
    public static let drowsy = Mode("drowsy")
    public static let asleep = Mode("asleep")
    public static let petting = Mode("petting")
    public static let coveringEyes = Mode("coveringEyes")
    public static let breakNudge = Mode("breakNudge")
    public static let dragged = Mode("dragged")

    // Branches.
    public static let cat = Mode("cat")
    public static let awake = Mode("awake")
    public static let attending = Mode("attending")
    public static let resting = Mode("resting")
}
