import Foundation

/// Whether the person is wearing headphones (the Mac's sound goes to them).
public struct HeadphonesWorn: Fact, Equatable {
    public var on = false
    public static let initial = HeadphonesWorn()
}

/// Keeps `HeadphonesWorn` from `HeadphonesChanged`.
public struct HeadphonesProjection: Projection {
    public init() {}
    public mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        if let s = stimulus as? HeadphonesChanged { facts[HeadphonesWorn.self].on = s.on }
    }
}
