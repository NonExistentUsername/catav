import Foundation

/// The Mac's battery level (0 … 1; nil: no battery) and whether it's on the charger. Sent by the app
/// on a change, only while the feature is on.
public struct BatteryChanged: Stimulus, Equatable {
    public var level: Double?
    public var charging: Bool
    public init(level: Double?, charging: Bool) { self.level = level; self.charging = charging }
}

public struct Battery: Fact, Equatable {
    public var level: Double?
    public var charging = false
    /// When the charger last went in.
    public var pluggedAt: TimeInterval?
    public static let initial = Battery()

    /// Running low (below 20 %), off the charger.
    public var low: Bool { level.map { $0 < 0.20 } ?? false && !charging }
    /// Nearly empty (below 10 %), off the charger.
    public var nearlyEmpty: Bool { level.map { $0 < 0.10 } ?? false && !charging }
}

/// Keeps `Battery` from `BatteryChanged`.
public struct BatteryProjection: Projection {
    public init() {}
    public func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        guard let s = stimulus as? BatteryChanged else { return }
        var b = facts[Battery.self]
        if Self.plugsIn(s, after: b) { b.pluggedAt = t }
        b.level = s.level
        b.charging = s.charging
        facts[Battery.self] = b
    }
}

extension BatteryProjection {
    /// The charger going in: a battery that was being read off the charger now charges. The first
    /// reading (the app starting, the feature turned on) is only a baseline.
    static func plugsIn(_ s: BatteryChanged, after b: Battery) -> Bool {
        s.level != nil && s.charging && b.level != nil && !b.charging
    }
}

/// The charger goes in: a little perk-up (a Mac with a battery only).
public struct PlugInRule: ReactionRule {
    public init() {}
    public var gestures: [Gesture] { [.perkUp] }
    public func react(to stimulus: any Stimulus, _ facts: BrainFacts, at t: TimeInterval) -> Gesture? {
        guard let s = stimulus as? BatteryChanged, BatteryProjection.plugsIn(s, after: facts[Battery.self]) else { return nil }
        return .perkUp
    }
}
