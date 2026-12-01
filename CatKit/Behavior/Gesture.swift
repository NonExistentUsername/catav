import Foundation

/// A short, one-off animation the cat plays in response to something (a startle, a nod at Return …).
/// Each one lives in its own file under `Gestures/`, with its clip.
public struct Gesture: Hashable, Sendable, CustomStringConvertible {
    public let name: String
    public let clip: ClipID
    /// How much the gesture matters. A rule's gestures in the ambient band (`.ambient` ± 50) or below
    /// are rate-limited by the attention budget, so the cat never gets needy.
    public let priority: Priority

    public init(name: String, clip: ClipID, priority: Priority = .work) {
        self.name = name
        self.clip = clip
        self.priority = priority
    }

    public var description: String { name }
}
