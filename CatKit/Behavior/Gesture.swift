import Foundation

/// A short, one-off animation the cat plays in response to something (a startle, a nod at Return …).
/// Each one lives in its own file under `Gestures/`, with its clip.
public struct Gesture: Hashable, Sendable, CustomStringConvertible {
    public let name: String
    public let clip: ClipID

    public init(name: String, clip: ClipID) {
        self.name = name
        self.clip = clip
    }

    public var description: String { name }
}
