import Foundation

/// The Mac's keyboard backlight level (0 … 1; 0 while it's dimmed for inactivity or switched off),
/// or nil when this Mac doesn't report one. Sent by the app on change, only while it's wanted.
public struct KeyboardBacklightChanged: Stimulus, Equatable {
    public var level: Double?
    public init(level: Double?) { self.level = level }
}

/// The last level the Mac reported (nil: none, or no backlit keyboard).
public struct KeyboardBacklight: Fact, Equatable {
    public var reported: Double?
    public static let initial = KeyboardBacklight()
}

/// Keeps `KeyboardBacklight` from `KeyboardBacklightChanged`.
public struct KeyboardBacklightProjection: Projection {
    public init() {}
    public mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        guard let s = stimulus as? KeyboardBacklightChanged else { return }
        facts[KeyboardBacklight.self].reported = s.level
    }
}
