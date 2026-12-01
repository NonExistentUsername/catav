/// Names a node of the behavior tree. Leaves are what the brain reports as the cat's mode; branch
/// nodes group them and share strategies with their children. A string name (not an enum) so a new
/// state can be declared in its own file.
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
