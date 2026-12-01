/// Names a node of the behavior tree. Leaves are what the brain reports as the cat's mood; branch
/// nodes group them and share strategies with their children. A string name (not an enum) so a new
/// state can be declared in its own file.
public struct CatMood: Hashable, Sendable, CustomStringConvertible {
    public let name: String
    public init(_ name: String) { self.name = name }
    public var description: String { name }

    // Leaves.
    public static let typing = CatMood("typing")
    public static let idle = CatMood("idle")
    public static let drowsy = CatMood("drowsy")
    public static let asleep = CatMood("asleep")
    public static let petting = CatMood("petting")
    public static let coveringEyes = CatMood("coveringEyes")
    public static let breakNudge = CatMood("breakNudge")
    public static let dragged = CatMood("dragged")

    // Branches.
    public static let cat = CatMood("cat")
    public static let awake = CatMood("awake")
    public static let attending = CatMood("attending")
    public static let resting = CatMood("resting")
}
