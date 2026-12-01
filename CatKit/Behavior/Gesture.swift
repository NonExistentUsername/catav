import Foundation

/// A short, one-off animation the cat plays in response to something (a startle, a nod at Return …).
/// Each one is a single declaration, in the folder of the module that registers it: its name and its clip together.
public struct Gesture: Hashable, Sendable, CustomStringConvertible {
    public let name: String
    /// Its clip's id.
    public let clip: ClipID
    public let clipSpec: ClipSpec
    /// How much the gesture matters. A rule's gestures in the ambient band (`.ambient` ± 50) or below
    /// are rate-limited by the attention budget, so the cat never gets needy.
    public let priority: Priority

    public init(name: String, priority: Priority = .work, clip: ClipSpec) {
        self.name = name
        self.priority = priority
        self.clip = clip.id
        self.clipSpec = clip
    }

    public static func == (a: Gesture, b: Gesture) -> Bool { a.name == b.name && a.clip == b.clip && a.priority == b.priority }

    public func hash(into hasher: inout Hasher) {
        hasher.combine(name)
        hasher.combine(clip)
        hasher.combine(priority)
    }

    public var description: String { name }
}
