import Foundation

/// Something the cat does by itself while resting (grooming, a yawn, a stretch …) or on request.
/// Each one is a single declaration, in the folder of the module that registers it: its numbers and its clip together.
public struct Activity: Hashable, Sendable, CustomStringConvertible {
    public let name: String
    /// How long it occupies the cat, in seconds: its clip's duration.
    public let duration: TimeInterval
    /// Relative chance of being picked; `sleepyWeight` applies when drowsy or at bedtime.
    /// Zero means it only plays on request.
    public let weight: Double
    public let sleepyWeight: Double
    /// Playing it counts as the person being active, so a sleeping cat wakes for it.
    public let wakes: Bool
    /// Its clip's id.
    public let clip: ClipID
    public let clipSpec: ClipSpec

    public init(name: String, weight: Double, sleepyWeight: Double, wakes: Bool = true, clip: ClipSpec) {
        self.name = name
        self.duration = clip.clip().duration
        self.weight = weight
        self.sleepyWeight = sleepyWeight
        self.wakes = wakes
        self.clip = clip.id
        self.clipSpec = clip
    }

    public static func == (a: Activity, b: Activity) -> Bool {
        a.name == b.name && a.duration == b.duration && a.weight == b.weight
            && a.sleepyWeight == b.sleepyWeight && a.wakes == b.wakes
    }

    public func hash(into hasher: inout Hasher) {
        hasher.combine(name)
        hasher.combine(duration)
        hasher.combine(weight)
        hasher.combine(sleepyWeight)
        hasher.combine(wakes)
    }

    public var description: String { name }
}
