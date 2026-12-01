import Foundation

/// When Christmas (by the person's choice) became active; nil while it isn't.
public struct Christmas: Fact, Equatable {
    public var activeSince: TimeInterval?
    public static let initial = Christmas()
}

/// Keeps `Christmas` from the calendar and the person's choice.
public struct ChristmasProjection: Projection {
    public init() {}
    public mutating func tick(_ facts: inout BrainFacts, at t: TimeInterval) {
        let active = ChristmasModule.isActive(facts)
        let since = facts[Christmas.self].activeSince
        if active, since == nil { facts[Christmas.self].activeSince = t }
        if !active, since != nil { facts[Christmas.self].activeSince = nil }
    }
}
