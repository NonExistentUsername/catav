import QuartzCore

/// One layer of a prop's drawing and where it's attached.
@MainActor
public struct PropPart {
    public let anchor: PropAnchor
    public let layer: CALayer

    public init(anchor: PropAnchor, layer: CALayer) {
        self.anchor = anchor
        self.layer = layer
    }
}

/// Draws one prop: its parts, each at its anchor (see `PropAnchor`).
@MainActor
public protocol PropDrawing: AnyObject {
    var parts: [PropPart] { get }
    /// Updates the drawing for this frame's pose of the prop.
    func apply(_ pose: PropPose)
    /// The theme's colors, on creation and whenever the theme changes (worn props match the cat).
    func retheme(_ palette: CatPalette)
}

public extension PropDrawing {
    func retheme(_ palette: CatPalette) {}
}
