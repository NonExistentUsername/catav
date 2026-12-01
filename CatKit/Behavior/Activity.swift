import Foundation

/// Something the cat does by itself while resting (grooming, a yawn, a stretch …) or on request.
/// Each one lives in its own file under `Activities/`, with its clip.
public struct Activity: Hashable, Sendable, CustomStringConvertible {
    public let name: String
    /// How long it occupies the cat, in seconds.
    public let duration: TimeInterval
    /// Relative chance of being picked; `sleepyWeight` applies when drowsy or at bedtime.
    /// Zero means it only plays on request.
    public let weight: Double
    public let sleepyWeight: Double
    /// Playing it counts as the person being active, so a sleeping cat wakes for it.
    public let wakes: Bool
    public let clip: ClipID

    public init(name: String, duration: TimeInterval, weight: Double, sleepyWeight: Double, wakes: Bool = true,
                clip: ClipID) {
        self.name = name
        self.duration = duration
        self.weight = weight
        self.sleepyWeight = sleepyWeight
        self.wakes = wakes
        self.clip = clip
    }

    public var description: String { name }
}
