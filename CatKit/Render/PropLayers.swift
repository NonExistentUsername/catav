import QuartzCore

/// Draws one prop. `back` sits between the cat's body and the keyboard (the keyboard hides
/// whatever drops below its top edge); `front`, if any, sits above the paws (something held).
@MainActor
public protocol PropDrawing: AnyObject {
    var back: CALayer { get }
    var front: CALayer? { get }
    /// Updates the drawing for this frame's pose of the prop.
    func apply(_ pose: PropPose)
}

/// A registered prop: its id and how to draw it for a layout.
public struct PropSpec: Sendable {
    public let id: PropID
    public let make: @MainActor @Sendable (CatLayout) -> any PropDrawing

    public init(id: PropID, make: @escaping @MainActor @Sendable (CatLayout) -> any PropDrawing) {
        self.id = id
        self.make = make
    }
}
