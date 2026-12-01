import Foundation

/// Names an object the cat can have beside it (a popcorn bucket, …). Each has a `PropSpec` that
/// draws it, and a `PropSource` that says when it's there.
public struct PropID: Hashable, Sendable, CustomStringConvertible {
    public let name: String
    public init(_ name: String) { self.name = name }
    public var description: String { name }
}

/// A prop the brain says is present this tick, with how full it is (0 empty … 1 full).
public struct PropState: Sendable, Equatable {
    public var id: PropID
    public var fill: Double

    public init(id: PropID, fill: Double) {
        self.id = id
        self.fill = fill
    }
}

/// Decides, from the facts, which props are present. Pure: it only reads facts.
public protocol PropSource: Sendable {
    /// Every prop this source can show (for catalog validation).
    var props: [PropID] { get }
    func props(_ facts: BrainFacts, at t: TimeInterval) -> [PropState]
}
